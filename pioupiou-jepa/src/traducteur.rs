// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Traducteur statistique français ↔ anglais, sans LLM : appris sur nos paires de phrases
//! (Europarl, textes juridiques, Tatoeba, WikiMatrix) par `cargo run --release --bin
//! apprendre_traduction`.
//!
//! - Alignement des mots : modèle IBM 2 « diagonal » (comme fast_align), dans les deux sens,
//!   symétrisé (grow-diag-final-and).
//! - Table des groupes de mots (1 à 5 mots) avec p(cible | source) et p(source | cible).
//! - Modèle de langue de la langue cible : trigrammes, repli « stupid backoff ».
//! - Décodeur : recherche en faisceau, réordonnancement local (adjectif / nom…).
//!
//! Il sert quand la mémoire de traduction (traduction.rs) ne connaît pas la phrase. Sa
//! traduction est « approchée » : utile, pas garantie.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::preentrainement::Sens;

/// Mot inconnu, début et fin de phrase (identifiants réservés du vocabulaire).
pub const INCONNU: u32 = 0;
pub const DEBUT: u32 = 1;
pub const FIN: u32 = 2;
/// Les identifiants tiennent sur 21 bits (clés de n-grammes sur 63 bits).
const BITS: u64 = 21;
pub const LONGUEUR_MAX: usize = 5;

// ——— Questions anglaises ———

/// Les questions anglaises en « did / does / do » réécrites sans l'auxiliaire, verbe conjugué
/// (« How many cookies did he eat? » → « How many cookies he ate? »), ce que le traducteur rend
/// bien (« Combien de biscuits il a mangé ? ») ; mot à mot, « did » devenait « ne ».
#[path = "traducteur_regles.rs"]
pub mod regles;

pub mod questions {
    const INTERROGATIFS: &[&str] = &["how", "what", "where", "when", "why", "which", "who", "whom", "whose"];
    const PRONOMS: &[&str] = &["he", "she", "it", "they", "we", "you", "i"];
    const DETERMINANTS: &[&str] = &["the", "his", "her", "their", "my", "your", "our", "its", "each", "every", "a", "an", "this", "that", "these", "those"];
    /// Verbes irréguliers : (base, passé).
    const IRREGULIERS: &[(&str, &str)] = &[
        ("be", "was"), ("have", "had"), ("do", "did"), ("go", "went"), ("eat", "ate"), ("buy", "bought"), ("give", "gave"), ("get", "got"),
        ("make", "made"), ("take", "took"), ("spend", "spent"), ("sell", "sold"), ("find", "found"), ("read", "read"), ("put", "put"),
        ("pay", "paid"), ("see", "saw"), ("bring", "brought"), ("catch", "caught"), ("come", "came"), ("cut", "cut"), ("draw", "drew"),
        ("drink", "drank"), ("drive", "drove"), ("fall", "fell"), ("feel", "felt"), ("fly", "flew"), ("grow", "grew"), ("hit", "hit"),
        ("hold", "held"), ("keep", "kept"), ("know", "knew"), ("lay", "laid"), ("lend", "lent"), ("let", "let"), ("lose", "lost"),
        ("mean", "meant"), ("meet", "met"), ("ride", "rode"), ("ring", "rang"), ("run", "ran"), ("say", "said"), ("send", "sent"),
        ("shoot", "shot"), ("sing", "sang"), ("sit", "sat"), ("sleep", "slept"), ("speak", "spoke"), ("stand", "stood"), ("swim", "swam"),
        ("teach", "taught"), ("tell", "told"), ("think", "thought"), ("throw", "threw"), ("understand", "understood"), ("wear", "wore"),
        ("win", "won"), ("write", "wrote"), ("build", "built"), ("begin", "began"), ("break", "broke"), ("choose", "chose"), ("dig", "dug"),
        ("feed", "fed"), ("fight", "fought"), ("forget", "forgot"), ("freeze", "froze"), ("hang", "hung"), ("hide", "hid"), ("hurt", "hurt"),
        ("shake", "shook"), ("shut", "shut"), ("sink", "sank"), ("steal", "stole"), ("sweep", "swept"), ("tear", "tore"), ("wake", "woke"),
        ("set", "set"), ("spread", "spread"), ("leave", "left"), ("bake", "baked"), ("cost", "cost"), ("blow", "blew"), ("bite", "bit"),
        ("light", "lit"), ("lead", "led"), ("bend", "bent"), ("bet", "bet"), ("quit", "quit"), ("split", "split"), ("sting", "stung"),
        ("swing", "swung"), ("stick", "stuck"), ("strike", "struck"), ("seek", "sought"), ("spin", "spun"), ("forgive", "forgave"),
    ];

    /// Participes passés qui diffèrent du passé : (base, participe).
    const PARTICIPES: &[(&str, &str)] = &[
        ("eat", "eaten"), ("give", "given"), ("take", "taken"), ("see", "seen"), ("go", "gone"), ("do", "done"), ("write", "written"),
        ("drive", "driven"), ("ride", "ridden"), ("fly", "flown"), ("grow", "grown"), ("know", "known"), ("throw", "thrown"), ("draw", "drawn"),
        ("drink", "drunk"), ("swim", "swum"), ("sing", "sung"), ("ring", "rung"), ("sink", "sunk"), ("begin", "begun"), ("break", "broken"),
        ("choose", "chosen"), ("forget", "forgotten"), ("freeze", "frozen"), ("hide", "hidden"), ("shake", "shaken"), ("steal", "stolen"),
        ("tear", "torn"), ("wake", "woken"), ("wear", "worn"), ("speak", "spoken"), ("fall", "fallen"), ("bite", "bitten"), ("blow", "blown"),
        ("forgive", "forgiven"), ("be", "been"), ("run", "run"), ("come", "come"),
    ];

    /// Le participe passé (« eat » → « eaten », « walk » → « walked »).
    pub fn participe(v: &str) -> String {
        PARTICIPES.iter().find(|x| x.0 == v).map(|x| x.1.to_string()).unwrap_or_else(|| passe(v))
    }

    fn voyelle(c: char) -> bool {
        "aeiou".contains(c)
    }

    /// Le passé d'un verbe (« walk » → « walked », « eat » → « ate »).
    pub fn passe(v: &str) -> String {
        if let Some(&(_, p)) = IRREGULIERS.iter().find(|x| x.0 == v) {
            return p.to_string();
        }
        let c: Vec<char> = v.chars().collect();
        let n = c.len();
        if v.ends_with('e') {
            return format!("{v}d");
        }
        if n >= 2 && c[n - 1] == 'y' && !voyelle(c[n - 2]) {
            return format!("{}ied", &v[..v.len() - 1]);
        }
        // « stop » → « stopped » : une seule voyelle, finie par consonne-voyelle-consonne.
        if n >= 3 && c.iter().filter(|&&x| voyelle(x)).count() == 1 && !voyelle(c[n - 3]) && voyelle(c[n - 2]) && "bdgmnprt".contains(c[n - 1]) {
            return format!("{v}{}ed", c[n - 1]);
        }
        format!("{v}ed")
    }

    /// La 3ᵉ personne du présent (« have » → « has », « watch » → « watches »).
    pub fn troisieme(v: &str) -> String {
        match v {
            "have" => return "has".into(),
            "do" => return "does".into(),
            "go" => return "goes".into(),
            "be" => return "is".into(),
            _ => {}
        }
        let c: Vec<char> = v.chars().collect();
        let n = c.len();
        if ["s", "sh", "ch", "x", "z", "o"].iter().any(|f| v.ends_with(f)) {
            return format!("{v}es");
        }
        if n >= 2 && c[n - 1] == 'y' && !voyelle(c[n - 2]) {
            return format!("{}ies", &v[..v.len() - 1]);
        }
        format!("{v}s")
    }

    /// Les mots d'une question réécrits sans l'auxiliaire ; inchangés si la forme n'est pas sûre
    /// (pas d'interrogatif avant, négation, sujet ou verbe pas reconnu). Formes choisies d'après
    /// ce que le traducteur rend le mieux : « did » + verbe → « has » + participe, sujet en tête
    /// (« Sandy has spent » → « Sandy a dépensé ») ; « have » avec un pronom → « has he »
    /// (« a-t-il ») ; « does » + verbe → 3ᵉ personne ; « do » s'efface.
    pub fn sans_auxiliaire(mots: Vec<String>) -> Vec<String> {
        let bas: Vec<String> = mots.iter().map(|m| m.to_lowercase()).collect();
        if bas.last().map(String::as_str) != Some("?") {
            return mots;
        }
        // L'interrogatif en tête, ou juste après une virgule (« If she gave…, how many… »).
        let Some(q) = (0..bas.len()).find(|&i| INTERROGATIFS.contains(&bas[i].as_str()) && (i < 6 || bas[i - 1] == ",")) else { return mots };
        let Some(a) = (q + 1..bas.len()).find(|&i| matches!(bas[i].as_str(), "did" | "does" | "do")) else { return mots };
        // Le sujet : un pronom, des noms propres, ou un déterminant et un ou deux mots.
        let mut v = a + 1;
        let Some(s) = mots.get(v) else { return mots };
        if PRONOMS.contains(&bas[v].as_str()) {
            v += 1;
        } else if s.chars().next().is_some_and(char::is_uppercase) && s.chars().all(|c| c.is_alphabetic() || c == '.') {
            // Noms propres, et le point de « Mr. », « Mrs. », « Dr. ».
            while mots.get(v).is_some_and(|m| {
                (m.chars().next().is_some_and(char::is_uppercase) && m.chars().all(|c| c.is_alphabetic() || c == '.'))
                    || (m == "." && matches!(bas[v - 1].as_str(), "mr" | "mrs" | "ms" | "dr"))
            }) {
                v += 1;
            }
        } else if DETERMINANTS.contains(&bas[v].as_str()) {
            // Déterminant et nom (« the farmer ») ; plus long, pas sûr.
            v += 2;
        } else {
            return mots;
        }
        // Un adverbe entre le sujet et le verbe (« does she now have ») : laissé à sa place.
        let avant_verbe = v;
        while bas.get(v).is_some_and(|m| matches!(m.as_str(), "now" | "still" | "already" | "also" | "actually" | "really" | "ever" | "all" | "both" | "usually" | "finally")) {
            v += 1;
        }
        let adverbes = mots[avant_verbe..v].to_vec();
        let Some(verbe) = bas.get(v) else { return mots };
        if verbe == "not" || verbe == "n't" || !verbe.chars().all(|c| c.is_ascii_lowercase()) || mots[v] != *verbe {
            return mots;
        }
        let pronom = PRONOMS.contains(&bas[a + 1].as_str()) && avant_verbe == a + 2;
        let pluriel = pronom && matches!(bas[a + 1].as_str(), "they" | "we" | "you" | "i");
        let avoir = if pluriel { "have" } else { "has" };
        let mut r: Vec<String> = mots[..a].to_vec();
        let sujet = &mots[a + 1..avant_verbe];
        let reste = &mots[v + 1..];
        if verbe == "have" && pronom {
            // « How many chairs do they have? » → « How many chairs have they? »
            r.push(avoir.into());
            r.extend_from_slice(sujet);
            r.extend(adverbes);
        } else {
            r.extend_from_slice(sujet);
            r.extend(adverbes);
            match (bas[a].as_str(), verbe.as_str()) {
                ("did", "have") => r.push("had".into()),
                ("did", _) => {
                    r.push(avoir.into());
                    r.push(participe(verbe));
                }
                ("does", _) => r.push(troisieme(verbe)),
                _ => r.push(verbe.clone()),
            }
        }
        r.extend_from_slice(reste);
        r
    }
}

// ——— Mots ———

/// Les mots d'une phrase, avec leur casse (« l'homme » → « l' », « homme » en français ;
/// « don't » → « don », « 't » en anglais). La ponctuation est un mot à part ; « 3,5 » et
/// « peut-être » restent entiers.
pub fn jetons(texte: &str, fr: bool) -> Vec<String> {
    let t: String = texte
        .chars()
        .map(|c| match c {
            '’' | '‘' | '`' => '\'',
            '«' | '»' | '“' | '”' | '„' => '"',
            '\u{a0}' | '\u{202f}' | '\u{2009}' => ' ',
            _ => c,
        })
        .collect();
    let c: Vec<char> = t.chars().collect();
    let mut v = Vec::new();
    let mut mot = String::new();
    fn pousser(mot: &mut String, v: &mut Vec<String>) {
        if !mot.is_empty() {
            v.push(std::mem::take(mot));
        }
    }
    for i in 0..c.len() {
        let x = c[i];
        let suivant_lettre = c.get(i + 1).is_some_and(|n| n.is_alphabetic());
        let dernier_chiffre = mot.chars().last().is_some_and(|p| p.is_ascii_digit());
        if x.is_alphanumeric() {
            mot.push(x);
        } else if matches!(x, '.' | ',') && dernier_chiffre && c.get(i + 1).is_some_and(|n| n.is_ascii_digit()) {
            mot.push(x);
        } else if x == '-' && !mot.is_empty() && c.get(i + 1).is_some_and(|n| n.is_alphanumeric()) {
            mot.push(x);
        } else if x == '\'' && !mot.is_empty() && suivant_lettre {
            if fr {
                mot.push('\'');
                pousser(&mut mot, &mut v);
            } else {
                pousser(&mut mot, &mut v);
                mot.push('\'');
            }
        } else {
            pousser(&mut mot, &mut v);
            if !x.is_whitespace() {
                v.push(x.to_string());
            }
        }
    }
    pousser(&mut mot, &mut v);
    v
}

/// Les mots remis en phrase (espaces de la ponctuation, « l' » collé au mot suivant).
/// Le texte avec sa première lettre en majuscule.
fn majuscule_initiale(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}

pub fn recoller(t: &[String], fr: bool) -> String {
    let mut s = String::new();
    let mut guillemet_ouvert = false;
    let mut colle_suivant = true;
    for w in t {
        let mut colle = colle_suivant;
        colle_suivant = false;
        match w.as_str() {
            "," | "." | ")" | "]" | "%" | "…" => colle = true,
            ";" | ":" | "!" | "?" if !fr => colle = true,
            "(" | "[" => colle_suivant = true,
            "\"" => {
                if guillemet_ouvert {
                    colle = true;
                } else {
                    colle_suivant = true;
                }
                guillemet_ouvert = !guillemet_ouvert;
            }
            _ => {}
        }
        if !fr && w.starts_with('\'') && w.len() > 1 {
            colle = true;
        }
        if fr && w.ends_with('\'') && w.len() > 1 {
            colle_suivant = true;
        }
        if !colle && !s.is_empty() {
            s.push(' ');
        }
        s.push_str(w);
    }
    s
}

// ——— Vocabulaire ———

/// Retrouver le numéro d'un mot sans le garder une seconde fois : des cases de 4 octets (adressage ouvert).
#[derive(Default, Clone)]
pub struct IndexMots {
    cases: Vec<u32>,
}

impl IndexMots {
    fn hacher(m: &str) -> u64 {
        let mut h = 0xCBF2_9CE4_8422_2325u64 ^ m.len() as u64;
        for c in m.as_bytes().chunks(8) {
            let mut o = [0u8; 8];
            o[..c.len()].copy_from_slice(c);
            h = melange(h ^ u64::from_le_bytes(o));
        }
        melange(h)
    }
    /// L'index de tous ces mots ; un mot donné deux fois garde son dernier numéro.
    pub fn de(mots: &[String]) -> IndexMots {
        let mut x = IndexMots { cases: vec![VIDE32; capacite(mots.len())] };
        for i in 0..mots.len() {
            x.poser(mots, i as u32);
        }
        x
    }
    fn poser(&mut self, mots: &[String], id: u32) {
        let cap = self.cases.len();
        let m = &mots[id as usize];
        let mut i = case_de(Self::hacher(m), cap);
        while self.cases[i] != VIDE32 && mots[self.cases[i] as usize] != *m {
            i = if i + 1 == cap { 0 } else { i + 1 };
        }
        self.cases[i] = id;
    }
    pub fn chercher(&self, mots: &[String], m: &str) -> Option<u32> {
        let cap = self.cases.len();
        if cap == 0 {
            return None;
        }
        let mut i = case_de(Self::hacher(m), cap);
        while self.cases[i] != VIDE32 {
            if mots[self.cases[i] as usize] == m {
                return Some(self.cases[i]);
            }
            i = if i + 1 == cap { 0 } else { i + 1 };
        }
        None
    }
}

#[derive(Default, Clone)]
pub struct Vocab {
    index: IndexMots,
    pub mots: Vec<String>,
}

impl Vocab {
    /// Les mots vus au moins `min` fois (en minuscules), les plus fréquents d'abord.
    pub fn depuis_comptes(comptes: HashMap<String, u32>, min: u32) -> Vocab {
        let mut l: Vec<(String, u32)> = comptes.into_iter().filter(|(_, n)| *n >= min).collect();
        l.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        l.truncate((1 << BITS) as usize - 8);
        let mut v = Vocab::default();
        for m in ["<inconnu>", "<s>", "</s>"] {
            v.ajouter(m);
        }
        for (m, _) in l {
            v.ajouter(&m);
        }
        v
    }
    fn ajouter(&mut self, m: &str) -> u32 {
        let id = self.mots.len() as u32;
        self.mots.push(m.to_string());
        if (id as usize + 1) * 10 / 7 + 8 > self.index.cases.len() {
            // Trop plein : refait, deux fois plus grand.
            self.index.cases = vec![VIDE32; capacite(2 * self.mots.len())];
            for i in 0..id {
                self.index.poser(&self.mots, i);
            }
        }
        self.index.poser(&self.mots, id);
        id
    }
    /// À partir des mots d'un fichier.
    fn de(mots: Vec<String>) -> Vocab {
        Vocab { index: IndexMots::de(&mots), mots }
    }
    /// Le numéro du mot, s'il est connu.
    fn connu(&self, m: &str) -> Option<u32> {
        self.index.chercher(&self.mots, m)
    }
    pub fn id(&self, m: &str) -> u32 {
        self.connu(m).unwrap_or(INCONNU)
    }
}

// ——— Modèle de langue ———

// ——— Tables compactes (adressage ouvert : peu de mémoire, pas d'allocation par entrée) ———

/// Case vide d'une table.
const VIDE: u64 = u64::MAX;
const VIDE32: u32 = u32::MAX;

#[inline]
fn melange(x: u64) -> u64 {
    (x ^ (x >> 29)).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// La case de départ d'une clé hachée, dans une table de `cap` cases.
#[inline]
fn case_de(h: u64, cap: usize) -> usize {
    ((h as u128 * cap as u128) >> 64) as usize
}

/// Assez de cases pour `n` entrées (remplies à 70 % au plus).
fn capacite(n: usize) -> usize {
    (n * 10 / 7 + 16).max(16)
}

/// Trigrammes avec repli « stupid backoff » (Brants et al., 2007). Les log-probabilités des bi-
/// et trigrammes sont calculées une fois pour toutes (mêmes valeurs qu'à partir des comptes).
#[derive(Default)]
pub struct ModeleLangue {
    pub n1: Vec<u32>,
    pub total: u64,
    /// Clés des bi- et trigrammes (bit 63 : trigramme), `VIDE` pour une case libre.
    cles: Vec<u64>,
    /// Log-probabilité de chaque case : numéro dans `livre` (256 valeurs au plus, celles des
    /// fichiers compressés) ; un octet au lieu de quatre.
    codes: Vec<u8>,
    livre: Vec<f32>,
    /// Forme compacte (fichier lu pour servir, `Traducteur::charger`) : une empreinte de 32
    /// bits par case au lieu de la clé, et `cles` vide. Deux suites de mots ne se confondent
    /// qu'une fois sur quatre milliards ; un modèle compact ne peut pas être réenregistré.
    empreintes: Vec<u32>,
    nb2: usize,
    nb3: usize,
    /// Forme Kneser-Ney (repérée à la marque `MARQUE_KN` dans les clés), sinon « stupid backoff ».
    kn: bool,
    /// Les nombres comptent comme un seul mot (`MARQUE_NOMBRES`) : identifiant de chaque mot
    /// pour le modèle (vide : chacun le sien). « 53 garçons » vaut alors « 2 garçons ».
    classes: Vec<u32>,
}

/// L'empreinte d'une clé (forme compacte) : jamais 0 (case libre), tirée autrement que la case.
#[inline]
fn empreinte(k: u64) -> u32 {
    let e = (melange(k ^ 0x9E37_79B9_7F4A_7C15) >> 32) as u32;
    if e == 0 { 1 } else { e }
}

/// Marque d'un trigramme dans les clés (une clé de bigramme peut valoir une clé de trigramme
/// commençant par le mot inconnu).
const TRI: u64 = 1 << 63;
/// Forme Kneser-Ney : `RETRAIT3 | cle2(a, b)` donne le log du poids de repli de l'histoire
/// « a b », `RETRAIT2 | b` celui de l'histoire « b » ; `MARQUE_KN` seule dit que le modèle est
/// de cette forme. Ces clés ne peuvent valoir ni un bigramme (42 bits) ni un trigramme (bit 63).
const RETRAIT3: u64 = 1 << 62;
const RETRAIT2: u64 = 1 << 61;
const MARQUE_KN: u64 = RETRAIT3 | RETRAIT2;

/// Le modèle a été appris avec tous les nombres pour un seul mot (`classes_nombres`).
const MARQUE_NOMBRES: u64 = RETRAIT3 | RETRAIT2 | 1;

/// Un nombre écrit en chiffres (« 53 », « 0,5 », « 13.99 », « 1,000 »).
pub fn est_nombre(m: &str) -> bool {
    m.chars().next().is_some_and(|c| c.is_ascii_digit()) && m.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

/// Un nombre écrit à la façon de l'autre langue : vers le français, « 13.95 » → « 13,95 » et
/// « 1,000 » → « 1000 » ; vers l'anglais, « 0,5 » → « 0.5 ».
pub fn nombre_vers(m: &str, vers_francais: bool) -> String {
    let groupes: Vec<&str> = m.split(',').collect();
    if vers_francais {
        let milliers = groupes.len() > 1 && (1..=3).contains(&groupes[0].len()) && groupes[1..].iter().all(|g| g.len() == 3 && g.chars().all(|c| c.is_ascii_digit()));
        let m = if milliers { groupes.concat() } else { m.to_string() };
        if m.matches('.').count() == 1 && !m.contains(',') && !m.ends_with('.') { m.replace('.', ",") } else { m }
    } else if m.matches(',').count() == 1 && !m.contains('.') && !m.ends_with(',') {
        m.replace(',', ".")
    } else {
        m.to_string()
    }
}

/// Pour chaque mot du vocabulaire, celui qui le représente dans le modèle de langue : tous les
/// nombres ont le même (le premier nombre du vocabulaire), les autres mots eux-mêmes.
pub fn classes_nombres(v: &Vocab) -> Vec<u32> {
    let premier = v.mots.iter().position(|m| est_nombre(m)).map(|i| i as u32);
    v.mots.iter().enumerate().map(|(i, m)| if est_nombre(m) { premier.unwrap_or(i as u32) } else { i as u32 }).collect()
}

const COMPACT: &str = "traducteur lu en forme compacte : le relire avec Traducteur::charger_complet pour le réenregistrer";

/// Les remises de Kneser-Ney modifié (Chen et Goodman, 1998) d'après le nombre de n-grammes vus
/// 1, 2, 3 et 4 fois : `[0, D1, D2, D3+]`.
fn remises(n: [u64; 4]) -> [f32; 4] {
    let y = n[0] as f64 / (n[0] as f64 + 2.0 * n[1] as f64).max(1.0);
    let d = |k: usize| -> f32 {
        if n[k - 1] == 0 {
            return 0.5;
        }
        (k as f64 - (k as f64 + 1.0) * y * n[k] as f64 / n[k - 1] as f64).clamp(0.05, k as f64) as f32
    };
    [0.0, d(1), d(2), d(3)]
}

/// Ajoute à `sortie` les trigrammes d'une phrase (identifiants), avec début et fin de phrase.
pub fn trigrammes_de(p: &[u32], sortie: &mut Vec<u64>) {
    let mut h = (DEBUT, DEBUT);
    for &w in p.iter().chain(std::iter::once(&FIN)) {
        sortie.push(cle3(h.0, h.1, w));
        h = (h.1, w);
    }
}

fn cle2(a: u32, b: u32) -> u64 {
    ((a as u64) << BITS) | b as u64
}
fn cle3(a: u32, b: u32, c: u32) -> u64 {
    ((a as u64) << (2 * BITS)) | ((b as u64) << BITS) | c as u64
}

impl ModeleLangue {
    /// Appris sur des phrases (identifiants) ; garde les bi- et trigrammes vus `min` fois.
    pub fn apprendre(phrases: &[Vec<u32>], taille_vocab: usize, min: u32) -> ModeleLangue {
        let mut n1 = vec![0; taille_vocab];
        let mut total = 0;
        let mut n2: HashMap<u64, u32> = HashMap::new();
        let mut n3: HashMap<u64, u32> = HashMap::new();
        for p in phrases {
            let mut h = (DEBUT, DEBUT);
            for &w in p.iter().chain(std::iter::once(&FIN)) {
                n1[w as usize] += 1;
                total += 1;
                *n2.entry(cle2(h.1, w)).or_insert(0) += 1;
                *n3.entry(cle3(h.0, h.1, w)).or_insert(0) += 1;
                h = (h.1, w);
            }
        }
        n2.retain(|_, n| *n >= min);
        n3.retain(|_, n| *n >= min);
        Self::depuis_comptes(n1, total, &n2, n3.into_iter())
    }

    /// À partir des comptes : les log-probabilités, rangées dans une seule table.
    fn depuis_comptes(n1: Vec<u32>, total: u64, n2: &HashMap<u64, u32>, n3: impl ExactSizeIterator<Item = (u64, u32)>) -> ModeleLangue {
        let nb2 = n2.len();
        let nb3 = n3.len();
        let mut m = ModeleLangue { n1, total, nb2, nb3, ..Default::default() };
        let masque = (1u64 << BITS) - 1;
        let hist2 = |m: &ModeleLangue, b: u32| -> u32 { if b == DEBUT { m.n1.get(FIN as usize).copied().unwrap_or(1) } else { m.n1.get(b as usize).copied().unwrap_or(0) } };
        let mut a_ranger: Vec<(u64, f32)> = Vec::with_capacity(nb2 + nb3);
        for (&k, &c2) in n2 {
            let b = (k >> BITS) as u32;
            a_ranger.push((k, (0.4f32).ln() + (c2 as f32 / hist2(&m, b).max(c2).max(1) as f32).ln()));
        }
        for (k, c3) in n3 {
            let (a, b) = ((k >> (2 * BITS)) as u32, ((k >> BITS) & masque) as u32);
            let h = if a == DEBUT && b == DEBUT { hist2(&m, b) } else { n2.get(&cle2(a, b)).copied().unwrap_or(c3).max(c3) };
            a_ranger.push((TRI | k, (c3 as f32 / h.max(1) as f32).ln()));
        }
        m.remplir(a_ranger);
        m
    }

    /// Range toutes les entrées (clé, log-probabilité) : livre de codes, puis une case chacune.
    fn remplir(&mut self, entrees: Vec<(u64, f32)>) {
        self.livre = livre_de_codes(&entrees.iter().map(|x| x.1).collect::<Vec<_>>());
        self.preparer(entrees.len());
        for (k, v) in entrees {
            let i = self.place(k);
            self.codes[i] = coder(&self.livre, v);
        }
    }

    /// Des cases vides pour `n` entrées (remplies à 80 % au plus).
    fn preparer(&mut self, n: usize) {
        let cap = (n * 5 / 4 + 16).max(16);
        self.cles = vec![VIDE; cap];
        self.codes = vec![0; cap];
    }

    /// La case de la clé `k` (prise si elle était libre).
    fn place(&mut self, k: u64) -> usize {
        let cap = self.cles.len();
        let mut i = case_de(melange(k), cap);
        while self.cles[i] != VIDE && self.cles[i] != k {
            i = if i + 1 == cap { 0 } else { i + 1 };
        }
        self.cles[i] = k;
        i
    }

    /// Des cases vides en forme compacte pour `n` entrées.
    fn preparer_compact(&mut self, n: usize) {
        let cap = (n * 5 / 4 + 16).max(16);
        self.cles = Vec::new();
        self.empreintes = vec![0; cap];
        self.codes = vec![0; cap];
    }

    /// La case de la clé `k` en forme compacte.
    fn place_compacte(&mut self, k: u64) -> usize {
        let cap = self.empreintes.len();
        let e = empreinte(k);
        let mut i = case_de(melange(k), cap);
        while self.empreintes[i] != 0 && self.empreintes[i] != e {
            i = if i + 1 == cap { 0 } else { i + 1 };
        }
        self.empreintes[i] = e;
        i
    }

    fn est_compact(&self) -> bool {
        !self.empreintes.is_empty()
    }

    /// Les entrées rangées (clé, log-probabilité), dans l'ordre des cases.
    fn entrees(&self) -> impl Iterator<Item = (u64, f32)> + '_ {
        (0..self.cles.len()).filter(|&i| self.cles[i] != VIDE).map(|i| (self.cles[i], self.livre[self.codes[i] as usize]))
    }

    #[inline]
    fn chercher(&self, k: u64) -> Option<f32> {
        if self.est_compact() {
            let cap = self.empreintes.len();
            let e = empreinte(k);
            let mut i = case_de(melange(k), cap);
            loop {
                let c = self.empreintes[i];
                if c == e {
                    return Some(self.livre[self.codes[i] as usize]);
                }
                if c == 0 {
                    return None;
                }
                i = if i + 1 == cap { 0 } else { i + 1 };
            }
        }
        let cap = self.cles.len();
        if cap == 0 {
            return None;
        }
        let mut i = case_de(melange(k), cap);
        loop {
            let c = self.cles[i];
            if c == k {
                return Some(self.livre[self.codes[i] as usize]);
            }
            if c == VIDE {
                return None;
            }
            i = if i + 1 == cap { 0 } else { i + 1 };
        }
    }

    pub fn nb_bigrammes(&self) -> usize {
        self.nb2
    }
    pub fn nb_trigrammes(&self) -> usize {
        self.nb3
    }

    /// Repère la forme du modèle (après lecture d'un fichier).
    fn reperer_forme(&mut self) {
        self.kn = self.chercher(MARQUE_KN).is_some();
    }

    /// Après lecture : les nombres pour un seul mot si le modèle a été appris ainsi.
    fn reperer_nombres(&mut self, cible: &Vocab) {
        self.classes = if self.chercher(MARQUE_NOMBRES).is_some() { classes_nombres(cible) } else { Vec::new() };
    }

    /// Après un apprentissage sur des phrases où les nombres ont été remplacés par leur
    /// représentant (`classes_nombres`) : le note dans le modèle (place gardée par `preparer`).
    pub fn marquer_nombres(&mut self, cible: &Vocab) {
        if self.chercher(MARQUE_NOMBRES).is_none() {
            let i = self.place(MARQUE_NOMBRES);
            self.codes[i] = coder(&self.livre, 0.0);
            self.nb2 += 1;
        }
        self.classes = classes_nombres(cible);
    }

    #[inline]
    fn classe(&self, w: u32) -> u32 {
        self.classes.get(w as usize).copied().unwrap_or(w)
    }

    pub fn est_kneser_ney(&self) -> bool {
        self.kn
    }

    /// log p(w) d'après les comptes des mots (le mot inconnu pénalisé).
    #[inline]
    fn log_p1(&self, w: u32) -> f32 {
        let c1 = self.n1.get(w as usize).copied().unwrap_or(0).max(1) as f32 * if w == INCONNU { 0.1 } else { 1.0 };
        (c1 / self.total.max(1) as f32).ln()
    }

    /// log p(w | a b). « Stupid backoff » : repli 0,4 à chaque niveau. Kneser-Ney : probabilité
    /// interpolée rangée, sinon poids de repli de l'histoire + niveau du dessous.
    #[inline]
    pub fn log_p(&self, a: u32, b: u32, w: u32) -> f32 {
        let (a, b, w) = (self.classe(a), self.classe(b), self.classe(w));
        if let Some(v) = self.chercher(TRI | cle3(a, b, w)) {
            return v;
        }
        if self.kn {
            let r3 = self.chercher(RETRAIT3 | cle2(a, b)).unwrap_or(0.0);
            if let Some(v) = self.chercher(cle2(b, w)) {
                return r3 + v;
            }
            return r3 + self.chercher(RETRAIT2 | b as u64).unwrap_or(0.0) + self.log_p1(w);
        }
        if let Some(v) = self.chercher(cle2(b, w)) {
            return v;
        }
        2.0 * (0.4f32).ln() + self.log_p1(w)
    }

    /// Kneser-Ney modifié interpolé (Chen et Goodman, 1998), appris sur les trigrammes de toutes
    /// les phrases (`trigrammes_de`) ; garde les bi- et trigrammes vus `min` fois. Les mots
    /// comptent par le nombre de mots différents qui les précèdent, les bigrammes de même ; après
    /// « <s> », rien ne précède : le compte brut en tient lieu. Trié plutôt que compté dans une
    /// table : moins de mémoire.
    ///
    /// `seuil` (0 : rien) retire les bi- et trigrammes que le repli prédit déjà : compte ×
    /// |log p − log p(repli)| sous le seuil (Seymore et Rosenfeld, 1996).
    pub fn apprendre_kn(mut tri: Vec<u64>, taille_vocab: usize, min: u32, seuil: f32) -> ModeleLangue {
        let masque = (1u64 << BITS) - 1;
        let masque2 = (1u64 << (2 * BITS)) - 1;
        tri.sort_unstable();
        // Trigrammes distincts et leurs comptes.
        let mut c3: Vec<u32> = Vec::new();
        let mut n = 0usize;
        for i in 0..tri.len() {
            if n > 0 && tri[n - 1] == tri[i] {
                *c3.last_mut().unwrap() += 1;
            } else {
                tri[n] = tri[i];
                n += 1;
                c3.push(1);
            }
        }
        tri.truncate(n);
        tri.shrink_to_fit();
        let compter = |cs: &mut dyn Iterator<Item = u32>| {
            let mut cc = [0u64; 4];
            for c in cs {
                if (1..=4).contains(&c) {
                    cc[c as usize - 1] += 1;
                }
            }
            remises(cc)
        };
        let d3 = compter(&mut c3.iter().copied());
        // Bigrammes « b w » : nombre de mots différents avant (et compte brut, pour l'élagage).
        let lim = (1u64 << 22) - 1;
        let mut bi: Vec<u64> = tri.iter().zip(&c3).map(|(&k, &c)| ((k & masque2) << 22) | (c as u64).min(lim)).collect();
        bi.sort_unstable();
        let (mut k2, mut s2, mut r2): (Vec<u64>, Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new(), Vec::new());
        for &v in &bi {
            let (k, c) = (v >> 22, (v & lim) as u32);
            if k2.last() == Some(&k) {
                *s2.last_mut().unwrap() += 1;
                let r = r2.last_mut().unwrap();
                *r = r.saturating_add(c);
            } else {
                k2.push(k);
                s2.push(1);
                r2.push(c);
            }
        }
        drop(bi);
        for i in 0..k2.len() {
            if (k2[i] >> BITS) as u32 == DEBUT {
                s2[i] = r2[i];
            }
        }
        let d2 = compter(&mut s2.iter().copied());
        // Mots : nombre de mots différents avant.
        let mut n1 = vec![0u32; taille_vocab];
        for &k in &k2 {
            if let Some(c) = n1.get_mut((k & masque) as usize) {
                *c += 1;
            }
        }
        let total: u64 = n1.iter().map(|&x| x as u64).sum();
        let mut m = ModeleLangue { n1, total, ..Default::default() };
        let remise = |d: &[f32; 4], c: u32| d[(c as usize).min(3)];
        // Bigrammes : p(w | b) = (N(b w) − D) / N(b ·) + γ(b) p(w).
        let mut a_ranger: Vec<(u64, f32)> = Vec::new();
        let mut somme_b = vec![0u64; taille_vocab];
        let mut gamma_b = vec![0f32; taille_vocab];
        let mut i = 0;
        while i < k2.len() {
            let b = (k2[i] >> BITS) as usize;
            let mut j = i;
            let (mut s, mut g) = (0u64, 0f64);
            while j < k2.len() && (k2[j] >> BITS) as usize == b {
                s += s2[j] as u64;
                g += remise(&d2, s2[j]) as f64;
                j += 1;
            }
            if b < taille_vocab {
                somme_b[b] = s;
                gamma_b[b] = (g / s.max(1) as f64) as f32;
                a_ranger.push((RETRAIT2 | b as u64, gamma_b[b].max(1e-9).ln()));
            }
            for k in i..j {
                if r2[k] >= min && b < taille_vocab {
                    let w = (k2[k] & masque) as u32;
                    let repli = gamma_b[b] * m.log_p1(w).exp();
                    let p = (s2[k] as f32 - remise(&d2, s2[k])).max(0.0) / s.max(1) as f32 + repli;
                    if seuil > 0.0 && r2[k] as f32 * (p.max(1e-12).ln() - repli.max(1e-12).ln()).abs() < seuil {
                        continue;
                    }
                    a_ranger.push((k2[k], p.max(1e-12).ln()));
                }
            }
            i = j;
        }
        let p2 = |m: &ModeleLangue, b: u32, w: u32| -> f32 {
            let (b, k) = (b as usize, cle2(b, w));
            let g = gamma_b.get(b).copied().unwrap_or(1.0);
            match k2.binary_search(&k) {
                Ok(x) => (s2[x] as f32 - remise(&d2, s2[x])).max(0.0) / somme_b.get(b).copied().unwrap_or(1).max(1) as f32 + g * m.log_p1(w).exp(),
                Err(_) => g * m.log_p1(w).exp(),
            }
        };
        // Trigrammes : p(w | a b) = (c(a b w) − D) / c(a b ·) + γ(a b) p(w | b).
        let mut i = 0;
        while i < tri.len() {
            let h = tri[i] >> BITS;
            let mut j = i;
            let (mut c, mut g) = (0u64, 0f64);
            while j < tri.len() && tri[j] >> BITS == h {
                c += c3[j] as u64;
                g += remise(&d3, c3[j]) as f64;
                j += 1;
            }
            let gamma = (g / c.max(1) as f64) as f32;
            let (a, b) = ((h >> BITS) as u32, (h & masque) as u32);
            if c >= min as u64 {
                a_ranger.push((RETRAIT3 | cle2(a, b), gamma.max(1e-9).ln()));
            }
            for k in i..j {
                if c3[k] >= min {
                    let w = (tri[k] & masque) as u32;
                    let repli = gamma * p2(&m, b, w);
                    let p = (c3[k] as f32 - remise(&d3, c3[k])).max(0.0) / c.max(1) as f32 + repli;
                    if seuil > 0.0 && c3[k] as f32 * (p.max(1e-12).ln() - repli.max(1e-12).ln()).abs() < seuil {
                        continue;
                    }
                    a_ranger.push((TRI | tri[k], p.max(1e-12).ln()));
                }
            }
            i = j;
        }
        a_ranger.push((MARQUE_KN, 0.0));
        m.nb3 = a_ranger.iter().filter(|x| x.0 & TRI != 0).count();
        m.nb2 = a_ranger.len() - m.nb3;
        m.remplir(a_ranger);
        m.kn = true;
        m
    }
}

// ——— Table des groupes de mots ———

#[derive(Clone, Debug)]
pub struct Option_ {
    pub cible: Vec<u32>,
    /// log p(cible | source), log p(source | cible).
    pub lp_cs: f32,
    pub lp_sc: f32,
    /// L'ordre (voir `Ordre`), s'il a été appris.
    pub ordre: Option<Ordre>,
}

/// L'ordre d'un groupe de mots, appris sur les paires alignées : log p(placement), d'abord par
/// rapport au groupe d'avant dans la traduction, puis à celui d'après. Placements : à la suite
/// (0), échangé avec le voisin (1), ailleurs (2).
pub type Ordre = [f32; 6];

/// Pour un groupe sans ordre appris (mot recopié, ancien fichier) : à peu près la moyenne.
pub const ORDRE_DEFAUT: Ordre = [-0.51, -2.30, -1.20, -0.51, -2.30, -1.20];

/// L'ordre en mémoire : chaque log-probabilité arrondie au 0,05 près, sur un octet (de 0 à
/// −12,75) ; quatre fois moins de place, écart invisible dans le score.
const PAS_ORDRE: f32 = 0.05;
fn coder_ordre(r: Ordre) -> [u8; 6] {
    r.map(|x| if x.is_finite() { (-x / PAS_ORDRE).round().clamp(0.0, 255.0) as u8 } else { 255 })
}
fn decoder_ordre(c: [u8; 6]) -> Ordre {
    c.map(|x| -(x as f32) * PAS_ORDRE)
}

/// Les comptes d'une paire de groupes (source, cible) : [0] vus, [1..7] placements dans le sens
/// source → cible (avant M, S, D ; après M, S, D), [7..13] les mêmes dans le sens cible → source.
pub type Comptes = HashMap<(Vec<u32>, Vec<u32>), [u32; 13]>;

/// Le placement d'un groupe (source [i1, i2), cible [j1, j2)) par rapport au groupe d'avant et
/// à celui d'après dans la cible (Koehn 2005, d'après les mots alignés aux coins) : 0 à la
/// suite, 1 échangé, 2 ailleurs. `a(i, j)` : le mot source i est-il aligné au mot cible j ?
pub fn placements(a: &dyn Fn(usize, usize) -> bool, m: usize, n: usize, (i1, i2): (usize, usize), (j1, j2): (usize, usize)) -> (usize, usize) {
    let avant = if j1 == 0 {
        if i1 == 0 { 0 } else { 2 }
    } else if i1 > 0 && a(i1 - 1, j1 - 1) {
        0
    } else if i2 < m && a(i2, j1 - 1) {
        1
    } else {
        2
    };
    let apres = if j2 == n {
        if i2 == m { 0 } else { 2 }
    } else if i2 < m && a(i2, j2) {
        0
    } else if i1 > 0 && a(i1 - 1, j2) {
        1
    } else {
        2
    };
    (avant, apres)
}

/// Ajoute aux comptes les groupes d'une paire de phrases alignée (`points` : (source, cible)),
/// avec leurs placements dans les deux sens.
pub fn compter_groupes(comptes: &mut Comptes, s: &[u32], c: &[u32], points: &[(usize, usize)]) {
    compter_groupes_si(comptes, s, c, points, &|_| true);
}

/// Comme `compter_groupes`, pour les seuls groupes source que `retenir` garde.
pub fn compter_groupes_si(comptes: &mut Comptes, s: &[u32], c: &[u32], points: &[(usize, usize)], retenir: &dyn Fn(&[u32]) -> bool) {
    let (m, n) = (s.len(), c.len());
    let mut grille = vec![false; m * n];
    for &(i, j) in points {
        grille[i * n + j] = true;
    }
    let directe = |i: usize, j: usize| grille[i * n + j];
    let inverse = |j: usize, i: usize| grille[i * n + j];
    for ((i1, i2), (j1, j2)) in extraire_groupes(m, n, points) {
        if !retenir(&s[i1..i2]) {
            continue;
        }
        let e = comptes.entry((s[i1..i2].to_vec(), c[j1..j2].to_vec())).or_insert([0; 13]);
        e[0] += 1;
        let (av, ap) = placements(&directe, m, n, (i1, i2), (j1, j2));
        e[1 + av] += 1;
        e[4 + ap] += 1;
        let (av, ap) = placements(&inverse, n, m, (j1, j2), (i1, i2));
        e[7 + av] += 1;
        e[10 + ap] += 1;
    }
}

/// log p(placement) à partir des comptes (lissés : + 0,5 chacun).
fn ordre_depuis(c: &[u32]) -> Ordre {
    let mut r = [0.0; 6];
    for k in 0..2 {
        let t = &c[3 * k..3 * k + 3];
        let total = t.iter().sum::<u32>() as f32 + 1.5;
        for o in 0..3 {
            r[3 * k + o] = ((t[o] as f32 + 0.5) / total).ln();
        }
    }
    r
}

/// La table des groupes de mots, à plat : chaque groupe source et ses traductions sont des
/// tranches de quelques grands tableaux (pas d'allocation par groupe).
#[derive(Default)]
pub struct TableGroupes {
    /// Groupe source g : `cles[cle_debut[g]..cle_debut[g + 1]]`.
    cle_debut: Vec<u32>,
    cles: Vec<u32>,
    /// Ses traductions : les options `opt_debut[g]..opt_debut[g + 1]`.
    opt_debut: Vec<u32>,
    /// Option o : `cibles[cible_debut[o]..cible_debut[o + 1]]`, log p(c|s), log p(s|c).
    cible_debut: Vec<u32>,
    cibles: Vec<u32>,
    lp_cs: Vec<f32>,
    lp_sc: Vec<f32>,
    /// Lu pour servir : les mêmes valeurs exactes, en numéros dans leurs livres de 256 (2 octets au lieu de 8) ;
    /// `lp_cs` et `lp_sc` sont alors vides.
    codes: Vec<[u8; 2]>,
    livre_cs: Vec<f32>,
    livre_sc: Vec<f32>,
    /// L'ordre de chaque option (vide : pas appris, ancien fichier), sur un octet par valeur
    /// (`coder_ordre`).
    ordre: Vec<[u8; 6]>,
    /// Index par hachage : numéro du groupe, `VIDE32` pour une case libre.
    cases: Vec<u32>,
}

fn hacher_groupe(cle: &[u32]) -> u64 {
    cle.iter().fold(0x51_7C_C1_B7_27_22_0A_95u64, |h, &x| melange(h ^ x as u64))
}

impl TableGroupes {
    fn vide() -> TableGroupes {
        TableGroupes { cle_debut: vec![0], opt_debut: vec![0], cible_debut: vec![0], ..Default::default() }
    }

    /// À partir d'une table en dictionnaire (groupes rangés dans l'ordre, pour un fichier stable).
    pub fn depuis(table: HashMap<Vec<u32>, Vec<Option_>>) -> TableGroupes {
        let mut l: Vec<(Vec<u32>, Vec<Option_>)> = table.into_iter().collect();
        l.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut t = TableGroupes::vide();
        // L'ordre : gardé seulement si toutes les options l'ont.
        let avec_ordre = l.iter().all(|(_, opts)| opts.iter().all(|o| o.ordre.is_some()));
        for (s, opts) in l {
            t.ajouter(&s, opts.iter().map(|o| (o.cible.as_slice(), o.lp_cs, o.lp_sc, if avec_ordre { o.ordre } else { None })));
        }
        t.indexer();
        t
    }

    fn ajouter<'a>(&mut self, cle: &[u32], opts: impl Iterator<Item = (&'a [u32], f32, f32, Option<Ordre>)>) {
        self.cles.extend_from_slice(cle);
        self.cle_debut.push(self.cles.len() as u32);
        for (c, a, b, r) in opts {
            self.cibles.extend_from_slice(c);
            self.cible_debut.push(self.cibles.len() as u32);
            self.lp_cs.push(a);
            self.lp_sc.push(b);
            if let Some(r) = r {
                self.ordre.push(coder_ordre(r));
            }
        }
        self.opt_debut.push(self.nb_options() as u32);
    }

    /// L'ordre a-t-il été appris ?
    pub fn a_ordre(&self) -> bool {
        !self.ordre.is_empty()
    }

    fn ordre_de(&self, o: usize) -> Option<Ordre> {
        self.ordre.get(o).map(|&c| decoder_ordre(c))
    }

    fn indexer(&mut self) {
        let n = self.len();
        let cap = capacite(n);
        self.cases = vec![VIDE32; cap];
        for g in 0..n {
            let mut i = case_de(hacher_groupe(self.cle(g)), cap);
            while self.cases[i] != VIDE32 {
                i = if i + 1 == cap { 0 } else { i + 1 };
            }
            self.cases[i] = g as u32;
        }
    }

    /// Le nombre de groupes source.
    pub fn len(&self) -> usize {
        self.cle_debut.len().saturating_sub(1)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Le nombre de traductions, tous groupes confondus.
    pub fn nb_options(&self) -> usize {
        self.cible_debut.len().saturating_sub(1)
    }

    /// log p(c|s), log p(s|c) de l'option o.
    #[inline]
    fn lp(&self, o: usize) -> (f32, f32) {
        match self.codes.get(o) {
            Some(&[a, b]) => (self.livre_cs[a as usize], self.livre_sc[b as usize]),
            None => (self.lp_cs[o], self.lp_sc[o]),
        }
    }

    fn cle(&self, g: usize) -> &[u32] {
        &self.cles[self.cle_debut[g] as usize..self.cle_debut[g + 1] as usize]
    }

    /// Les traductions d'un groupe source : (cible, log p(c|s), log p(s|c)), les meilleures d'abord.
    pub fn options(&self, cle: &[u32]) -> impl Iterator<Item = (&[u32], f32, f32)> {
        let g = self.chercher(cle);
        let r = g.map(|g| self.opt_debut[g] as usize..self.opt_debut[g + 1] as usize).unwrap_or(0..0);
        r.map(move |o| {
            let (a, b) = self.lp(o);
            (&self.cibles[self.cible_debut[o] as usize..self.cible_debut[o + 1] as usize], a, b)
        })
    }

    /// Les mêmes, avec leur ordre (`ORDRE_DEFAUT` s'il n'a pas été appris).
    pub fn options_ordre(&self, cle: &[u32]) -> impl Iterator<Item = (&[u32], f32, f32, Ordre)> {
        let g = self.chercher(cle);
        let r = g.map(|g| self.opt_debut[g] as usize..self.opt_debut[g + 1] as usize).unwrap_or(0..0);
        r.map(move |o| {
            let (a, b) = self.lp(o);
            (&self.cibles[self.cible_debut[o] as usize..self.cible_debut[o + 1] as usize], a, b, self.ordre_de(o).unwrap_or(ORDRE_DEFAUT))
        })
    }

    fn chercher(&self, cle: &[u32]) -> Option<usize> {
        let cap = self.cases.len();
        if cap == 0 {
            return None;
        }
        let mut i = case_de(hacher_groupe(cle), cap);
        loop {
            let g = self.cases[i];
            if g == VIDE32 {
                return None;
            }
            if self.cle(g as usize) == cle {
                return Some(g as usize);
            }
            i = if i + 1 == cap { 0 } else { i + 1 };
        }
    }

    /// Une table plus légère : au plus `garder` traductions par groupe, et les groupes de plus
    /// de `longueur` mots retirés.
    pub fn elaguer(&self, garder: usize, longueur: usize) -> TableGroupes {
        let mut t = TableGroupes::vide();
        for g in 0..self.len() {
            let cle = self.cle(g);
            if cle.len() > longueur {
                continue;
            }
            let (a, b) = (self.opt_debut[g] as usize, self.opt_debut[g + 1] as usize);
            t.ajouter(cle, (a..b.min(a.saturating_add(garder))).map(|o| (&self.cibles[self.cible_debut[o] as usize..self.cible_debut[o + 1] as usize], self.lp(o).0, self.lp(o).1, self.ordre_de(o))));
        }
        t.indexer();
        t
    }
}

// ——— Le traducteur ———

pub struct Traducteur {
    pub source: Vocab,
    pub cible: Vocab,
    pub fr_vers_en: bool,
    pub table: TableGroupes,
    pub lm: ModeleLangue,
    /// La casse habituelle d'un mot cible écrit autrement qu'en minuscules (« europe » → « Europe »).
    pub casse: HashMap<u32, String>,
    pub poids: Poids,
}

#[derive(Clone, Copy, Debug)]
pub struct Poids {
    pub tm: f32,
    pub tm_inverse: f32,
    pub lm: f32,
    pub mot: f32,
    pub groupe: f32,
    pub distorsion: f32,
    pub inconnu: f32,
    pub faisceau: usize,
    pub distance: usize,
    /// Poids de JEPA dans le choix final (proximité de sens source ↔ traduction) ; 0 : le
    /// décodeur statistique seul. `candidats` : combien de traductions JEPA départage.
    pub jepa: f32,
    pub candidats: usize,
    /// Poids du JEPA traducteur (`jepa_traducteur.rs`, 02/12) : proximité entre le sens deviné de la
    /// traduction et le sens de chaque candidat, dans l'espace commun aux deux langues ; 0 : pas utilisé.
    pub jepa_traducteur: f32,
    /// Poids de l'ordre appris des groupes (par rapport au groupe d'avant, à celui d'après) ;
    /// 0 : pas utilisé (comme avant la v1.6).
    pub ordre: f32,
    pub ordre_suivant: f32,
    /// Les règles propres au français et à l'anglais (sens imposés des faux amis) ; non pour
    /// l'espagnol, l'allemand et l'italien (03/12).
    pub regles: bool,
    /// Les noms propres (majuscule hors d'un début de phrase) recopiés tels quels (08/12) : 0 non,
    /// 1 tous, 2 seulement ceux qui ne sont pas des mots courants de la source (l'allemand met une
    /// majuscule à tous ses noms).
    pub noms: u8,
    /// La langue source es/de/it d'un traducteur vers l'anglais : son lexique d'affaires (`regles::sens_lexique`).
    pub lexique: &'static str,
}

impl Default for Poids {
    fn default() -> Self {
        Poids { tm: 1.0, tm_inverse: 0.4, lm: 0.8, mot: 0.6, groupe: -0.3, distorsion: -0.25, inconnu: -8.0, faisceau: 48, distance: 4, jepa: 0.0, candidats: 12, jepa_traducteur: 0.0, ordre: 0.0, ordre_suivant: 0.0, regles: true, noms: 0, lexique: "" }
    }
}

#[derive(Clone, Copy)]
struct Hyp {
    couvert: u128,
    fin: usize,
    /// Le début (source) du dernier groupe ajouté, et l'ordre « après » de ce groupe.
    debut: usize,
    suivant: [f32; 3],
    h: (u32, u32),
    score: f32,
    /// Le coût futur estimé des mots pas encore traduits (calculé une fois).
    estime: f32,
    /// (pile, indice) de l'hypothèse précédente.
    avant: Option<(usize, usize)>,
    /// Le groupe ajouté : options[i][l][o] (début, longueur, option).
    choix: (u32, u32, u32),
}

impl Traducteur {
    /// Traduit une phrase (les mots qu'il ne connaît pas sont recopiés).
    pub fn traduire(&self, phrase: &str) -> String {
        let fr_source = self.fr_vers_en;
        let source = jetons(phrase, fr_source);
        let t = self.traduire_brut(phrase);
        if t.is_empty() {
            return t;
        }
        if fr_source {
            // « Je travaille ici depuis trois ans » → « I have been working here for three
            // years » ; si la forme n'est pas sûre, rien plutôt qu'une traduction de travers.
            let bas: Vec<String> = source.iter().map(|m| m.to_lowercase()).collect();
            // Une phrase longue garde sa traduction (le « depuis » y tient souvent à un groupe sans
            // verbe : « accro depuis son adolescence ») ; une courte se tait plutôt.
            return match regles::depuis_present(&bas) {
                Some(duree) => regles::depuis_en_anglais(&t, duree).unwrap_or_else(|| if source.len() > 14 { t } else { String::new() }),
                None => t,
            };
        }
        // Le français : négation complète, participes accordés avec leur sujet.
        let t = regles::negation(&source, &t);
        regles::accords(&t, &self.cible, &|nom| self.feminin(nom))
    }

    /// Le nom est-il féminin ? D'après les mots qui le précèdent d'ordinaire (« une pomme »,
    /// « nombreuses pommes ») ; `None` s'il est inconnu.
    fn feminin(&self, nom: &str) -> Option<bool> {
        let y = self.cible.id(nom);
        if y == INCONNU {
            return None;
        }
        let pluriel = nom.ends_with('s') || nom.ends_with('x');
        let paires: &[(&str, &str)] = if pluriel { &[("nombreux", "nombreuses"), ("petits", "petites"), ("certains", "certaines"), ("premiers", "premières")] } else { &[("un", "une"), ("petit", "petite"), ("seul", "seule")] };
        let (mut m, mut f) = (0.0f32, 0.0f32);
        for (a, z) in paires {
            m += self.lm.log_p(DEBUT, self.cible.id(a), y);
            f += self.lm.log_p(DEBUT, self.cible.id(z), y);
        }
        Some(f > m)
    }

    /// Une expression figée : son équivalent, et le reste de la phrase traduit de part et d'autre.
    fn avec_expression(&self, mots: &[String], a: usize, z: usize, equivalent: &str) -> String {
        let fr_source = self.fr_vers_en;
        let mut morceaux: Vec<String> = Vec::new();
        if a > 0 {
            morceaux.push(self.traduire_brut(&recoller(&mots[..a], fr_source)));
        }
        let majuscule = a == 0 && mots[0].chars().next().is_some_and(char::is_uppercase);
        morceaux.push(if majuscule { majuscule_initiale(equivalent) } else { equivalent.to_string() });
        if z < mots.len() {
            morceaux.push(self.traduire_brut(&recoller(&mots[z..], fr_source)));
        }
        recoller(&jetons(&morceaux.join(" "), !fr_source), !fr_source)
    }

    /// Traduction sans les règles du français et de l'anglais : pour l'espagnol, l'allemand et
    /// l'italien ↔ anglais (03/12). Ponctuation collée à la mode de la langue cible.
    pub fn traduire_simple(&self, phrase: &str) -> String {
        let mots = jetons(phrase, self.fr_vers_en);
        let mots = if self.poids.lexique == "de" { regles::sans_particule_allemande(mots) } else { mots };
        let mots = if self.poids.noms > 0 { self.noms_groupes(mots) } else { mots };
        let t = self.traduire_mots(mots);
        if self.fr_vers_en {
            return t;
        }
        let mut t = t;
        for (a, b) in [(" ?", "?"), (" !", "!"), (" :", ":"), (" ;", ";"), ("¿ ", "¿"), ("¡ ", "¡"), ("' ", "'")] {
            t = t.replace(a, b);
        }
        t
    }

    /// Un nom propre en plusieurs mots (« Bright Labs », « Ferme des Chênes ») réuni en un seul jeton, recopié
    /// d'un bloc : mot à mot, le décodeur en déplaçait les morceaux (« the Labs order ») (08/12).
    fn noms_groupes(&self, mots: Vec<String>) -> Vec<String> {
        const LIENS: &[&str] = &["de", "des", "du", "del", "della", "di", "la", "le", "von", "van", "&"];
        let majuscule = |m: &str| m.chars().next().is_some_and(char::is_uppercase) && m.chars().filter(|c| c.is_alphabetic()).count() >= 2;
        let rare = |m: &str| self.poids.noms == 1 || {
            let id = self.source.id(&m.to_lowercase());
            id == INCONNU || id >= 30_000
        };
        let n = mots.len();
        // Un mot assez courant en tête d'un nom (« Green Valley Farms ») compte s'il est suivi d'un mot rare en majuscule ;
        // un mot très courant (« Kunden » devant « Pharmacie Roux ») jamais.
        let peu_courant = |m: &str| {
            let bas = m.to_lowercase();
            let id = self.source.id(&bas);
            (id == INCONNU || id >= 3_000) && !regles::du_lexique(&bas, self.poids.lexique)
        };
        let nom = |i: usize| {
            i > 0
                && majuscule(&mots[i])
                && mots[i - 1].chars().any(|c| c.is_alphanumeric() || c == ',' || c == ':')
                && (rare(&mots[i]) || (peu_courant(&mots[i]) && i + 1 < n && majuscule(&mots[i + 1]) && rare(&mots[i + 1])))
        };
        let mut r: Vec<String> = Vec::with_capacity(n);
        let mut i = 0;
        while i < n {
            if !nom(i) {
                r.push(mots[i].clone());
                i += 1;
                continue;
            }
            let mut bloc = mots[i].clone();
            let mut j = i + 1;
            loop {
                // Après le premier mot du nom, la suite en majuscule en fait partie (« Cabinet Moreau »).
                if j < n && majuscule(&mots[j]) {
                    bloc.push(' ');
                    bloc.push_str(&mots[j]);
                    j += 1;
                } else if j + 1 < n && LIENS.contains(&mots[j].to_lowercase().as_str()) && majuscule(&mots[j + 1]) && rare(&mots[j + 1]) {
                    bloc.push(' ');
                    bloc.push_str(&mots[j]);
                    bloc.push(' ');
                    bloc.push_str(&mots[j + 1]);
                    j += 2;
                } else {
                    break;
                }
            }
            r.push(bloc);
            i = j;
        }
        r
    }

    pub fn traduire_brut(&self, phrase: &str) -> String {
        let fr_source = self.fr_vers_en;
        let mots = jetons(phrase, fr_source);
        // Les heures d'un seul mot, déjà écrites dans la langue cible (« 8 h 15 » → « 8:15 »).
        let mots = regles::heures(mots, fr_source);
        // Une expression figée : son équivalent, pas du mot à mot.
        if let Some((a, z, e)) = regles::expression(&mots, fr_source) {
            return self.avec_expression(&mots, a, z, e);
        }
        // « How many cookies are left? » : la tournure française (« reste-t-il ») ne suit pas
        // l'anglais mot à mot.
        if !fr_source && let Some(t) = self.traduire_reste(&mots) {
            return t;
        }
        // « How long did Jeremy walk? » → « How long Jeremy walked? » : l'auxiliaire n'a pas
        // d'équivalent mot à mot en français.
        let mots = if fr_source { mots } else { questions::sans_auxiliaire(mots) };
        // « Nous la livrerons lundi » : sans pronom dans la traduction (« we the undertaking »),
        // la phrase est traduite sans lui, puis il est remis après le verbe anglais.
        if fr_source && let Some((i, sujet, pronom)) = regles::pronom_complement(&mots) {
            let t = self.traduire_mots(mots.clone());
            if regles::a_pronom_complement(&t) {
                return t;
            }
            let mut sans = mots;
            sans.remove(i);
            return regles::avec_pronom_complement(&self.traduire_mots(sans), sujet, pronom).unwrap_or(t);
        }
        // « We will deliver it on Monday » : sans « it », puis « la » ou « le » remis devant le
        // verbe français (« nous la livrerons lundi »), quand la traduction n'a pas son pronom.
        if !fr_source && let Some((i, sujet, pluriel)) = regles::pronom_complement_en(&mots) {
            let t = self.traduire_mots(mots.clone());
            let mut sans = mots;
            sans.remove(i);
            return regles::avec_pronom_complement_fr(&self.traduire_mots(sans), sujet, pluriel, &|nom| self.feminin(nom)).unwrap_or(t);
        }
        self.traduire_mots(mots)
    }

    /// La suite de `traduire_brut` : nombres écrits à la façon de la langue cible, puis décodage
    /// (par morceaux pour une phrase très longue).
    fn traduire_mots(&self, mots: Vec<String>) -> String {
        let fr_source = self.fr_vers_en;
        // Les nombres : recopiés, écrits à la façon de la langue cible (« 13.95 » → « 13,95 »).
        let mots: Vec<String> = mots.into_iter().map(|m| if est_nombre(&m) { nombre_vers(&m, !fr_source) } else { m }).collect();
        if mots.is_empty() {
            return String::new();
        }
        // Une phrase trop longue : traduite par morceaux (à la ponctuation).
        if mots.len() > 100 {
            let mut morceaux = Vec::new();
            let mut cur: Vec<String> = Vec::new();
            for m in mots {
                let coupe = matches!(m.as_str(), "," | ";" | ":") && cur.len() >= 20;
                cur.push(m);
                if coupe || cur.len() >= 90 {
                    morceaux.push(std::mem::take(&mut cur));
                }
            }
            if !cur.is_empty() {
                morceaux.push(cur);
            }
            let t: Vec<String> = morceaux.iter().map(|m| self.traduire_jetons(m)).collect();
            return t.join(" ");
        }
        self.traduire_jetons(&mots)
    }

    /// Ce qui reste (« left », « remain ») : questions « How many X are left? » →
    /// « Combien de X reste-t-il ? », « How much money does she have left? » → « Combien
    /// d'argent lui reste-t-il ? », et en fin de phrase « … 49 dollars left. » → « … 49 dollars
    /// restants. » (accord choisi par le modèle de langue). `None` : pas cette forme.
    fn traduire_reste(&self, mots: &[String]) -> Option<String> {
        let bas: Vec<String> = mots.iter().map(|m| m.to_lowercase()).collect();
        let b: Vec<&str> = bas.iter().map(String::as_str).collect();
        let n = b.len();
        let fin = *b.last()?;
        let texte = |a: usize, z: usize| recoller(&mots[a..z], false);
        // Le groupe français sans son article de tête (« les biscuits » → « biscuits »).
        let sans_article = |t: String| -> String {
            for a in ["les ", "le ", "la ", "des ", "du ", "un ", "une ", "l'", "d'"] {
                if let Some(r) = t.strip_prefix(a) {
                    return r.to_string();
                }
            }
            t
        };
        let de = |groupe: &str| if groupe.starts_with(|c: char| "aeiouyhéèêàâîôû".contains(c)) { format!("d'{groupe}") } else { format!("de {groupe}") };
        let suite = |a: usize| if a + 1 < n { format!(" {}", self.traduire(&texte(a, n - 1))) } else { String::new() };
        let reste = |passe: bool| if passe { "restait-il" } else { "reste-t-il" };
        if fin == "?" && n >= 4 && b[0] == "how" && matches!(b[1], "many" | "much") {
            // « How many are left? »
            if matches!(b[2], "are" | "is" | "were" | "was") && matches!(b[3], "left" | "remaining") {
                let a = 4 + usize::from(b.get(4) == Some(&"over"));
                return Some(format!("Combien en {}{} ?", reste(matches!(b[2], "were" | "was")), suite(a)));
            }
            // Le groupe nommé : quelques mots, sans verbe ni « more ».
            let verbe = (2..n.min(8)).find(|&i| matches!(b[i], "are" | "is" | "were" | "was" | "remain" | "remains" | "remained" | "do" | "does" | "did"))?;
            if verbe == 2 || b[2] == "more" || !b[2..verbe].iter().all(|m| m.chars().all(char::is_alphabetic)) {
                return None;
            }
            let groupe = sans_article(self.traduire(&texte(2, verbe)));
            match b[verbe] {
                "are" | "is" | "were" | "was" if matches!(b.get(verbe + 1), Some(&"left") | Some(&"remaining")) => {
                    let a = verbe + 2 + usize::from(b.get(verbe + 2) == Some(&"over"));
                    return Some(format!("Combien {} {}{} ?", de(&groupe), reste(matches!(b[verbe], "were" | "was")), suite(a)));
                }
                "remain" | "remains" | "remained" => {
                    return Some(format!("Combien {} {}{} ?", de(&groupe), reste(b[verbe] == "remained"), suite(verbe + 1)));
                }
                "do" | "does" | "did" => {
                    // « … does Sandy have left? » : à qui il reste.
                    let h = (verbe + 2..n.min(verbe + 5)).find(|&i| b[i] == "have")?;
                    if !matches!(b.get(h + 1), Some(&"left") | Some(&"remaining")) {
                        return None;
                    }
                    let a = h + 2 + usize::from(b.get(h + 2) == Some(&"over"));
                    let qui = &b[verbe + 1..h];
                    let passe = b[verbe] == "did";
                    let pronom = match qui {
                        ["he"] | ["she"] | ["it"] => Some("lui"),
                        ["they"] => Some("leur"),
                        ["i"] => Some("me"),
                        ["you"] => Some("vous"),
                        ["we"] => Some("nous"),
                        _ => None,
                    };
                    return Some(match pronom {
                        Some(p) => format!("Combien {} {p} {}{} ?", de(&groupe), reste(passe), suite(a)),
                        None => format!("Combien {} {} à {}{} ?", de(&groupe), reste(passe), self.traduire(&texte(verbe + 1, h)), suite(a)),
                    });
                }
                _ => return None,
            }
        }
        // « … 49 dollars left. » : « left » en fin de phrase, après un nom précédé d'un nombre.
        if matches!(fin, "." | "!") && n >= 4 && b[n - 2] == "left" && b[n - 3].chars().all(char::is_alphabetic) && (n.saturating_sub(7)..n - 3).any(|i| est_nombre(b[i])) {
            let t = self.traduire(&texte(0, n - 2));
            let fr = jetons(&t, true);
            let ids: Vec<u32> = fr.iter().map(|m| self.cible.id(&m.to_lowercase())).collect();
            let (x, y) = (ids.len().checked_sub(2).map(|i| ids[i]).unwrap_or(DEBUT), ids.last().copied().unwrap_or(DEBUT));
            let un = (n.saturating_sub(7)..n - 3).rev().find(|&i| est_nombre(b[i])).is_some_and(|i| b[i] == "1");
            let _ = x;
            // Le genre du nom, d'après les mots qui le précèdent d'ordinaire (« une pomme »,
            // « nombreuses pommes ») : plus sûr que « pommes restantes », trop rare.
            let paires: &[(&str, &str)] = if un { &[("un", "une"), ("petit", "petite"), ("seul", "seule")] } else { &[("nombreux", "nombreuses"), ("petits", "petites"), ("certains", "certaines"), ("premiers", "premières")] };
            let (mut m, mut f) = (0.0f32, 0.0f32);
            for (a, z) in paires {
                m += self.lm.log_p(DEBUT, self.cible.id(a), y);
                f += self.lm.log_p(DEBUT, self.cible.id(z), y);
            }
            let accord = match (un, f > m) {
                (true, false) => "restant",
                (true, true) => "restante",
                (false, false) => "restants",
                (false, true) => "restantes",
            };
            return Some(format!("{t} {accord}{}", if fin == "!" { " !" } else { "." }));
        }
        None
    }

    fn traduire_jetons(&self, mots: &[String]) -> String {
        // Le JEPA traducteur ne compte que si ses poids sont là (`poids-preentraines/jepa-traducteur`).
        let trad = if self.poids.jepa_traducteur > 0.0 && crate::jepa_traducteur::est_branche() { crate::jepa_traducteur::installe() } else { None };
        let avec_sens = self.poids.jepa > 0.0 || trad.is_some();
        let cands = self.candidats_jetons(mots, if avec_sens { self.poids.candidats } else { 1 });
        if !avec_sens || cands.len() <= 1 {
            return cands.into_iter().next().map(|c| c.0).unwrap_or_else(|| recoller(mots, !self.fr_vers_en));
        }
        let commun = if self.poids.jepa > 0.0 { encodeur_jepa() } else { None };
        // JEPA : la traduction dont le sens est le plus proche de la phrase source, en tenant
        // compte du score du décodeur (ramené à la longueur de la phrase). Le JEPA traducteur (02/12)
        // compare le sens deviné de la traduction au sens de chaque candidat, dans l'autre langue.
        let source = recoller(mots, self.fr_vers_en);
        let vs = commun.map(|e| e.sens(&source));
        let devine = trad.map(|m| m.sens_traduit(&source, self.fr_vers_en));
        let n = mots.len().max(1) as f32;
        cands
            .into_iter()
            .map(|(t, s)| {
                let c = match (commun, &vs) {
                    (Some(e), Some(vs)) => self.poids.jepa * cosinus(vs, &e.sens(&t)),
                    _ => 0.0,
                };
                let ct = match (trad, &devine) {
                    (Some(m), Some(d)) => self.poids.jepa_traducteur * cosinus(d, &m.sens(&t, !self.fr_vers_en)),
                    _ => 0.0,
                };
                (s / n + c + ct, t)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
            .unwrap_or_default()
    }

    /// Les `k` meilleures traductions distinctes (texte, score du décodeur).
    fn candidats_jetons(&self, mots: &[String], k: usize) -> Vec<(String, f32)> {
        let n = mots.len();
        let bas: Vec<String> = mots.iter().map(|m| m.to_lowercase()).collect();
        // Un nombre est toujours recopié (la table en a appris des traductions fantaisistes :
        // « 1.59 » → « ° »).
        // Un nom propre (`Poids::noms`) ou un signe de calcul : inconnu, donc recopié tel quel
        // (« Panadería Ruiz », « 4 - 9 »).
        let p = self.poids;
        let nom = |i: usize| {
            p.noms > 0
                && i > 0
                && mots[i].chars().filter(|c| c.is_alphabetic()).count() >= 2
                && mots[i].chars().next().is_some_and(char::is_uppercase)
                && mots[..i].iter().rev().find(|m| !m.trim().is_empty()).is_some_and(|avant| avant.chars().any(char::is_alphanumeric) || avant == "," || avant == ":")
                && (p.noms == 1 || {
                    let id = self.source.id(&bas[i]);
                    id == INCONNU || id >= 30_000
                })
        };
        // Un impératif absent de la table (« berechne », « converti ») : traduit comme son infinitif
        // (« berechnen », « convertire », « calcular »), seulement pour l'espagnol, l'allemand et l'italien.
        let infinitif = |m: &str| -> u32 {
            let id = self.source.id(m);
            if id != INCONNU || p.noms == 0 || !m.chars().all(char::is_alphabetic) {
                return id;
            }
            ["n", "re", "r"].iter().map(|f| self.source.id(&format!("{m}{f}"))).find(|&i| i != INCONNU && self.table.options(&[i]).next().is_some()).unwrap_or(INCONNU)
        };
        let signe = |m: &str| p.noms > 0 && matches!(m, "+" | "-" | "−" | "*" | "/" | "=" | "×" | "÷" | "→" | "|" | "€" | "$" | "£");
        let ids: Vec<u32> = bas.iter().enumerate().map(|(i, m)| if est_nombre(m) || nom(i) || signe(m) { INCONNU } else { infinitif(m) }).collect();
        // Les mots qui contiennent un chiffre : traduits dans leur ordre, sans sauter de mot
        // avant eux (« 53 boys and 44 girls » ne donne plus « 53 44 garçons et filles »).
        let nombres: u128 = (0..n).filter(|&i| bas[i].chars().any(|c| c.is_ascii_digit()) || (p.noms > 0 && (nom(i) || signe(&bas[i])))).fold(0, |m, i| m | 1u128 << i);
        let base = self.cible.mots.len() as u32;
        let p = self.poids;
        // Les options de chaque groupe de mots [i, i + l) : (mots cibles, score).
        let mut recopies: Vec<[u32; 1]> = vec![[0]; n];
        for i in 0..n {
            if self.table.options(&ids[i..i + 1]).next().is_none() || ids[i] == INCONNU {
                recopies[i] = [self.cible.connu(&bas[i]).unwrap_or(base + i as u32)];
            }
        }
        // Les faux amis de la phrase, et leur traduction imposée (en identifiants cibles).
        let sens = if p.regles { regles::sens_forces(&bas, self.fr_vers_en) } else { regles::sens_lexique(&bas, p.lexique) };
        let imposees: Vec<Option<Vec<u32>>> = sens
            .iter()
            .map(|s| {
                let c: Vec<u32> = jetons(s.2, !self.fr_vers_en).iter().map(|m| self.cible.id(&m.to_lowercase())).collect();
                (!c.is_empty() && !c.contains(&INCONNU) && s.1 - s.0 <= LONGUEUR_MAX).then_some(c)
            })
            .collect();
        let mut options: Vec<Vec<Vec<(&[u32], f32, Ordre)>>> = vec![vec![Vec::new(); LONGUEUR_MAX + 1]; n];
        for i in 0..n {
            for l in 1..=LONGUEUR_MAX.min(n - i) {
                let cle = &ids[i..i + l];
                if cle.contains(&INCONNU) {
                    break;
                }
                options[i][l] = self.table.options_ordre(cle).map(|(c, cs, sc, r)| (c, p.tm * cs + p.tm_inverse * sc + p.groupe + p.mot * c.len() as f32, r)).collect();
            }
            if options[i][1].is_empty() {
                // Mot inconnu (nom, nombre…) : recopié tel quel.
                let connu = self.cible.connu(&bas[i]).is_some();
                let tm = if connu || bas[i].chars().any(|c| c.is_ascii_digit()) || !bas[i].chars().any(char::is_alphabetic) { -1.0 } else { p.inconnu };
                options[i][1] = vec![(&recopies[i][..], tm + p.mot, ORDRE_DEFAUT)];
            }
        }
        // Faux amis (« salle » → room, pas chamber) : un groupe qui couvre ces mots doit en
        // prendre un sens permis, un groupe qui n'en couvre qu'une partie est écarté. Si rien
        // de permis n'existe dans la table, la phrase se traduit comme avant.
        for (k, &(a, z, _, permis)) in sens.iter().enumerate() {
            let permis_ok = |c: &[u32]| c.iter().any(|&w| self.cible.mots.get(w as usize).is_some_and(|m| permis.contains(&m.as_str())));
            let mut filtre = options.clone();
            let mut trouve = false;
            for i in 0..n {
                for l in 1..=LONGUEUR_MAX.min(n - i) {
                    let (d, f) = (i, i + l);
                    if f <= a || d >= z {
                        continue;
                    }
                    if d <= a && f >= z {
                        filtre[i][l].retain(|o| permis_ok(o.0));
                        trouve |= !filtre[i][l].is_empty();
                    } else {
                        filtre[i][l].clear();
                    }
                }
            }
            if !trouve && let Some(c) = &imposees[k] {
                // Rien de permis dans la table : la traduction imposée, seule sur ces mots.
                for i in 0..n {
                    for l in 1..=LONGUEUR_MAX.min(n - i) {
                        if i < z && i + l > a {
                            filtre[i][l].clear();
                        }
                    }
                }
                filtre[a][z - a] = vec![(&c[..], p.groupe + p.mot * c.len() as f32, ORDRE_DEFAUT)];
                trouve = true;
            }
            if trouve {
                options = filtre;
            }
        }
        // Avec l'ordre appris, deux hypothèses ne se confondent que si leur dernier groupe est
        // au même endroit (et a le même ordre « après », si on s'en sert).
        let avec_ordre = p.ordre != 0.0 || p.ordre_suivant != 0.0;
        let avec_suivant = p.ordre_suivant != 0.0;
        // Coût futur : la meilleure façon de traduire chaque groupe (sans contexte).
        let lm_seul = |c: &[u32]| -> f32 {
            let mut s = 0.0;
            let mut h = (INCONNU, INCONNU);
            for &w in c {
                let w = if w >= base { INCONNU } else { w };
                s += self.lm.log_p(h.0, h.1, w).max(-12.0);
                h = (h.1, w);
            }
            s
        };
        let mut futur = vec![vec![f32::NEG_INFINITY; n + 1]; n + 1];
        for i in 0..n {
            for l in 1..=LONGUEUR_MAX.min(n - i) {
                for (c, s, _) in &options[i][l] {
                    futur[i][i + l] = futur[i][i + l].max(s + p.lm * lm_seul(c));
                }
            }
        }
        for l in 2..=n {
            for i in 0..=n - l {
                let j = i + l;
                for k in i + 1..j {
                    let v = futur[i][k] + futur[k][j];
                    if v > futur[i][j] {
                        futur[i][j] = v;
                    }
                }
            }
        }
        let cout_futur = |couvert: u128| -> f32 {
            let mut s = 0.0;
            let mut i = 0;
            while i < n {
                if couvert >> i & 1 == 1 {
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j < n && couvert >> j & 1 == 0 {
                    j += 1;
                }
                s += futur[i][j];
                i = j;
            }
            s
        };
        // Les piles : une par nombre de mots source traduits ; chacune avec son index de
        // recombinaison (même couverture, même fin, même contexte → une seule hypothèse).
        let mut piles: Vec<Vec<Hyp>> = vec![Vec::new(); n + 1];
        type Cle = (u128, usize, (u32, u32), usize, [u32; 3]);
        let mut index: Vec<HashMap<Cle, usize>> = vec![HashMap::new(); n + 1];
        piles[0].push(Hyp { couvert: 0, fin: 0, debut: 0, suivant: [0.0; 3], h: (DEBUT, DEBUT), score: 0.0, estime: cout_futur(0), avant: None, choix: (0, 0, 0) });
        for k in 0..n {
            // Le faisceau : les meilleures (score + coût futur).
            index[k] = HashMap::new();
            let mut pile = std::mem::take(&mut piles[k]);
            pile.sort_by(|a, b| (b.score + b.estime).total_cmp(&(a.score + a.estime)));
            pile.truncate(p.faisceau);
            piles[k] = pile;
            for hi in 0..piles[k].len() {
                let hyp = piles[k][hi];
                let premier_libre = (0..n).find(|&i| hyp.couvert >> i & 1 == 0).unwrap_or(n);
                for i in premier_libre..n.min(premier_libre + p.distance + 1) {
                    if hyp.couvert >> i & 1 == 1 {
                        continue;
                    }
                    for l in 1..=LONGUEUR_MAX.min(n - i) {
                        let masque: u128 = ((1u128 << l) - 1) << i;
                        if hyp.couvert & masque != 0 {
                            break;
                        }
                        // Un nombre pas encore traduit est une barrière : rien après lui avant lui.
                        if options[i][l].is_empty() || (nombres & masque != 0 && i != premier_libre) || nombres & !hyp.couvert & ((1u128 << i) - 1) != 0 {
                            continue;
                        }
                        let couvert = hyp.couvert | masque;
                        // Le premier mot laissé de côté ne doit pas être trop loin derrière.
                        let libre = (0..n).find(|&x| couvert >> x & 1 == 0).unwrap_or(n);
                        if i + l > libre + p.distance + LONGUEUR_MAX {
                            continue;
                        }
                        let saut = (i as isize - hyp.fin as isize).unsigned_abs() as f32;
                        let kk = k + l;
                        let estime = cout_futur(couvert);
                        // Le placement de ce groupe par rapport au précédent : à la suite,
                        // échangé, ailleurs.
                        let place = if i == hyp.fin {
                            0
                        } else if i + l == hyp.debut {
                            1
                        } else {
                            2
                        };
                        for (o, (c, s, r)) in options[i][l].iter().enumerate() {
                            let mut h = hyp.h;
                            let mut lm = 0.0;
                            for &w in c.iter() {
                                let w = if w >= base { INCONNU } else { w };
                                lm += self.lm.log_p(h.0, h.1, w);
                                h = (h.1, w);
                            }
                            let mut score = hyp.score + s + p.lm * lm + p.distorsion * saut;
                            let suivant = [r[3], r[4], r[5]];
                            if avec_ordre {
                                score += p.ordre * r[place] + p.ordre_suivant * hyp.suivant[place];
                            }
                            if kk == n {
                                score += p.lm * self.lm.log_p(h.0, h.1, FIN);
                                if avec_suivant {
                                    score += p.ordre_suivant * suivant[if i + l == n { 0 } else { 2 }];
                                }
                            }
                            let nouvelle = Hyp { couvert, fin: i + l, debut: i, suivant, h, score, estime, avant: Some((k, hi)), choix: (i as u32, l as u32, o as u32) };
                            let cle: Cle = (couvert, i + l, h, if avec_ordre { i } else { 0 }, if avec_suivant { suivant.map(f32::to_bits) } else { [0; 3] });
                            match index[kk].entry(cle) {
                                std::collections::hash_map::Entry::Occupied(e) => {
                                    let a = &mut piles[kk][*e.get()];
                                    if a.score < score {
                                        *a = nouvelle;
                                    }
                                }
                                std::collections::hash_map::Entry::Vacant(e) => {
                                    e.insert(piles[kk].len());
                                    piles[kk].push(nouvelle);
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut finales: Vec<&Hyp> = piles[n].iter().collect();
        finales.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut r: Vec<(String, f32)> = Vec::new();
        for meilleure in finales {
            if r.len() >= k {
                break;
            }
            let t = self.reconstruire(mots, &piles, &options, meilleure, base);
            if !r.iter().any(|x| x.0 == t) {
                r.push((t, meilleure.score));
            }
        }
        if r.is_empty() {
            r.push((recoller(mots, !self.fr_vers_en), 0.0));
        }
        r
    }

    /// Le texte d'une hypothèse finale : remonter le chemin, puis la casse.
    fn reconstruire(&self, mots: &[String], piles: &[Vec<Hyp>], options: &[Vec<Vec<(&[u32], f32, Ordre)>>], meilleure: &Hyp, base: u32) -> String {
        // Remonter le chemin.
        let groupe = |h: &Hyp| options[h.choix.0 as usize][h.choix.1 as usize][h.choix.2 as usize].0;
        let mut groupes = vec![groupe(meilleure)];
        let mut av = meilleure.avant;
        while let Some((k, i)) = av {
            let h = &piles[k][i];
            if h.avant.is_some() {
                groupes.push(groupe(h));
            }
            av = h.avant;
        }
        groupes.reverse();
        let sortie: Vec<u32> = groupes.into_iter().flatten().copied().collect();
        // Les mots, avec leur casse : celle de la source pour un mot recopié ou un nom repris,
        // sinon la casse habituelle ; majuscule en tête si la source en a une.
        let source_casse: HashMap<String, &String> = mots.iter().filter(|m| m.chars().any(char::is_uppercase)).map(|m| (m.to_lowercase(), m)).collect();
        let mut texte: Vec<String> = sortie
            .iter()
            .map(|&w| {
                if w >= base {
                    return mots[(w - base) as usize].clone();
                }
                let m = &self.cible.mots[w as usize];
                if let Some(s) = source_casse.get(m) {
                    return (*s).clone();
                }
                self.casse.get(&w).cloned().unwrap_or_else(|| m.clone())
            })
            .collect();
        if mots[0].chars().next().is_some_and(char::is_uppercase)
            && let Some(premier) = texte.iter_mut().find(|m| m.chars().any(char::is_alphanumeric))
        {
            let mut c = premier.chars();
            if let Some(x) = c.next() {
                *premier = x.to_uppercase().collect::<String>() + c.as_str();
            }
        }
        recoller(&texte, !self.fr_vers_en)
    }
}

/// Charge en fond l'encodeur de sens du traducteur (≈ 30 ms à froid, mesuré le 26/11).
pub(crate) fn precharger_encodeur() {
    let _ = encodeur_jepa();
}

/// L'encodeur de sens JEPA (le même que l'aiguilleur et la bibliothèque), chargé une fois.
fn encodeur_jepa() -> Option<&'static crate::preentrainement::EncodeurSens> {
    // Architecture multi-JEPA (29/11) : un seul sens z partagé par tous les JEPA (celui de
    // l'aiguilleur), au lieu d'une copie de 68 Mo par module.
    static E: OnceLock<Option<std::sync::Arc<crate::preentrainement::EncodeurSens>>> = OnceLock::new();
    E.get_or_init(|| crate::modele::sens_installe().or_else(|| crate::figes::sens_du_depot().and_then(|o| crate::modele::installer_sens(&o).ok()))).as_deref()
}

fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (n(a) * n(b))
}

// ——— Enregistrer et charger ———

struct Ecrivain<W: Write>(W);
impl<W: Write> Ecrivain<W> {
    fn u32(&mut self, v: u32) -> std::io::Result<()> {
        self.0.write_all(&v.to_le_bytes())
    }
    fn u64(&mut self, v: u64) -> std::io::Result<()> {
        self.0.write_all(&v.to_le_bytes())
    }
    fn texte(&mut self, s: &str) -> std::io::Result<()> {
        self.u32(s.len() as u32)?;
        self.0.write_all(s.as_bytes())
    }
    /// Un tableau entier : sa longueur, puis ses valeurs (4 ou 8 octets chacune).
    fn tab_u32(&mut self, v: &[u32]) -> std::io::Result<()> {
        self.u64(v.len() as u64)?;
        let o: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.0.write_all(&o)
    }
    fn tab_f32(&mut self, v: &[f32]) -> std::io::Result<()> {
        self.u64(v.len() as u64)?;
        let o: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.0.write_all(&o)
    }
    fn tab_u64(&mut self, v: &[u64]) -> std::io::Result<()> {
        self.u64(v.len() as u64)?;
        let o: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.0.write_all(&o)
    }
}

struct Lecteur<'a> {
    o: &'a [u8],
    i: usize,
}
impl Lecteur<'_> {
    fn octets(&mut self, n: usize) -> Result<&[u8], String> {
        let r = self.o.get(self.i..self.i.checked_add(n).ok_or("fichier du traducteur abîmé")?).ok_or("fichier du traducteur tronqué")?;
        self.i += n;
        Ok(r)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.octets(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.octets(8)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.octets(4)?.try_into().unwrap()))
    }
    fn texte(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        Ok(String::from_utf8_lossy(self.octets(n)?).into_owned())
    }
    fn tab_u32(&mut self) -> Result<Vec<u32>, String> {
        let n = self.u64()? as usize;
        Ok(self.octets(n.checked_mul(4).ok_or("fichier du traducteur abîmé")?)?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect())
    }
    fn tab_f32(&mut self) -> Result<Vec<f32>, String> {
        let n = self.u64()? as usize;
        Ok(self.octets(n.checked_mul(4).ok_or("fichier du traducteur abîmé")?)?.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect())
    }
    fn tab_u64(&mut self) -> Result<Vec<u64>, String> {
        let n = self.u64()? as usize;
        Ok(self.octets(n.checked_mul(8).ok_or("fichier du traducteur abîmé")?)?.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect())
    }
}

/// Première forme du fichier (groupe par groupe, comptes du modèle de langue) : encore lue.
const ENTETE_V1: &[u8; 8] = b"PIOUTRA1";
/// Forme compacte : les tableaux tels qu'en mémoire (chargement presque immédiat).
const ENTETE: &[u8; 8] = b"PIOUTRA2";
/// Marque de l'ordre appris, ajouté à la fin du fichier (v1.6).
const MARQUE_ORDRE: &[u8; 8] = b"ORDRE-v1";

impl Traducteur {
    pub fn enregistrer(&self, chemin: &Path) -> Result<(), String> {
        if self.lm.est_compact() {
            return Err(COMPACT.into());
        }
        let f = std::fs::File::create(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
        let mut w = Ecrivain(std::io::BufWriter::new(f));
        let r: std::io::Result<()> = (|| {
            w.0.write_all(ENTETE)?;
            w.u32(u32::from(self.fr_vers_en))?;
            for v in [&self.source, &self.cible] {
                w.u32(v.mots.len() as u32)?;
                for m in &v.mots {
                    w.texte(m)?;
                }
            }
            let t = &self.table;
            // Sans l'index ni les cases vides : refaits au chargement (fichier plus petit).
            for v in [&t.cle_debut, &t.cles, &t.opt_debut, &t.cible_debut, &t.cibles] {
                w.tab_u32(v)?;
            }
            w.tab_f32(&t.lp_cs)?;
            w.tab_f32(&t.lp_sc)?;
            let lm = &self.lm;
            w.tab_u32(&lm.n1)?;
            w.u64(lm.total)?;
            w.u64(lm.nb2 as u64)?;
            w.u64(lm.nb3 as u64)?;
            let pleines: Vec<(u64, f32)> = lm.entrees().collect();
            w.tab_u64(&pleines.iter().map(|x| x.0).collect::<Vec<_>>())?;
            w.tab_f32(&pleines.iter().map(|x| x.1).collect::<Vec<_>>())?;
            let mut casse: Vec<(&u32, &String)> = self.casse.iter().collect();
            casse.sort_unstable();
            w.u32(casse.len() as u32)?;
            for (&id, m) in casse {
                w.u32(id)?;
                w.texte(m)?;
            }
            // L'ordre, à la fin : un ancien lecteur s'arrête avant et l'ignore.
            if t.a_ordre() {
                w.0.write_all(MARQUE_ORDRE)?;
                w.tab_f32(&t.ordre.iter().flat_map(|&c| decoder_ordre(c)).collect::<Vec<f32>>())?;
            }
            w.0.flush()
        })();
        r.map_err(|e| e.to_string())
    }

    /// Lu pour servir : modèle de langue en forme compacte (moins de mémoire, pas réenregistrable).
    pub fn charger(chemin: &Path) -> Result<Traducteur, String> {
        Self::charger_forme(chemin, true)
    }

    /// Lu en entier, pour être modifié et réenregistré (alleger_traduction).
    pub fn charger_complet(chemin: &Path) -> Result<Traducteur, String> {
        Self::charger_forme(chemin, false)
    }

    fn charger_forme(chemin: &Path, compact: bool) -> Result<Traducteur, String> {
        let mut t = Self::lire_fichier(chemin, compact)?;
        t.lm.reperer_nombres(&t.cible);
        Ok(t)
    }

    fn lire_fichier(chemin: &Path, compact: bool) -> Result<Traducteur, String> {
        let mut o = Vec::new();
        std::fs::File::open(chemin).and_then(|mut f| f.read_to_end(&mut o)).map_err(|e| format!("{} : {e}", chemin.display()))?;
        // Tables chiffrées (coffre) : déchiffrées en mémoire ; anciennes en clair acceptées.
        if crate::coffre::est_chiffre(&o) {
            o = crate::coffre::dechiffrer_vec(o)?;
        }
        if o.get(..8) == Some(&ENTETE_V3[..]) {
            return Self::lire_v3(&o, compact).and_then(Self::verifier);
        }
        let v1 = match o.get(..8) {
            Some(e) if e == &ENTETE[..] => false,
            Some(e) if e == &ENTETE_V1[..] => true,
            _ => return Err("ce n'est pas un fichier de traducteur".into()),
        };
        let mut l = Lecteur { o: &o, i: 8 };
        let fr_vers_en = l.u32()? == 1;
        let mut vocabs = Vec::new();
        for _ in 0..2 {
            let n = l.u32()? as usize;
            let mots = (0..n).map(|_| l.texte()).collect::<Result<Vec<String>, String>>()?;
            vocabs.push(Vocab::de(mots));
        }
        let cible = vocabs.pop().unwrap();
        let source = vocabs.pop().unwrap();
        let (table, lm) = if v1 { Self::lire_v1(&mut l)? } else { Self::lire_v2(&mut l)? };
        let nc = l.u32()? as usize;
        let mut casse = HashMap::with_capacity(nc);
        for _ in 0..nc {
            let id = l.u32()?;
            casse.insert(id, l.texte()?);
        }
        let mut table = table;
        if l.o.get(l.i..l.i + 8) == Some(&MARQUE_ORDRE[..]) {
            l.i += 8;
            let v = l.tab_f32()?;
            if v.len() != 6 * table.nb_options() {
                return Err("ordre du traducteur incohérent".into());
            }
            if !v.iter().all(|x| x.is_finite()) {
                return Err("ordre du traducteur incohérent".into());
            }
            table.ordre = v.chunks_exact(6).map(|c| coder_ordre(c.try_into().unwrap())).collect();
        }
        Self::verifier(Traducteur { source, cible, fr_vers_en, table, lm, casse, poids: Poids::default() })
    }

    /// Un fichier abîmé ne doit pas faire planter l'appli : mots cibles dans le vocabulaire,
    /// groupes de 1 à LONGUEUR_MAX mots.
    fn verifier(t: Traducteur) -> Result<Traducteur, String> {
        let nc = t.cible.mots.len() as u32;
        let tb = &t.table;
        let ok = (tb.ordre.is_empty() || tb.ordre.len() == tb.nb_options())
            && tb.cibles.iter().all(|&x| x < nc)
            && (0..tb.len()).all(|g| (1..=LONGUEUR_MAX).contains(&tb.cle(g).len())) && t.casse.keys().all(|&x| x < nc);
        if ok { Ok(t) } else { Err("fichier du traducteur incohérent".into()) }
    }

    fn lire_v1(l: &mut Lecteur) -> Result<(TableGroupes, ModeleLangue), String> {
        let n = l.u32()? as usize;
        let mut groupes: Vec<(Vec<u32>, Vec<(Vec<u32>, f32, f32)>)> = Vec::with_capacity(n);
        for _ in 0..n {
            let ls = l.u32()? as usize;
            let s: Vec<u32> = (0..ls).map(|_| l.u32()).collect::<Result<_, _>>()?;
            let no = l.u32()? as usize;
            let mut opts = Vec::with_capacity(no);
            for _ in 0..no {
                let lc = l.u32()? as usize;
                let c: Vec<u32> = (0..lc).map(|_| l.u32()).collect::<Result<_, _>>()?;
                opts.push((c, l.f32()?, l.f32()?));
            }
            groupes.push((s, opts));
        }
        groupes.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut table = TableGroupes::vide();
        for (s, opts) in &groupes {
            table.ajouter(s, opts.iter().map(|(c, a, b)| (c.as_slice(), *a, *b, None)));
        }
        drop(groupes);
        table.indexer();
        let n1n = l.u32()? as usize;
        let n1: Vec<u32> = (0..n1n).map(|_| l.u32()).collect::<Result<_, _>>()?;
        let total = l.u64()?;
        let mut tables = Vec::new();
        for _ in 0..2 {
            let n = l.u32()? as usize;
            let mut t = Vec::with_capacity(n);
            for _ in 0..n {
                let k = l.u64()?;
                t.push((k, l.u32()?));
            }
            tables.push(t);
        }
        let n3 = tables.pop().unwrap();
        let n2: HashMap<u64, u32> = tables.pop().unwrap().into_iter().collect();
        Ok((table, ModeleLangue::depuis_comptes(n1, total, &n2, n3.into_iter())))
    }

    fn lire_v2(l: &mut Lecteur) -> Result<(TableGroupes, ModeleLangue), String> {
        let mut t = TableGroupes { cle_debut: l.tab_u32()?, cles: l.tab_u32()?, opt_debut: l.tab_u32()?, cible_debut: l.tab_u32()?, cibles: l.tab_u32()?, ..Default::default() };
        t.lp_cs = l.tab_f32()?;
        t.lp_sc = l.tab_f32()?;
        // Cohérence (un fichier abîmé ne doit pas faire planter l'appli).
        let ng = t.cle_debut.len().saturating_sub(1);
        let no = t.lp_cs.len();
        let ok = !t.cle_debut.is_empty()
            && t.opt_debut.len() == ng + 1
            && t.cible_debut.len() == no + 1
            && t.lp_sc.len() == no
            && t.cle_debut.windows(2).all(|w| w[0] <= w[1])
            && t.opt_debut.windows(2).all(|w| w[0] <= w[1])
            && t.cible_debut.windows(2).all(|w| w[0] <= w[1])
            && *t.cle_debut.last().unwrap() as usize == t.cles.len()
            && *t.opt_debut.last().unwrap() as usize == no
            && *t.cible_debut.last().unwrap() as usize == t.cibles.len();
        if !ok {
            return Err("table du traducteur incohérente".into());
        }
        t.indexer();
        let n1 = l.tab_u32()?;
        let total = l.u64()?;
        let nb2 = l.u64()? as usize;
        let nb3 = l.u64()? as usize;
        let cles = l.tab_u64()?;
        let lp = l.tab_f32()?;
        if cles.len() != lp.len() || cles.len() != nb2 + nb3 || cles.contains(&VIDE) {
            return Err("modèle de langue du traducteur incohérent".into());
        }
        let mut lm = ModeleLangue { n1, total, nb2, nb3, ..Default::default() };
        lm.remplir(cles.into_iter().zip(lp).collect());
        lm.reperer_forme();
        Ok((t, lm))
    }
}

// ——— Forme compressée (PIOUTRA3) ———
//
// Les nombres entiers en longueur variable (1 octet sous 128, 2 sous 16 384…), les groupes
// source rangés dans l'ordre et écrits sans leur début commun avec le précédent, les clés du
// modèle de langue en écarts, et chaque log-probabilité remplacée par le numéro (1 octet) de la
// plus proche de 256 valeurs choisies pour elle (un « livre de codes »). Perte de précision
// mesurée par essai_traduction ; le reste du traducteur est inchangé.

const ENTETE_V3: &[u8; 8] = b"PIOUTRA3";

fn ecrire_v(o: &mut Vec<u8>, mut x: u64) {
    while x >= 0x80 {
        o.push((x as u8 & 0x7F) | 0x80);
        x >>= 7;
    }
    o.push(x as u8);
}

fn ecrire_texte_v(o: &mut Vec<u8>, s: &str) {
    ecrire_v(o, s.len() as u64);
    o.extend_from_slice(s.as_bytes());
}

/// Les 256 valeurs (au plus) qui représentent le mieux `v` : départ sur les quantiles, puis
/// quelques tours de Lloyd (chaque valeur du livre devient la moyenne de celles qu'elle code).
fn livre_de_codes(v: &[f32]) -> Vec<f32> {
    let mut s: Vec<f32> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if s.is_empty() {
        return vec![0.0];
    }
    s.sort_by(f32::total_cmp);
    let k = 256.min(s.len());
    let mut livre: Vec<f32> = (0..k).map(|i| s[(2 * i + 1) * s.len() / (2 * k)]).collect();
    livre.dedup();
    for _ in 0..12 {
        let mut somme = vec![0.0f64; livre.len()];
        let mut nb = vec![0usize; livre.len()];
        for &x in &s {
            let c = coder(&livre, x) as usize;
            somme[c] += x as f64;
            nb[c] += 1;
        }
        for c in 0..livre.len() {
            if nb[c] > 0 {
                livre[c] = (somme[c] / nb[c] as f64) as f32;
            }
        }
        livre.sort_by(f32::total_cmp);
        livre.dedup();
    }
    livre
}

/// Le numéro de la valeur du livre (trié) la plus proche de `x`.
fn coder(livre: &[f32], x: f32) -> u8 {
    let i = livre.partition_point(|&y| y < x);
    if i == 0 {
        return 0;
    }
    if i == livre.len() {
        return (livre.len() - 1) as u8;
    }
    if (x - livre[i - 1]) <= (livre[i] - x) { (i - 1) as u8 } else { i as u8 }
}

fn ecrire_livre(o: &mut Vec<u8>, livre: &[f32]) {
    ecrire_v(o, livre.len() as u64);
    for x in livre {
        o.extend_from_slice(&x.to_le_bytes());
    }
}

impl Lecteur<'_> {
    #[inline]
    fn u8(&mut self) -> Result<u8, String> {
        let Some(&b) = self.o.get(self.i) else { return Err("fichier du traducteur tronqué".into()) };
        self.i += 1;
        Ok(b)
    }
    /// Passe `n` nombres sans les décoder (chacun finit par un octet sous 0x80, dix octets au plus).
    fn sauter_v(&mut self, n: usize) -> Result<(), String> {
        let (mut reste, mut long) = (n, 0);
        let mut i = self.i;
        while reste > 0 {
            let Some(&b) = self.o.get(i) else { return Err("fichier du traducteur tronqué".into()) };
            i += 1;
            long += 1;
            if b < 0x80 {
                reste -= 1;
                long = 0;
            } else if long == 10 {
                return Err("fichier du traducteur abîmé".into());
            }
        }
        self.i = i;
        Ok(())
    }
    #[inline]
    fn v(&mut self) -> Result<u64, String> {
        // Le cas courant, sans boucle : un, deux ou trois octets.
        if let Some(&[a, b, c]) = self.o.get(self.i..self.i + 3) {
            let (a, b, c) = (a as u64, b as u64, c as u64);
            if a < 0x80 {
                self.i += 1;
                return Ok(a);
            }
            if b < 0x80 {
                self.i += 2;
                return Ok((a & 0x7F) | b << 7);
            }
            if c < 0x80 {
                self.i += 3;
                return Ok((a & 0x7F) | (b & 0x7F) << 7 | c << 14);
            }
        }
        let mut x = 0u64;
        for decalage in (0..64).step_by(7) {
            let b = self.u8()?;
            x |= ((b & 0x7F) as u64) << decalage;
            if b < 0x80 {
                return Ok(x);
            }
        }
        Err("fichier du traducteur abîmé".into())
    }
    fn v32(&mut self) -> Result<u32, String> {
        u32::try_from(self.v()?).map_err(|_| "fichier du traducteur abîmé".to_string())
    }
    fn texte_v(&mut self) -> Result<String, String> {
        let n = self.v()? as usize;
        Ok(String::from_utf8_lossy(self.octets(n)?).into_owned())
    }
    fn livre(&mut self) -> Result<Vec<f32>, String> {
        let n = self.v()? as usize;
        if n == 0 || n > 256 {
            return Err("fichier du traducteur abîmé".into());
        }
        (0..n).map(|_| self.f32()).collect()
    }
}

impl Traducteur {
    /// Enregistre en forme compressée (fichier bien plus petit, probabilités arrondies).
    pub fn enregistrer_compresse(&self, chemin: &Path) -> Result<(), String> {
        if self.lm.est_compact() {
            return Err(COMPACT.into());
        }
        let mut o: Vec<u8> = Vec::with_capacity(64 << 20);
        o.extend_from_slice(ENTETE_V3);
        o.push(u8::from(self.fr_vers_en));
        for v in [&self.source, &self.cible] {
            ecrire_v(&mut o, v.mots.len() as u64);
            for m in &v.mots {
                ecrire_texte_v(&mut o, m);
            }
        }
        // Table : groupes dans l'ordre, chacun sans son début commun avec le précédent.
        let t = &self.table;
        let (livre_cs, livre_sc) = (livre_de_codes(&t.lp_cs), livre_de_codes(&t.lp_sc));
        ecrire_v(&mut o, t.len() as u64);
        ecrire_livre(&mut o, &livre_cs);
        ecrire_livre(&mut o, &livre_sc);
        let mut ordre: Vec<usize> = (0..t.len()).collect();
        ordre.sort_unstable_by(|&a, &b| t.cle(a).cmp(t.cle(b)));
        let mut avant: &[u32] = &[];
        for &g in &ordre {
            let cle = t.cle(g);
            let commun = cle.iter().zip(avant).take_while(|(a, b)| a == b).count().min(15);
            o.push(((commun as u8) << 4) | cle.len().min(15) as u8);
            for &x in &cle[commun..] {
                ecrire_v(&mut o, x as u64);
            }
            avant = cle;
            let (a, b) = (t.opt_debut[g] as usize, t.opt_debut[g + 1] as usize);
            ecrire_v(&mut o, (b - a) as u64);
            for k in a..b {
                let c = &t.cibles[t.cible_debut[k] as usize..t.cible_debut[k + 1] as usize];
                ecrire_v(&mut o, c.len() as u64);
                for &x in c {
                    ecrire_v(&mut o, x as u64);
                }
                o.push(coder(&livre_cs, t.lp_cs[k]));
                o.push(coder(&livre_sc, t.lp_sc[k]));
            }
        }
        // Modèle de langue : clés triées, écrites en écarts.
        let lm = &self.lm;
        ecrire_v(&mut o, lm.n1.len() as u64);
        for &c in &lm.n1 {
            ecrire_v(&mut o, c as u64);
        }
        ecrire_v(&mut o, lm.total);
        ecrire_v(&mut o, lm.nb2 as u64);
        ecrire_v(&mut o, lm.nb3 as u64);
        // Les codes en mémoire sont déjà ceux du livre : recopiés tels quels.
        let mut pleines: Vec<(u64, u8)> = (0..lm.cles.len()).filter(|&i| lm.cles[i] != VIDE).map(|i| (lm.cles[i], lm.codes[i])).collect();
        pleines.sort_unstable_by_key(|x| x.0);
        ecrire_livre(&mut o, &lm.livre);
        let mut precedente = 0u64;
        for &(k, _) in &pleines {
            ecrire_v(&mut o, k - precedente);
            precedente = k;
        }
        o.extend(pleines.iter().map(|x| x.1));
        // Casse.
        let mut casse: Vec<(&u32, &String)> = self.casse.iter().collect();
        casse.sort_unstable();
        ecrire_v(&mut o, casse.len() as u64);
        let mut precedent = 0u32;
        for (&id, m) in casse {
            ecrire_v(&mut o, (id - precedent) as u64);
            precedent = id;
            ecrire_texte_v(&mut o, m);
        }
        // L'ordre, à la fin (un livre de codes par colonne), options dans l'ordre de la table
        // écrite ci-dessus.
        if t.a_ordre() {
            o.extend_from_slice(MARQUE_ORDRE);
            let livres: Vec<Vec<f32>> = (0..6).map(|k| livre_de_codes(&t.ordre.iter().map(|&r| decoder_ordre(r)[k]).collect::<Vec<f32>>())).collect();
            for livre in &livres {
                ecrire_livre(&mut o, livre);
            }
            for &g in &ordre {
                for k in t.opt_debut[g] as usize..t.opt_debut[g + 1] as usize {
                    let r = decoder_ordre(t.ordre[k]);
                    o.extend((0..6).map(|c| coder(&livres[c], r[c])));
                }
            }
        }
        std::fs::write(chemin, &o).map_err(|e| format!("{} : {e}", chemin.display()))
    }

    fn lire_v3(o: &[u8], compact: bool) -> Result<Traducteur, String> {
        let abime = || "fichier du traducteur abîmé".to_string();
        let mut l = Lecteur { o, i: 8 };
        let fr_vers_en = l.u8()? == 1;
        let mut vocabs = Vec::new();
        for _ in 0..2 {
            let n = l.v()? as usize;
            let mut mots = Vec::with_capacity(n.min(1 << 22));
            for _ in 0..n {
                mots.push(l.texte_v()?);
            }
            vocabs.push(Vocab::de(mots));
        }
        let cible = vocabs.pop().unwrap();
        let source = vocabs.pop().unwrap();
        let ng = l.v()? as usize;
        let (livre_cs, livre_sc) = (l.livre()?, l.livre()?);
        let decoder = |livre: &[f32], c: u8| livre.get(c as usize).copied().ok_or_else(abime);
        let mut t = TableGroupes::vide();
        t.cle_debut.reserve(ng);
        t.opt_debut.reserve(ng);
        let mut cle: Vec<u32> = Vec::with_capacity(LONGUEUR_MAX);
        for _ in 0..ng {
            let b = l.u8()?;
            let (commun, longueur) = ((b >> 4) as usize, (b & 15) as usize);
            if commun > cle.len() || commun > longueur {
                return Err(abime());
            }
            cle.truncate(commun);
            for _ in commun..longueur {
                cle.push(l.v32()?);
            }
            t.cles.extend_from_slice(&cle);
            t.cle_debut.push(t.cles.len() as u32);
            let no = l.v()? as usize;
            for _ in 0..no {
                let lc = l.v()? as usize;
                for _ in 0..lc {
                    let x = l.v32()?;
                    t.cibles.push(x);
                }
                t.cible_debut.push(t.cibles.len() as u32);
                let (a, b) = (l.u8()?, l.u8()?);
                let (x, y) = (decoder(&livre_cs, a)?, decoder(&livre_sc, b)?);
                if compact {
                    t.codes.push([a, b]);
                } else {
                    t.lp_cs.push(x);
                    t.lp_sc.push(y);
                }
            }
            t.opt_debut.push(t.nb_options() as u32);
        }
        if compact {
            (t.livre_cs, t.livre_sc) = (livre_cs, livre_sc);
        }
        // La place prise d'avance par les tableaux qui ont grandi est rendue.
        for v in [&mut t.cle_debut, &mut t.cles, &mut t.opt_debut, &mut t.cible_debut, &mut t.cibles] {
            v.shrink_to_fit();
        }
        t.codes.shrink_to_fit();
        t.lp_cs.shrink_to_fit();
        t.lp_sc.shrink_to_fit();
        t.indexer();
        let nn1 = l.v()? as usize;
        let n1: Vec<u32> = (0..nn1).map(|_| l.v32()).collect::<Result<_, _>>()?;
        let total = l.v()?;
        let nb2 = l.v()? as usize;
        let nb3 = l.v()? as usize;
        let livre_lm = l.livre()?;
        let n = nb2.checked_add(nb3).ok_or_else(abime)?;
        if n > o.len() {
            return Err(abime());
        }
        // Chaque clé va droit à sa case (on retient la case : 4 octets au lieu de 8).
        let mut lm = ModeleLangue { n1, total, nb2, nb3, ..Default::default() };
        if compact {
            lm.preparer_compact(n);
        } else {
            lm.preparer(n);
        }
        // Les codes suivent les n clés : repérés d'abord (un passage sur les clés), pour écrire
        // chaque code dans sa case dès qu'elle est trouvée, sans tableau des cases (4 octets
        // par entrée, des centaines de Mo pendant le chargement).
        let mut saut = Lecteur { o, i: l.i };
        saut.sauter_v(n)?;
        let codes = saut.octets(n)?;
        if codes.iter().any(|&c| c as usize >= livre_lm.len()) {
            return Err(abime());
        }
        let mut k = 0u64;
        // Par paquets : les cases d'un paquet sont d'abord toutes lues (le processeur les attend ensemble,
        // au lieu d'une par une), puis remplies dans le même ordre qu'avant.
        let mut paquet = [0u64; 32];
        for codes in codes.chunks(paquet.len()) {
            for p in paquet.iter_mut().take(codes.len()) {
                k = k.checked_add(l.v()?).ok_or_else(abime)?;
                if k == VIDE {
                    return Err(abime());
                }
                *p = k;
            }
            if compact {
                let cap = lm.empreintes.len();
                let mut lu = 0u32;
                for &k in &paquet[..codes.len()] {
                    let i = case_de(melange(k), cap);
                    lu = lu.wrapping_add(lm.empreintes[i]).wrapping_add(lm.codes[i] as u32);
                }
                std::hint::black_box(lu);
            }
            for (&c, &k) in codes.iter().zip(&paquet) {
                let i = if compact { lm.place_compacte(k) } else { lm.place(k) };
                lm.codes[i] = c;
            }
        }
        l.i = saut.i;
        lm.livre = livre_lm;
        lm.reperer_forme();
        let nc = l.v()? as usize;
        let mut casse = HashMap::with_capacity(nc.min(1 << 22));
        let mut id = 0u32;
        for _ in 0..nc {
            id = id.checked_add(l.v32()?).ok_or_else(abime)?;
            casse.insert(id, l.texte_v()?);
        }
        if l.o.get(l.i..l.i + 8) == Some(&MARQUE_ORDRE[..]) {
            l.i += 8;
            let livres: Vec<Vec<f32>> = (0..6).map(|_| l.livre()).collect::<Result<_, _>>()?;
            let codes = l.octets(t.nb_options().checked_mul(6).ok_or_else(abime)?)?;
            t.ordre = codes
                .chunks_exact(6)
                .map(|c| {
                    let mut r = [0.0; 6];
                    for k in 0..6 {
                        r[k] = decoder(&livres[k], c[k])?;
                    }
                    Ok(coder_ordre(r))
                })
                .collect::<Result<_, String>>()?;
        }
        Ok(Traducteur { source, cible, fr_vers_en, table: t, lm, casse, poids: Poids::default() })
    }
}

/// Le dossier des traducteurs : `PIOUPIOU_TRADUCTEUR`, sinon celui du dépôt.
pub fn dossier() -> PathBuf {
    std::env::var_os("PIOUPIOU_TRADUCTEUR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(crate::dossier_poids().join("poids-preentraines/traducteur")))
}

/// Les poids réglés (`poids.txt` à côté des traducteurs : « nom valeur » par ligne), sinon
/// ceux par défaut.
pub fn poids_regles(dossier: &Path) -> Poids {
    poids_du_fichier(&dossier.join("poids.txt"), Poids::default())
}

/// Les poids de `base`, changés par ceux du fichier (« nom valeur » par ligne) s'il existe (10/12).
pub fn poids_du_fichier(chemin: &Path, base: Poids) -> Poids {
    let mut p = base;
    if let Ok(t) = crate::coffre::lire_texte(chemin) {
        for l in t.lines() {
            let mut it = l.split_whitespace();
            let (Some(k), Some(v)) = (it.next(), it.next().and_then(|v| v.parse::<f32>().ok())) else { continue };
            match k {
                "tm" => p.tm = v,
                "tm_inverse" => p.tm_inverse = v,
                "lm" => p.lm = v,
                "mot" => p.mot = v,
                "groupe" => p.groupe = v,
                "distorsion" => p.distorsion = v,
                "inconnu" => p.inconnu = v,
                "faisceau" => p.faisceau = v as usize,
                "distance" => p.distance = v as usize,
                "jepa" => p.jepa = v,
                "candidats" => p.candidats = v as usize,
                "jepa_traducteur" => p.jepa_traducteur = v,
                "ordre" => p.ordre = v,
                "ordre_suivant" => p.ordre_suivant = v,
                _ => {}
            }
        }
    }
    p
}

/// Le traducteur vers l'anglais (`vers_anglais`) ou vers le français, chargé une fois.
/// `None` s'il n'a pas été appris (fichier absent).
pub fn traducteur(vers_anglais: bool) -> Option<&'static Traducteur> {
    static FR_EN: OnceLock<Option<Traducteur>> = OnceLock::new();
    static EN_FR: OnceLock<Option<Traducteur>> = OnceLock::new();
    let (cellule, nom) = if vers_anglais { (&FR_EN, "fr-en.bin") } else { (&EN_FR, "en-fr.bin") };
    cellule
        .get_or_init(|| {
            let d = dossier();
            Traducteur::charger(&d.join(nom)).ok().map(|mut t| {
                t.poids = poids_regles(&d);
                t
            })
        })
        .as_ref()
}

/// Le dossier des traducteurs espagnol, allemand et italien ↔ anglais (03/12).
pub fn dossier_langues() -> PathBuf {
    std::env::var_os("PIOUPIOU_TRADUCTEUR_LANGUES").map(PathBuf::from).unwrap_or_else(|| crate::dossier_poids().join("poids-preentraines/traducteur-langues"))
}

/// Le traducteur `langue` (« es », « de », « it ») → anglais (`vers_anglais`) ou anglais →
/// `langue`, chargé une fois ; `None` s'il n'a pas été appris (fichier absent).
pub fn traducteur_langue(langue: &str, vers_anglais: bool) -> Option<&'static Traducteur> {
    static CELLULES: [OnceLock<Option<Traducteur>>; 6] = [const { OnceLock::new() }; 6];
    let i = ["es", "de", "it"].iter().position(|l| *l == langue)?;
    let cellule = &CELLULES[i * 2 + usize::from(vers_anglais)];
    let nom = if vers_anglais { format!("{langue}-en.bin") } else { format!("en-{langue}.bin") };
    cellule
        .get_or_init(|| {
            Traducteur::charger(&dossier_langues().join(&nom)).ok().map(|mut t| {
                preparer_langue(&mut t, langue, vers_anglais);
                // Poids du décodeur (`es-en.poids`…), s'il y en a (10/12).
                t.poids = poids_du_fichier(&dossier_langues().join(nom.replace(".bin", ".poids")), t.poids);
                t
            })
        })
        .as_ref()
}

/// La liste de mots seule du traducteur `langue` → anglais (10/12, vitesse) : reconnaître la langue n'a pas besoin des
/// tables (0,7 s et 340 Mo pour les trois à la première demande). Les mêmes mots, dans le même ordre.
pub fn vocabulaire_langue(langue: &str) -> Option<&'static Vocab> {
    static CELLULES: [OnceLock<Option<Vocab>>; 3] = [const { OnceLock::new() }; 3];
    let i = ["es", "de", "it"].iter().position(|l| *l == langue)?;
    CELLULES[i].get_or_init(|| lire_vocabulaire(&dossier_langues().join(format!("{langue}-en.bin"))).ok()).as_ref()
}

/// Le vocabulaire source d'un fichier de traducteur (le premier écrit, dans les trois formats).
fn lire_vocabulaire(chemin: &Path) -> Result<Vocab, String> {
    let mut o = std::fs::read(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
    if crate::coffre::est_chiffre(&o) {
        o = crate::coffre::dechiffrer_vec(o)?;
    }
    let mut l = Lecteur { o: &o, i: 8 };
    let mots = if o.get(..8) == Some(&ENTETE_V3[..]) {
        l.u8()?;
        let n = l.v()? as usize;
        (0..n).map(|_| l.texte_v()).collect::<Result<Vec<String>, String>>()?
    } else if o.get(..8) == Some(&ENTETE[..]) || o.get(..8) == Some(&ENTETE_V1[..]) {
        l.u32()?;
        let n = l.u32()? as usize;
        (0..n).map(|_| l.texte()).collect::<Result<Vec<String>, String>>()?
    } else {
        return Err("ce n'est pas un fichier de traducteur".into());
    };
    Ok(Vocab::de(mots))
}

/// Les réglages d'un traducteur es/de/it ↔ anglais (aussi pour régler ses poids hors de l'appli).
pub fn preparer_langue(t: &mut Traducteur, langue: &str, vers_anglais: bool) {
    let Some(i) = ["es", "de", "it"].iter().position(|l| *l == langue) else { return };
    t.poids.regles = false;
    // Depuis l'anglais, seulement les noms rares : « Friday », « Museum », « Italian » ont une majuscule
    // sans être des noms propres.
    t.poids.noms = if !crate::traduction::langues_0812() { 0 } else if langue == "de" || !vers_anglais { 2 } else { 1 };
    if vers_anglais && crate::traduction::langues_0812() {
        t.poids.lexique = ["es", "de", "it"][i];
    }
}

// ——— chrF (pour régler les poids) ———

/// chrF (Popović, 2015) : F-score β = 2 sur les n-grammes de caractères (1 à 6), sans espaces.
pub fn chrf(hyp: &str, reference: &str) -> f64 {
    let a: Vec<char> = hyp.chars().filter(|c| !c.is_whitespace()).collect();
    let b: Vec<char> = reference.chars().filter(|c| !c.is_whitespace()).collect();
    let (mut p, mut r, mut k) = (0.0, 0.0, 0);
    for n in 1..=6 {
        if a.len() < n || b.len() < n {
            continue;
        }
        fn compter(v: &[char], n: usize) -> HashMap<&[char], usize> {
            let mut m: HashMap<&[char], usize> = HashMap::new();
            for w in v.windows(n) {
                *m.entry(w).or_insert(0) += 1;
            }
            m
        }
        let (ca, cb) = (compter(&a, n), compter(&b, n));
        let commun: usize = ca.iter().map(|(g, &x)| x.min(cb.get(g).copied().unwrap_or(0))).sum();
        p += commun as f64 / (a.len() - n + 1) as f64;
        r += commun as f64 / (b.len() - n + 1) as f64;
        k += 1;
    }
    if k == 0 {
        return 0.0;
    }
    let (p, r) = (p / k as f64, r / k as f64);
    if p + r == 0.0 { 0.0 } else { 5.0 * p * r / (4.0 * p + r) }
}

// ——— Apprentissage ———

/// Alignement IBM 2 « diagonal » (fast_align) : pour chaque mot cible, le mot source le plus
/// probable (ou aucun). `paires` : (source, cible).
pub fn aligner_sens(paires: &[(Vec<u32>, Vec<u32>)], iterations: usize, afficher: &dyn Fn(&str)) -> Vec<Vec<i16>> {
    let (a, _) = aligner_sens_table(paires, iterations, afficher);
    a
}

/// Comme `aligner_sens`, et rend aussi la table t(cible | source) apprise (pour aligner
/// d'autres paires sans la réapprendre : `viterbi`).
pub fn aligner_sens_table(paires: &[(Vec<u32>, Vec<u32>)], iterations: usize, afficher: &dyn Fn(&str)) -> (Vec<Vec<i16>>, HashMap<u64, f32>) {
    const NUL: u32 = u32::MAX >> 11;
    const P0: f32 = 0.08;
    const LAMBDA: f32 = 4.0;
    let cle = |s: u32, c: u32| ((s as u64) << 32) | c as u64;
    let mut t: HashMap<u64, f32> = HashMap::new();
    let lire = |t: &HashMap<u64, f32>, s: u32, c: u32, premier: bool| -> f32 { if premier { 1.0 } else { t.get(&cle(s, c)).copied().unwrap_or(1e-7) } };
    for it in 0..iterations {
        let premier = it == 0;
        let mut compte: HashMap<u64, f32> = HashMap::with_capacity(t.len().max(1 << 20));
        let mut total: HashMap<u32, f32> = HashMap::new();
        let mut proba = Vec::new();
        for (s, c) in paires {
            let (m, n) = (s.len() as f32, c.len() as f32);
            for (j, &e) in c.iter().enumerate() {
                proba.clear();
                let diag: Vec<f32> = (0..s.len()).map(|i| (-LAMBDA * ((i as f32 + 0.5) / m - (j as f32 + 0.5) / n).abs()).exp()).collect();
                let zd: f32 = diag.iter().sum();
                let pnul = P0 * lire(&t, NUL, e, premier);
                let mut z = pnul;
                for (i, &f) in s.iter().enumerate() {
                    let v = (1.0 - P0) * diag[i] / zd * lire(&t, f, e, premier);
                    proba.push(v);
                    z += v;
                }
                if z <= 0.0 {
                    continue;
                }
                *compte.entry(cle(NUL, e)).or_insert(0.0) += pnul / z;
                *total.entry(NUL).or_insert(0.0) += pnul / z;
                for (i, &f) in s.iter().enumerate() {
                    let q = proba[i] / z;
                    *compte.entry(cle(f, e)).or_insert(0.0) += q;
                    *total.entry(f).or_insert(0.0) += q;
                }
            }
        }
        for (k, v) in compte.iter_mut() {
            *v /= total.get(&((k >> 32) as u32)).copied().unwrap_or(1.0).max(1e-9);
        }
        // Les toutes petites probabilités ne servent plus : moins de mémoire.
        compte.retain(|_, v| *v > 1e-5);
        compte.shrink_to_fit();
        t = compte;
        afficher(&format!("  itération {} : {} paires de mots", it + 1, t.len()));
    }
    let a = viterbi(&t, paires);
    (a, t)
}

/// Le meilleur mot source de chaque mot cible (ou aucun), avec une table t déjà apprise.
pub fn viterbi(t: &HashMap<u64, f32>, paires: &[(Vec<u32>, Vec<u32>)]) -> Vec<Vec<i16>> {
    const NUL: u32 = u32::MAX >> 11;
    const P0: f32 = 0.08;
    const LAMBDA: f32 = 4.0;
    let cle = |s: u32, c: u32| ((s as u64) << 32) | c as u64;
    let lire = |t: &HashMap<u64, f32>, s: u32, c: u32, _premier: bool| -> f32 { t.get(&cle(s, c)).copied().unwrap_or(1e-7) };
    paires
        .iter()
        .map(|(s, c)| {
            let (m, n) = (s.len() as f32, c.len() as f32);
            c.iter()
                .enumerate()
                .map(|(j, &e)| {
                    let mut meilleur = (-1i16, P0 * lire(&t, NUL, e, false));
                    for (i, &f) in s.iter().enumerate() {
                        let d = (-LAMBDA * ((i as f32 + 0.5) / m - (j as f32 + 0.5) / n).abs()).exp();
                        let v = (1.0 - P0) * d * lire(&t, f, e, false);
                        if v > meilleur.1 {
                            meilleur = (i as i16, v);
                        }
                    }
                    meilleur.0
                })
                .collect()
        })
        .collect()
}

/// Les deux alignements réunis (grow-diag-final-and) : points (i source, j cible).
pub fn symetriser(m: usize, n: usize, s_vers_c: &[i16], c_vers_s: &[i16]) -> Vec<(usize, usize)> {
    // s_vers_c[j] = i (pour chaque mot cible j) ; c_vers_s[i] = j (pour chaque mot source i).
    let a: std::collections::HashSet<(usize, usize)> = s_vers_c.iter().enumerate().filter(|(_, i)| **i >= 0).map(|(j, &i)| (i as usize, j)).collect();
    let b: std::collections::HashSet<(usize, usize)> = c_vers_s.iter().enumerate().filter(|(_, j)| **j >= 0).map(|(i, &j)| (i, j as usize)).collect();
    let mut points: std::collections::HashSet<(usize, usize)> = a.intersection(&b).copied().collect();
    let union: std::collections::HashSet<(usize, usize)> = a.union(&b).copied().collect();
    let aligne_s = |p: &std::collections::HashSet<(usize, usize)>, i: usize| p.iter().any(|x| x.0 == i);
    let aligne_c = |p: &std::collections::HashSet<(usize, usize)>, j: usize| p.iter().any(|x| x.1 == j);
    let voisins: [(isize, isize); 8] = [(-1, 0), (0, -1), (1, 0), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)];
    loop {
        let mut ajoute = false;
        let actuels: Vec<(usize, usize)> = points.iter().copied().collect();
        for (i, j) in actuels {
            for (di, dj) in voisins {
                let (ni, nj) = (i as isize + di, j as isize + dj);
                if ni < 0 || nj < 0 || ni as usize >= m || nj as usize >= n {
                    continue;
                }
                let q = (ni as usize, nj as usize);
                if !points.contains(&q) && union.contains(&q) && (!aligne_s(&points, q.0) || !aligne_c(&points, q.1)) {
                    points.insert(q);
                    ajoute = true;
                }
            }
        }
        if !ajoute {
            break;
        }
    }
    // final-and : un point de l'union dont les deux mots sont encore seuls.
    let mut reste: Vec<(usize, usize)> = union.difference(&points).copied().collect();
    reste.sort_unstable();
    for q in reste {
        if !aligne_s(&points, q.0) && !aligne_c(&points, q.1) {
            points.insert(q);
        }
    }
    let mut v: Vec<(usize, usize)> = points.into_iter().collect();
    v.sort_unstable();
    v
}

/// Les groupes de mots cohérents avec l'alignement (Koehn) : ((début, fin) source, (début, fin) cible).
pub fn extraire_groupes(m: usize, n: usize, points: &[(usize, usize)]) -> Vec<((usize, usize), (usize, usize))> {
    let mut r = Vec::new();
    for i1 in 0..m {
        for i2 in i1..m.min(i1 + LONGUEUR_MAX) {
            let dans: Vec<usize> = points.iter().filter(|p| p.0 >= i1 && p.0 <= i2).map(|p| p.1).collect();
            let (Some(&j1), Some(&j2)) = (dans.iter().min(), dans.iter().max()) else { continue };
            if j2 - j1 >= LONGUEUR_MAX {
                continue;
            }
            // Aucun mot cible du groupe aligné hors du groupe source.
            if points.iter().any(|p| p.1 >= j1 && p.1 <= j2 && (p.0 < i1 || p.0 > i2)) {
                continue;
            }
            r.push(((i1, i2 + 1), (j1, j2 + 1)));
        }
    }
    let _ = n;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mots_et_phrase() {
        assert_eq!(jetons("L'homme a 3,5 kg, n'est-ce pas ?", true), ["L'", "homme", "a", "3,5", "kg", ",", "n'", "est-ce", "pas", "?"]);
        assert_eq!(jetons("I don't know.", false), ["I", "don", "'t", "know", "."]);
        assert_eq!(recoller(&jetons("L'homme a 3,5 kg, n'est-ce pas ?", true), true), "L'homme a 3,5 kg, n'est-ce pas ?");
        assert_eq!(recoller(&jetons("I don't know (really).", false), false), "I don't know (really).");
        assert_eq!(recoller(&jetons("He said \"yes\".", false), false), "He said \"yes\".");
    }

    #[test]
    fn placements_des_groupes() {
        // « la maison bleue » → « the blue house » : la→the, maison→house, bleue→blue.
        let points = [(0, 0), (1, 2), (2, 1)];
        let a = |i: usize, j: usize| points.contains(&(i, j));
        assert_eq!(placements(&a, 3, 3, (0, 1), (0, 1)), (0, 2)); // « la » : en tête, puis ailleurs
        assert_eq!(placements(&a, 3, 3, (2, 3), (1, 2)), (2, 1)); // « bleue » : échangé avec « maison »
        assert_eq!(placements(&a, 3, 3, (1, 2), (2, 3)), (1, 2)); // « maison » : échangé, puis la fin ailleurs
        let mut c = Comptes::new();
        compter_groupes(&mut c, &[10, 11, 12], &[20, 21, 22], &points);
        let e = c[&(vec![12], vec![21])];
        assert_eq!((e[0], e[1 + 2], e[4 + 1]), (1, 1, 1));
    }

    #[test]
    fn chrf_identique_et_different() {
        assert!((chrf("le chat dort", "le chat dort") - 1.0).abs() < 1e-9);
        assert!(chrf("le chien mange", "le chat dort") < 0.5);
    }

    #[test]
    fn groupes_coherents() {
        // « la maison bleue » ↔ « the blue house » : la↔the, maison↔house, bleue↔blue.
        let points = [(0, 0), (1, 2), (2, 1)];
        let g = extraire_groupes(3, 3, &points);
        assert!(g.contains(&((1, 3), (1, 3))), "maison bleue ↔ blue house");
        assert!(g.contains(&((0, 3), (0, 3))));
        assert!(!g.contains(&((0, 2), (0, 2))), "« la maison » n'est pas « the blue »");
    }

    #[test]
    fn petit_traducteur_appris() {
        let fr = ["la maison bleue", "la maison", "le chat", "le chat bleu", "la voiture bleue", "une maison", "une voiture", "une voiture rouge", "la maison rouge"];
        let en = ["the blue house", "the house", "the cat", "the blue cat", "the blue car", "a house", "a car", "a red car", "the red house"];
        let t = apprendre_petit(&fr, &en);
        assert_eq!(t.traduire("le chat"), "the cat");
        assert_eq!(t.traduire("une maison"), "a house");
        assert_eq!(t.traduire("La maison"), "The house", "la majuscule de tête");
    }

    #[test]
    fn fichiers_compact_et_compresse() {
        let fr = ["la maison bleue", "la maison", "le chat", "le chat bleu", "la voiture bleue", "une maison", "une voiture", "une voiture rouge", "la maison rouge"];
        let en = ["the blue house", "the house", "the cat", "the blue cat", "the blue car", "a house", "a car", "a red car", "the red house"];
        let t = apprendre_petit(&fr, &en);
        let d = std::env::temp_dir().join(format!("pioupiou-trad-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        t.enregistrer(&d.join("v2.bin")).unwrap();
        t.enregistrer_compresse(&d.join("v3.bin")).unwrap();
        for nom in ["v2.bin", "v3.bin"] {
            let r = Traducteur::charger(&d.join(nom)).unwrap();
            assert_eq!(r.table.len(), t.table.len(), "{nom}");
            assert_eq!(r.lm.nb_trigrammes(), t.lm.nb_trigrammes(), "{nom}");
            for s in ["le chat", "une maison", "La maison rouge"] {
                assert_eq!(r.traduire(s), t.traduire(s), "{nom} : {s}");
            }
        }
        // Un fichier tronqué est refusé, sans planter.
        let o = std::fs::read(d.join("v3.bin")).unwrap();
        std::fs::write(d.join("abime.bin"), &o[..o.len() / 2]).unwrap();
        assert!(Traducteur::charger(&d.join("abime.bin")).is_err());
        let _ = std::fs::remove_dir_all(&d);
        let mut o = Vec::new();
        ecrire_v(&mut o, 300);
        assert_eq!(Lecteur { o: &o, i: 0 }.v().unwrap(), 300);
    }

    #[test]
    fn questions_sans_auxiliaire() {
        let q = |s: &str| recoller(&questions::sans_auxiliaire(jetons(s, false)), false);
        assert_eq!(q("How long did Jeremy walk?"), "How long Jeremy has walked?");
        assert_eq!(q("How many towels does Maria have now?"), "How many towels Maria has now?");
        assert_eq!(q("How many cookies did he eat?"), "How many cookies he has eaten?");
        assert_eq!(q("How many chairs do they have in the backyard?"), "How many chairs have they in the backyard?");
        assert_eq!(q("How many customers did he have at the start?"), "How many customers has he at the start?");
        assert_eq!(q("How many towels did Maria have?"), "How many towels Maria had?");
        assert_eq!(q("How much money did the farmer spend?"), "How much money the farmer has spent?");
        assert_eq!(q("How many more wrappers than bottle caps did Danny find at the park?"), "How many more wrappers than bottle caps Danny has found at the park?");
        assert_eq!(q("How many shirts did Mr. Brown buy?"), "How many shirts Mr. Brown has bought?");
        assert_eq!(q("How many times did we stop?"), "How many times we have stopped?");
        assert_eq!(q("How many hours does she work?"), "How many hours she works?");
        assert_eq!(q("How many seashells does she now have?"), "How many seashells has she now?");
        assert_eq!(q("If she gave 34, how many towels did Maria end up with?"), "If she gave 34, how many towels Maria has ended up with?");
        assert_eq!(q("What did they study?"), "What they have studied?");
        assert_eq!(questions::passe("try"), "tried");
        assert_eq!((nombre_vers("13.95", true), nombre_vers("1,000", true), nombre_vers("0,5", false), nombre_vers("53", true)), ("13,95".into(), "1000".into(), "0.5".into(), "53".into()));
        assert_eq!(questions::troisieme("watch"), "watches");
        // Inchangées : pas une question, négation, pas d'interrogatif, auxiliaire seul.
        for s in ["Did he eat the cake?", "Why did he not come?", "He did eat 3 cookies.", "How many did?", "Why don't you come?"] {
            assert_eq!(q(s), recoller(&jetons(s, false), false), "{s}");
        }
    }

    /// Avec le traducteur du dépôt : ce qui reste, et les nombres gardés dans l'ordre.
    #[test]
    fn restes_et_nombres_avec_le_vrai_traducteur() {
        let Some(t) = traducteur(false) else { return };
        let r = t.traduire("How many cookies are left?");
        assert!(r.starts_with("Combien de ") && r.ends_with(" reste-t-il ?"), "{r}");
        assert_eq!(t.traduire("How many are left?"), "Combien en reste-t-il ?");
        let r = t.traduire("How much money does she have left?");
        assert!(r.starts_with("Combien d'") && r.ends_with(" lui reste-t-il ?"), "{r}");
        assert!(t.traduire("He has 49 dollars left.").ends_with(" restants."));
        assert!(t.traduire("Turn left at the bank.").contains("gauche"));
        for (en, nombres) in [("There were 53 boys and 44 girls.", ["53", "44"]), ("He ate 2 sweet cookies and 5 salty cookies.", ["2", "5"]), ("It costs $ 1.59 and $ 4.01.", ["1,59", "4,01"])] {
            let r = t.traduire(en);
            let vus: Vec<&str> = r.split(|c: char| !(c.is_ascii_digit() || c == ',')).filter(|x| x.chars().any(|c| c.is_ascii_digit())).collect();
            assert_eq!(vus, nombres, "{en} → {r}");
        }
    }

    /// Kneser-Ney : les probabilités d'une histoire font 1 (à peu près : le mot inconnu est
    /// pénalisé), le modèle traduit, et les deux formes de fichier le relisent tel quel.
    #[test]
    fn modele_de_langue_kneser_ney() {
        let fr = ["la maison bleue", "la maison", "le chat", "le chat bleu", "la voiture bleue", "une maison", "une voiture", "une voiture rouge", "la maison rouge"];
        let en = ["the blue house", "the house", "the cat", "the blue cat", "the blue car", "a house", "a car", "a red car", "the red house"];
        let mut t = apprendre_petit(&fr, &en);
        let mut tri = Vec::new();
        for e in en.iter().chain(["the cat is blue", "a blue house", "the red car is a car"].iter()) {
            let ids: Vec<u32> = jetons(e, false).iter().map(|m| t.cible.id(&m.to_lowercase())).collect();
            trigrammes_de(&ids, &mut tri);
        }
        t.lm = ModeleLangue::apprendre_kn(tri.clone(), t.cible.mots.len(), 1, 0.0);
        assert!(t.lm.est_kneser_ney());
        let (the, blue) = (t.cible.id("the"), t.cible.id("blue"));
        for (a, b) in [(DEBUT, DEBUT), (DEBUT, the), (the, blue), (blue, the)] {
            let somme: f32 = (FIN..t.cible.mots.len() as u32).map(|w| t.lm.log_p(a, b, w).exp()).sum();
            assert!((0.9..1.05).contains(&somme), "{a} {b} : {somme}");
        }
        assert!(t.lm.log_p(DEBUT, DEBUT, the) > t.lm.log_p(DEBUT, DEBUT, blue));
        assert_eq!(t.traduire("le chat"), "the cat");
        let d = std::env::temp_dir().join(format!("pioupiou-trad-kn-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        t.enregistrer(&d.join("v2.bin")).unwrap();
        t.enregistrer_compresse(&d.join("v3.bin")).unwrap();
        for nom in ["v2.bin", "v3.bin"] {
            let r = Traducteur::charger(&d.join(nom)).unwrap();
            assert!(r.lm.est_kneser_ney(), "{nom}");
            assert!((r.lm.log_p(the, blue, t.cible.id("house")) - t.lm.log_p(the, blue, t.cible.id("house"))).abs() < 0.1, "{nom}");
            assert_eq!(r.traduire("une voiture rouge"), t.traduire("une voiture rouge"), "{nom}");
        }
        // Lu pour servir (compact) : pas réenregistrable ; lu en entier : oui, à l'identique.
        let r = Traducteur::charger(&d.join("v3.bin")).unwrap();
        assert!(r.enregistrer_compresse(&d.join("v4.bin")).is_err());
        let r = Traducteur::charger_complet(&d.join("v3.bin")).unwrap();
        r.enregistrer_compresse(&d.join("v4.bin")).unwrap();
        assert_eq!(std::fs::read(d.join("v3.bin")).unwrap(), std::fs::read(d.join("v4.bin")).unwrap());
        let _ = std::fs::remove_dir_all(&d);
        assert!(!apprendre_petit(&fr, &en).lm.est_kneser_ney());
        // Élagué : moins de n-grammes, mêmes traductions ici.
        let e = ModeleLangue::apprendre_kn(tri, t.cible.mots.len(), 1, 1.0);
        assert!(e.nb_trigrammes() < t.lm.nb_trigrammes(), "{} / {}", e.nb_trigrammes(), t.lm.nb_trigrammes());
        t.lm = e;
        assert_eq!(t.traduire("le chat"), "the cat");
    }

    /// Les tables apprises par lots sont celles apprises d'un coup.
    #[test]
    fn tables_par_lots_identiques() {
        let paires: Vec<(Vec<u32>, Vec<u32>)> = vec![(vec![10, 11, 12], vec![20, 22, 21]), (vec![10, 11], vec![20, 21]), (vec![13, 11, 12], vec![23, 22, 21]), (vec![10, 14], vec![20, 24])];
        let points: Vec<Vec<(usize, usize)>> = vec![vec![(0, 0), (1, 2), (2, 1)], vec![(0, 0), (1, 1)], vec![(0, 0), (1, 2), (2, 1)], vec![(0, 0), (1, 1)]];
        let mut comptes = Comptes::new();
        for (k, (s, c)) in paires.iter().enumerate() {
            compter_groupes(&mut comptes, s, c, &points[k]);
        }
        let (d1, i1) = construire_tables(comptes, 1, 20);
        let p8: Vec<Vec<(u8, u8)>> = points.iter().map(|p| p.iter().map(|&(i, j)| (i as u8, j as u8)).collect()).collect();
        let (d2, i2) = tables_par_lots(&paires, &p8, 3, 1, 20, &|_| {});
        let vue = |t: &HashMap<Vec<u32>, Vec<Option_>>| {
            let mut v: Vec<(Vec<u32>, Vec<u32>, i32, i32)> = t.iter().flat_map(|(s, o)| o.iter().map(|x| (s.clone(), x.cible.clone(), (x.lp_cs * 1000.0) as i32, (x.lp_sc * 1000.0) as i32))).collect();
            v.sort();
            v
        };
        assert_eq!(vue(&d1), vue(&d2));
        assert_eq!(vue(&i1), vue(&i2));
    }

    /// Un traducteur appris sur quelques phrases (pour les tests).
    fn apprendre_petit(fr: &[&str], en: &[&str]) -> Traducteur {
        let mut cf = HashMap::new();
        let mut ce = HashMap::new();
        for s in fr {
            for m in jetons(s, true) {
                *cf.entry(m.to_lowercase()).or_insert(0) += 1;
            }
        }
        for s in en {
            for m in jetons(s, false) {
                *ce.entry(m.to_lowercase()).or_insert(0) += 1;
            }
        }
        let (vf, ve) = (Vocab::depuis_comptes(cf, 1), Vocab::depuis_comptes(ce, 1));
        let paires: Vec<(Vec<u32>, Vec<u32>)> = fr
            .iter()
            .zip(en)
            .map(|(a, b)| (jetons(a, true).iter().map(|m| vf.id(&m.to_lowercase())).collect(), jetons(b, false).iter().map(|m| ve.id(&m.to_lowercase())).collect()))
            .collect();
        let rien = |_: &str| {};
        let a = aligner_sens(&paires, 15, &rien);
        let inv: Vec<(Vec<u32>, Vec<u32>)> = paires.iter().map(|(s, c)| (c.clone(), s.clone())).collect();
        let b = aligner_sens(&inv, 15, &rien);
        let mut comptes = Comptes::new();
        for (k, (s, c)) in paires.iter().enumerate() {
            let points = symetriser(s.len(), c.len(), &a[k], &b[k]);
            compter_groupes(&mut comptes, s, c, &points);
        }
        let table = TableGroupes::depuis(construire_tables(comptes, 1, 20).0);
        let lm = ModeleLangue::apprendre(&paires.iter().map(|p| p.1.clone()).collect::<Vec<_>>(), ve.mots.len(), 1);
        Traducteur { source: vf, cible: ve, fr_vers_en: true, table, lm, casse: HashMap::new(), poids: Poids::default() }
    }
}

/// Les deux tables (source → cible et cible → source) à partir des mêmes comptes, sans copier
/// les comptes (moins de mémoire) : p(c|s) et p(s|c), les `garder` meilleures traductions de
/// chaque groupe vu au moins `min` fois (un mot seul : toujours gardé).
pub fn construire_tables(comptes: Comptes, min: u32, garder: usize) -> (HashMap<Vec<u32>, Vec<Option_>>, HashMap<Vec<u32>, Vec<Option_>>) {
    let mut par_source: HashMap<&[u32], u32> = HashMap::new();
    let mut par_cible: HashMap<&[u32], u32> = HashMap::new();
    for ((s, c), e) in &comptes {
        *par_source.entry(s).or_insert(0) += e[0];
        *par_cible.entry(c).or_insert(0) += e[0];
    }
    let mut directe: HashMap<Vec<u32>, Vec<Option_>> = HashMap::new();
    let mut inverse: HashMap<Vec<u32>, Vec<Option_>> = HashMap::new();
    for ((s, c), e) in &comptes {
        let n = e[0];
        if s.contains(&INCONNU) || c.contains(&INCONNU) {
            continue;
        }
        let lp_cs = (n as f32 / par_source[s.as_slice()] as f32).ln();
        let lp_sc = (n as f32 / par_cible[c.as_slice()] as f32).ln();
        if n >= min || s.len() == 1 {
            directe.entry(s.clone()).or_default().push(Option_ { cible: c.clone(), lp_cs, lp_sc, ordre: Some(ordre_depuis(&e[1..7])) });
        }
        if n >= min || c.len() == 1 {
            inverse.entry(c.clone()).or_default().push(Option_ { cible: s.clone(), lp_cs: lp_sc, lp_sc: lp_cs, ordre: Some(ordre_depuis(&e[7..13])) });
        }
    }
    drop(par_source);
    drop(par_cible);
    drop(comptes);
    for t in [&mut directe, &mut inverse] {
        for opts in t.values_mut() {
            trier_options(opts, garder);
        }
    }
    (directe, inverse)
}

/// Les `garder` meilleures traductions d'abord.
fn trier_options(opts: &mut Vec<Option_>, garder: usize) {
    opts.sort_by(|a, b| (b.lp_cs + 0.4 * b.lp_sc).total_cmp(&(a.lp_cs + 0.4 * a.lp_sc)));
    opts.truncate(garder);
    opts.shrink_to_fit();
}

/// Comme `construire_tables` sur toutes les paires alignées (`points[k]` : mots alignés de la
/// paire k), en `lots` passes : chaque passe ne compte que les groupes source d'un lot (répartis
/// par empreinte), d'où bien moins de mémoire. Tous les comptes d'un groupe source sont dans son
/// lot ; ceux des groupes cibles (pour p(s|c)) sont comptés d'abord, par empreinte.
pub fn tables_par_lots(
    paires: &[(Vec<u32>, Vec<u32>)],
    points: &[Vec<(u8, u8)>],
    lots: usize,
    min: u32,
    garder: usize,
    afficher: &dyn Fn(&str),
) -> (HashMap<Vec<u32>, Vec<Option_>>, HashMap<Vec<u32>, Vec<Option_>>) {
    let pts = |k: usize| points[k].iter().map(|&(i, j)| (i as usize, j as usize)).collect::<Vec<_>>();
    let mut par_cible: HashMap<u64, u32> = HashMap::new();
    for (k, (s, c)) in paires.iter().enumerate() {
        for (_, (j1, j2)) in extraire_groupes(s.len(), c.len(), &pts(k)) {
            *par_cible.entry(hacher_groupe(&c[j1..j2])).or_insert(0) += 1;
        }
    }
    afficher(&format!("  {} groupes cibles", par_cible.len()));
    let mut directe: HashMap<Vec<u32>, Vec<Option_>> = HashMap::new();
    let mut inverse: HashMap<Vec<u32>, Vec<Option_>> = HashMap::new();
    for lot in 0..lots {
        let mut comptes = Comptes::new();
        let retenir = |g: &[u32]| (hacher_groupe(g) % lots as u64) as usize == lot;
        for (k, (s, c)) in paires.iter().enumerate() {
            compter_groupes_si(&mut comptes, s, c, &pts(k), &retenir);
        }
        let mut par_source: HashMap<&[u32], u32> = HashMap::new();
        for ((s, _), e) in &comptes {
            *par_source.entry(s).or_insert(0) += e[0];
        }
        let nb = comptes.len();
        for ((s, c), e) in &comptes {
            let n = e[0];
            if s.contains(&INCONNU) || c.contains(&INCONNU) {
                continue;
            }
            let lp_cs = (n as f32 / par_source[s.as_slice()] as f32).ln();
            let lp_sc = (n as f32 / par_cible.get(&hacher_groupe(c)).copied().unwrap_or(n).max(n) as f32).ln();
            if n >= min || s.len() == 1 {
                directe.entry(s.clone()).or_default().push(Option_ { cible: c.clone(), lp_cs, lp_sc, ordre: Some(ordre_depuis(&e[1..7])) });
            }
            if n >= min || c.len() == 1 {
                inverse.entry(c.clone()).or_default().push(Option_ { cible: s.clone(), lp_cs: lp_sc, lp_sc: lp_cs, ordre: Some(ordre_depuis(&e[7..13])) });
            }
        }
        drop(par_source);
        drop(comptes);
        for opts in directe.values_mut() {
            if opts.capacity() > opts.len() {
                trier_options(opts, garder);
            }
        }
        for opts in inverse.values_mut() {
            if opts.len() > garder {
                trier_options(opts, garder);
            }
        }
        afficher(&format!("  lot {}/{lots} : {nb} paires de groupes · {} + {} groupes", lot + 1, directe.len(), inverse.len()));
    }
    for t in [&mut directe, &mut inverse] {
        for opts in t.values_mut() {
            trier_options(opts, garder);
        }
    }
    (directe, inverse)
}

