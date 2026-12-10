// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Correcteur d'orthographe maison (session « orthographe », 28/11).
//!
//! Il s'appuie sur ce que disent des millions de phrases bien écrites : combien de fois chaque
//! mot apparaît, et combien de fois deux mots se suivent (`poids-preentraines/orthographe/fr.bin`
//! et `en.bin`, comptés par `src/bin/orthographe_compter.rs` sur les corpus de textes publics,
//! jamais sur les questions d'un banc).
//!
//! Pour chaque mot du texte, il essaie quelques remplaçants :
//! - un mot inconnu : les mots connus à une lettre près, ou qui ne diffèrent que par les accents ;
//! - un mot connu : ses homophones (a/à, et/est, son/sont…) et ses autres terminaisons
//!   (pluriel, accord, conjugaison : partit/partis, mange/mangent, aller/allé…).
//!
//! Un remplaçant n'est retenu que si les mots voisins le rendent beaucoup plus probable que le
//! mot écrit. Dans le doute, le mot reste tel quel : mieux vaut laisser une faute que d'en créer.

use std::collections::HashMap;
use std::sync::OnceLock;

/// 10/12 : l'italien, l'espagnol et l'allemand (demande de Tony).
#[path = "orthographe_langues.rs"]
pub mod langues;

/// Un morceau du texte : un mot (en minuscules, apostrophe droite) ou une ponctuation qui compte.
#[derive(Debug, Clone)]
pub struct Jeton {
    pub debut: usize,
    pub fin: usize,
    /// La forme comptée : le mot en minuscules (« l' », « école »), « , », ou « </s> ».
    pub forme: String,
    pub mot: bool,
}

/// Ce qui précède l'apostrophe d'une élision française : « l'école » se lit « l' » + « école ».
const ELISIONS: &[&str] = &["l", "d", "j", "m", "t", "s", "n", "c", "qu", "jusqu", "lorsqu", "puisqu", "quoiqu", "presqu", "quelqu"];

/// Fin de phrase.
pub const FIN: &str = "</s>";

/// Les jetons du texte. Les nombres deviennent « 0 », la fin d'une phrase « </s> ».
pub fn jetons(s: &str) -> Vec<Jeton> {
    let mut r = Vec::new();
    let c: Vec<(usize, char)> = s.char_indices().collect();
    let mut i = 0;
    let fin_octet = |k: usize| if k < c.len() { c[k].0 } else { s.len() };
    while i < c.len() {
        let (o, x) = c[i];
        if x.is_alphabetic() {
            let mut j = i;
            let mut forme = String::new();
            loop {
                while j < c.len() && c[j].1.is_alphabetic() {
                    forme.extend(c[j].1.to_lowercase());
                    j += 1;
                }
                // Une apostrophe entre deux lettres : élision française, ou mot anglais (« don't »).
                if j + 1 < c.len() && matches!(c[j].1, '\'' | '’') && c[j + 1].1.is_alphabetic() {
                    if ELISIONS.contains(&forme.as_str()) {
                        forme.push('\'');
                        j += 1;
                        break;
                    }
                    forme.push('\'');
                    j += 1;
                    continue;
                }
                break;
            }
            r.push(Jeton { debut: o, fin: fin_octet(j), forme, mot: true });
            i = j;
        } else if x.is_ascii_digit() {
            let mut j = i;
            while j < c.len() && (c[j].1.is_ascii_digit() || (matches!(c[j].1, ',' | '.') && j + 1 < c.len() && c[j + 1].1.is_ascii_digit())) {
                j += 1;
            }
            r.push(Jeton { debut: o, fin: fin_octet(j), forme: "0".into(), mot: false });
            i = j;
        } else {
            match x {
                ',' => r.push(Jeton { debut: o, fin: fin_octet(i + 1), forme: ",".into(), mot: false }),
                '.' | '!' | '?' | ';' | ':' | '\n' | '…' | '(' | ')' | '«' | '»' | '"' => {
                    if r.last().is_some_and(|j: &Jeton| j.forme != FIN) {
                        r.push(Jeton { debut: o, fin: fin_octet(i + 1), forme: FIN.into(), mot: false });
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
    r
}

/// Les comptes d'une langue : mots et paires de mots qui se suivent.
pub struct Table {
    mots: Vec<String>,
    comptes: Vec<u32>,
    index: crate::traducteur::IndexMots,
    /// Mot sans accents → mots qui s'écrivent pareil sans accents.
    sans_accents: HashMap<String, Vec<u32>>,
    /// Paires (a << 32 | b), triées, et leurs comptes.
    cles: Vec<u64>,
    paires: Vec<u32>,
    total: f64,
}

const MAGIQUE: &[u8; 4] = b"ORT1";

impl Table {
    pub fn depuis_octets(o: &[u8]) -> Option<Table> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o).ok()?;
        let o: &[u8] = &clair;
        let mut p = 0usize;
        let mut lire = |n: usize| -> Option<&[u8]> {
            let s = o.get(p..p + n)?;
            p += n;
            Some(s)
        };
        if lire(4)? != MAGIQUE {
            return None;
        }
        let u32_ = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let n = u32_(lire(4)?) as usize;
        let (mut mots, mut comptes) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for _ in 0..n {
            let l = u16::from_le_bytes(lire(2)?.try_into().ok()?) as usize;
            mots.push(String::from_utf8(lire(l)?.to_vec()).ok()?);
            comptes.push(u32_(lire(4)?));
        }
        let m = u32_(lire(4)?) as usize;
        let (mut cles, mut paires) = (Vec::with_capacity(m), Vec::with_capacity(m));
        for _ in 0..m {
            cles.push(u64::from_le_bytes(lire(8)?.try_into().ok()?));
            paires.push(u32_(lire(4)?));
        }
        Some(Table::nouvelle(mots, comptes, cles, paires))
    }

    pub fn nouvelle(mots: Vec<String>, comptes: Vec<u32>, cles: Vec<u64>, paires: Vec<u32>) -> Table {
        let index = crate::traducteur::IndexMots::de(&mots);
        let mut sans_accents: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, m) in mots.iter().enumerate() {
            let s = sans_accent(m);
            if s != *m || sans_accents.contains_key(&s) || index.chercher(&mots, &s).is_some() {
                sans_accents.entry(s).or_default().push(i as u32);
            }
        }
        let total = comptes.iter().map(|&c| c as f64).sum::<f64>().max(1.0);
        Table { mots, comptes, index, sans_accents, cles, paires, total }
    }

    pub fn vers_octets(&self) -> Vec<u8> {
        let mut o = MAGIQUE.to_vec();
        o.extend((self.mots.len() as u32).to_le_bytes());
        for (m, c) in self.mots.iter().zip(&self.comptes) {
            o.extend((m.len() as u16).to_le_bytes());
            o.extend(m.as_bytes());
            o.extend(c.to_le_bytes());
        }
        o.extend((self.cles.len() as u32).to_le_bytes());
        for (k, c) in self.cles.iter().zip(&self.paires) {
            o.extend(k.to_le_bytes());
            o.extend(c.to_le_bytes());
        }
        o
    }

    /// Le nombre de mots, et le mot numéro `i` avec son compte (`mot_cache.rs`).
    pub(crate) fn nombre(&self) -> usize {
        self.mots.len()
    }
    pub(crate) fn mot(&self, i: usize) -> (&str, u32) {
        (&self.mots[i], self.comptes[i])
    }

    fn id(&self, m: &str) -> Option<u32> {
        self.index.chercher(&self.mots, m)
    }

    /// Combien de fois ce mot a été vu.
    pub fn compte(&self, m: &str) -> u32 {
        self.id(m).map_or(0, |i| self.comptes[i as usize])
    }

    /// Combien de fois `b` suit `a`.
    pub fn paire(&self, a: &str, b: &str) -> u32 {
        let (Some(a), Some(b)) = (self.id(a), self.id(b)) else { return 0 };
        let k = (a as u64) << 32 | b as u64;
        self.cles.binary_search(&k).map_or(0, |i| self.paires[i])
    }

    /// log P(b | a), lissé vers la fréquence de b.
    pub(crate) fn log_suite(&self, a: &str, b: &str) -> f64 {
        const MU: f64 = 20.0;
        let pb = (self.compte(b) as f64 + 0.1) / self.total;
        let ca = self.compte(a) as f64;
        ((self.paire(a, b) as f64 + MU * pb) / (ca + MU)).ln()
    }
}

/// Le mot sans accents ni cédille.
pub fn sans_accent(m: &str) -> String {
    m.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            x => x,
        })
        .collect()
}

pub fn table(en: bool) -> Option<&'static Table> {
    static FR: OnceLock<Option<Table>> = OnceLock::new();
    static EN: OnceLock<Option<Table>> = OnceLock::new();
    let (cellule, nom) = if en { (&EN, "en") } else { (&FR, "fr") };
    cellule
        .get_or_init(|| {
            let o = std::fs::read(crate::dossier_poids().join(format!("poids-preentraines/orthographe/{nom}.bin"))).ok()?;
            Table::depuis_octets(&o)
        })
        .as_ref()
}

/// Groupes de mots qui se prononcent pareil ou presque : l'un se met à la place de l'autre.
const HOMOPHONES_FR: &[&[&str]] = &[
    &["a", "à"],
    &["ou", "où"],
    &["et", "est"],
    &["son", "sont"],
    &["on", "ont"],
    &["ce", "se"],
    &["ces", "ses"],
    &["c'", "s'"],
    &["la", "là"],
    &["sa", "ça"],
    &["peu", "peux", "peut"],
    &["leur", "leurs"],
    &["quel", "quelle", "quels", "quelles"],
    &["tout", "tous"],
    &["du", "dû"],
    &["sur", "sûr"],
    &["mais", "mes"],
    &["près", "prêt"],
    &["voir", "voire"],
    &["foi", "fois", "foie"],
    &["quand", "quant"],
    &["ni", "n'y"],
    &["si", "s'y"],
    &["dans", "d'en"],
    &["notre", "nôtre"],
    &["votre", "vôtre"],
    &["cour", "cours", "court"],
    &["mer", "mère", "maire"],
    &["vers", "vert", "verre"],
    &["censé", "sensé"],
    &["davantage"],
];

const HOMOPHONES_EN: &[&[&str]] = &[
    &["their", "there", "they're"],
    &["its", "it's"],
    &["your", "you're"],
    &["then", "than"],
    &["to", "too"],
    &["lose", "loose"],
    &["affect", "effect"],
    &["affects", "effects"],
    &["whose", "who's"],
    &["accept", "except"],
    &["were", "where"],
    &["weather", "whether"],
    &["principal", "principle"],
    &["advice", "advise"],
    &["quiet", "quite"],
    &["passed", "past"],
    &["brake", "break"],
    &["hear", "here"],
    &["know", "no"],
    &["knew", "new"],
    &["peace", "piece"],
    &["of", "off"],
    &["week", "weak"],
];

/// Terminaisons qui s'échangent : accord, pluriel, conjugaison.
const FINS_FR: &[&[&str]] = &[
    // Infinitif, participe, « vous » : « il faut manger », « j'ai mangé ». Le genre et le nombre du
    // participe dépendent d'un mot souvent loin : ils ne s'échangent pas sur les seuls voisins.
    &["é", "er", "ez"],
    &["ais", "ait", "aient"],
    &["e", "es", "ent"],
    &["s", "t", "d", "x", ""],
    &["is", "it", "i", "ie", "ies", "ient"],
    &["us", "ut", "u", "ue", "ues"],
    &["rai", "rais", "rait", "raient", "ra", "ras"],
    &["al", "aux"],
    &["eau", "eaux"],
    &["eu", "eux"],
];

const FINS_EN: &[&[&str]] = &[
    &["", "s", "es", "ed", "d"],
    &["y", "ies", "ied"],
];

/// `a` et `b` sont-ils dans un même groupe d'homophones ?
fn homophone(a: &str, b: &str, en: bool) -> bool {
    (if en { HOMOPHONES_EN } else { HOMOPHONES_FR }).iter().any(|g| g.contains(&a) && g.contains(&b))
}

/// Les remplaçants possibles d'un mot connu.
fn variantes(m: &str, en: bool, t: &Table) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let ajouter = |c: String, v: &mut Vec<String>| {
        if c != m && !c.is_empty() && !v.contains(&c) && t.compte(&c) > 0 && !accents_perdus(&c, t) {
            v.push(c);
        }
    };
    for g in if en { HOMOPHONES_EN } else { HOMOPHONES_FR } {
        if g.contains(&m) {
            for x in g.iter() {
                ajouter(x.to_string(), &mut v);
            }
        }
    }
    // Les petits mots (« les », « des », « aux ») ne changent pas de nombre : c'est le nom qui
    // s'accorde à eux, pas l'inverse.
    if m.chars().count() >= 4 && !m.contains('\'') {
        for g in if en { FINS_EN } else { FINS_FR } {
            for f in g.iter() {
                if let Some(racine) = m.strip_suffix(f)
                    && racine.chars().count() >= 2
                {
                    for autre in g.iter() {
                        ajouter(format!("{racine}{autre}"), &mut v);
                    }
                }
            }
        }
    }
    if let Some(ids) = t.sans_accents.get(&sans_accent(m)) {
        for &i in ids {
            ajouter(t.mots[i as usize].clone(), &mut v);
        }
    }
    v
}

/// Un mot écrit sans ses accents dans certains textes (« competentes », « present ») : la forme
/// accentuée est bien plus fréquente. Ce n'est pas un remplaçant.
fn accents_perdus(c: &str, t: &Table) -> bool {
    let n = t.compte(c);
    t.sans_accents.get(&sans_accent(c)).is_some_and(|ids| ids.iter().any(|&i| t.mots[i as usize] != c && t.comptes[i as usize] >= n.saturating_mul(5).max(1) && sans_accent(&t.mots[i as usize]) != t.mots[i as usize]))
}

/// Les chaînes à une lettre près (ajout, retrait, remplacement, inversion).
fn a_une_lettre(c: &[char]) -> Vec<Vec<char>> {
    const LETTRES: &str = "abcdefghijklmnopqrstuvwxyzàâäéèêëîïôöùûüçœ'";
    let mut v = Vec::new();
    for i in 0..=c.len() {
        for l in LETTRES.chars() {
            let mut s = c.to_vec();
            s.insert(i, l);
            v.push(s);
            if i < c.len() && c[i] != l {
                let mut s = c.to_vec();
                s[i] = l;
                v.push(s);
            }
        }
        if i < c.len() {
            let mut s = c.to_vec();
            s.remove(i);
            v.push(s);
        }
        if i + 1 < c.len() && c[i] != c[i + 1] {
            let mut s = c.to_vec();
            s.swap(i, i + 1);
            v.push(s);
        }
    }
    v
}

/// Une correction voisine qui gagne presque autant rend la première ambiguë.
const ECART_RIVAL: f64 = 4.0;
const COUT_UNE: f64 = 1.0;
const COUT_DEUX: f64 = 5.0;

/// Les mots connus proches d'un mot inconnu, avec leur coût : accents seuls (le moins cher),
/// une lettre, deux lettres.
fn voisins(m: &str, t: &Table, deux: bool) -> Vec<(String, f64)> {
    let c: Vec<char> = m.chars().collect();
    let mut v: Vec<(String, f64)> = Vec::new();
    let sa = sans_accent(m);
    let essayer = |s: String, cout: f64, v: &mut Vec<(String, f64)>| {
        if s == m || t.compte(&s) == 0 || accents_perdus(&s, t) {
            return;
        }
        let cout = if sans_accent(&s) == sa { 0.3 } else { cout };
        match v.iter_mut().find(|x| x.0 == s) {
            Some(x) => x.1 = x.1.min(cout),
            None => v.push((s, cout)),
        }
    };
    let un = a_une_lettre(&c);
    for s in &un {
        essayer(s.iter().collect(), COUT_UNE, &mut v);
    }
    if deux && (3..=12).contains(&c.len()) {
        for s in &un {
            for s2 in a_une_lettre(s) {
                let s2: String = s2.iter().collect();
                if t.id(&s2).is_some() {
                    essayer(s2, COUT_DEUX, &mut v);
                }
            }
        }
    }
    if let Some(ids) = t.sans_accents.get(&sa) {
        for &i in ids {
            essayer(t.mots[i as usize].clone(), 0.3, &mut v);
        }
    }
    v
}

const PRONOMS_SUJETS: &[&str] = &["je", "j'", "tu", "il", "elle", "on", "nous", "vous", "ils", "elles"];
const DET_PLURIEL: &[&str] = &["les", "des", "ces", "mes", "tes", "ses", "nos", "vos", "leurs", "plusieurs", "quelques", "aux"];
const DET_MASCULIN: &[&str] = &["le", "un", "ce", "cet", "mon", "ton", "son", "du", "au"];
const DET_FEMININ: &[&str] = &["la", "une", "cette", "ma", "ta", "sa"];
const DET_SINGULIER: &[&str] = &["l'", "notre", "votre", "leur", "chaque"];
const AUX_AVOIR: &[&str] = &["ai", "as", "a", "avons", "avez", "ont", "avais", "avait", "avions", "aviez", "avaient", "aurai", "auras", "aura", "aurons", "aurez", "auront", "aurais", "aurait", "auraient"];
const ETRE_SINGULIER: &[&str] = &["est", "était", "sera", "serait", "fut"];
const ETRE_PLURIEL: &[&str] = &["sont", "étaient", "seront", "seraient", "furent"];

/// Pronoms compléments qui peuvent se glisser entre le sujet et le verbe (« tu m'avais »).
const COMPLEMENTS: &[&str] = &["m'", "t'", "l'", "me", "te", "se", "s'", "lui", "leur", "le", "la", "les", "y", "en", "ne", "n'", "nous", "vous"];

/// Le sujet d'un verbe en position `i` : le pronom juste avant, en sautant les compléments.
fn pronom_sujet(f: &[String], i: usize) -> Option<&str> {
    let mut k = i;
    for _ in 0..3 {
        if k == 0 {
            return None;
        }
        k -= 1;
        let x = f[k].as_str();
        if matches!(x, "je" | "j'" | "tu" | "il" | "elle" | "on" | "ils" | "elles") {
            return Some(x);
        }
        // « nous », « vous » : sujet seulement en tête de proposition.
        if matches!(x, "nous" | "vous") && (k == 0 || f[k - 1] == FIN || f[k - 1] == ",") {
            return Some(x);
        }
        if !COMPLEMENTS.contains(&x) {
            return None;
        }
    }
    None
}

/// Une terminaison de verbe va-t-elle avec ce pronom sujet ?
fn va_avec(pronom: &str, verbe: &str) -> bool {
    let fins: &[&str] = match pronom {
        "je" | "j'" => &["ai", "ais", "rai", "rais", "s", "x", "e"],
        "tu" => &["as", "ais", "ras", "rais", "s", "x", "es"],
        "il" | "elle" | "on" => &["a", "ait", "ra", "rait", "t", "d", "e"],
        "nous" => &["ons"],
        "vous" => &["ez", "es"],
        _ => &["ont", "aient", "ront", "raient", "ent"],
    };
    fins.iter().any(|f| verbe.ends_with(f))
}

/// Le genre (féminin ?) et le nombre (pluriel ?) d'un nom précédé d'un déterminant.
fn nom_accorde(f: &[String], i: usize, t: &Table) -> Option<(bool, bool)> {
    if i == 0 || !f[i].chars().all(char::is_alphabetic) || f[i].chars().count() < 3 {
        return None;
    }
    let d = f[i - 1].as_str();
    let pluriel = if DET_PLURIEL.contains(&d) {
        true
    } else if DET_MASCULIN.contains(&d) || DET_FEMININ.contains(&d) || DET_SINGULIER.contains(&d) {
        false
    } else {
        return None;
    };
    if DET_MASCULIN.contains(&d) {
        return Some((false, false));
    }
    if DET_FEMININ.contains(&d) {
        return Some((true, false));
    }
    let n = &f[i];
    let singulier = if pluriel { n.strip_suffix(['s', 'x']).filter(|s| t.compte(s) > 0).unwrap_or(n) } else { n };
    let m = t.paire("le", singulier) + t.paire("un", singulier);
    let fe = t.paire("la", singulier) + t.paire("une", singulier);
    if m + fe < 5 {
        return None;
    }
    if fe >= 4 * m.max(1) {
        Some((true, pluriel))
    } else if m >= 4 * fe.max(1) {
        Some((false, pluriel))
    } else {
        None
    }
}

/// Le participe passé `w` accordé (féminin ?, pluriel ?), s'il en est un et si la forme existe.
fn participe_accorde(w: &str, fem: bool, pl: bool, t: &Table) -> Option<String> {
    let bases = [Some(w), w.strip_suffix("es"), w.strip_suffix('e'), w.strip_suffix('s')];
    let base = bases.into_iter().flatten().find(|b| {
        let n = t.compte(b).max(1);
        let apres_aux = ["a", "ai", "ont", "avait", "avoir", "été", "est", "sont", "suis", "être"].iter().map(|x| t.paire(x, b)).sum::<u32>();
        let feminin = t.compte(&format!("{b}e"));
        b.chars().count() >= 3
            && feminin * 50 >= n
            // « -é » : participe du premier groupe, même rare (« garé ») ; les autres doivent se
            // voir après un auxiliaire (« pris », « offert », « parti »).
            && ((b.ends_with('é') && feminin >= 2) || (b.ends_with(['i', 'u', 't', 's']) && apres_aux >= 20 && apres_aux * 10 >= n))
    })?;
    // « plus » n'est pas « plu » + s : le mot écrit est un autre mot, bien plus courant.
    if w != base && t.compte(w) > 20 * t.compte(base) {
        return None;
    }
    let mut r = base.to_string();
    if fem {
        r.push('e');
    }
    if pl && !(r.ends_with('s')) {
        r.push('s');
    }
    (r != w && t.compte(&r) >= 3).then_some(r)
}

/// Un adjectif en -e (« magnifique ») mis au nombre voulu.
fn adjectif_au_nombre(w: &str, pl: bool, t: &Table) -> Option<String> {
    let base = w.strip_suffix('s').unwrap_or(w);
    if matches!(base, "vite" | "ensemble" | "encore" | "presque" | "même" | "autre" | "toute" | "comme" | "contre" | "entre" | "quelque") || !base.ends_with('e') || base.ends_with("ée") || base.chars().count() < 4 || t.compte(base) < 3 || t.compte(&format!("{base}s")) < 3 {
        return None;
    }
    let r = if pl { format!("{base}s") } else { base.to_string() };
    (r != w && t.compte(&r) * 20 >= t.compte(w)).then_some(r)
}

/// Accords qui dépendent d'un mot plus loin que le voisin : le participe après « avoir » avec
/// le complément placé avant (« les fleurs que tu m'as offertes »), et l'attribut ou le
/// participe après « être » avec le sujet (« les résultats seront publiés »).
fn accords_lointains(f: &mut [String], touchable: &[bool], change: &mut [bool], t: &Table) {
    for i in 2..f.len() {
        if !touchable[i] || !f[i].chars().all(char::is_alphabetic) {
            continue;
        }
        let aux = f[i - 1].clone();
        let mut cible: Option<String> = None;
        if AUX_AVOIR.contains(&aux.as_str()) {
            // … N que|qu' [sujet, pronoms] avoir PARTICIPE
            let mut k = i - 1;
            let mut q = None;
            while k > 0 && i - 1 - k <= 4 {
                k -= 1;
                if f[k] == FIN || f[k] == "," {
                    break;
                }
                if f[k] == "que" || f[k] == "qu'" {
                    q = Some(k);
                    break;
                }
            }
            if let Some(q) = q
                && q >= 2
                // « une fois qu'on a exécuté » : « fois » n'est pas le complément.
                && !matches!(f[q - 1].as_str(), "fois" | "façon" | "manière" | "sorte" | "condition")
                && let Some((fem, pl)) = nom_accorde(f, q - 1, t)
            {
                cible = participe_accorde(&f[i], fem, pl, t);
            }
        } else if ETRE_SINGULIER.contains(&aux.as_str()) || ETRE_PLURIEL.contains(&aux.as_str()) {
            let pl_aux = ETRE_PLURIEL.contains(&aux.as_str());
            let mut k = i - 2;
            // Verbe pronominal (« s'est brisé ») : l'accord suit le sujet seulement si rien ne
            // suit le participe (« se sont notifié mutuellement l'accomplissement » : non).
            let apres = f.get(i + 1).map(String::as_str).unwrap_or(FIN);
            if matches!(f[k].as_str(), "s'" | "se") && !matches!(apres, FIN | "," | "en" | "à" | "dans" | "sur" | "par" | "pour" | "contre") {
                continue;
            }
            if matches!(f[k].as_str(), "s'" | "se" | "ne" | "n'") && k > 0 {
                k -= 1;
            }
            let sujet = match f[k].as_str() {
                "il" => Some((false, false)),
                "elle" => Some((true, false)),
                "ils" => Some((false, true)),
                "elles" => Some((true, true)),
                "qui" if k >= 2 => {
                    // Après une virgule, « qui » reprend souvent un nom plus loin.
                    if f[k - 1] == "," { None } else { nom_accorde(f, k - 1, t) }
                }
                _ => (k >= 1 && (k == 1 || f[k - 2] == FIN || f[k - 2] == ",")).then(|| nom_accorde(f, k, t)).flatten().or_else(|| {
                    // Le premier nom de la proposition : « Les résultats du concours seront… ».
                    let mut s = k;
                    while s > 0 && f[s - 1] != FIN && f[s - 1] != "," {
                        s -= 1;
                    }
                    let entre_ok = s + 2 <= k && k - s <= 5 && f[s + 2..=k].iter().all(|x| x.chars().all(|c| c.is_alphabetic() || c == '\'') && !PRONOMS_SUJETS.contains(&x.as_str()) && x != "que" && x != "qui" && x != "qu'");
                    if entre_ok && f[s + 2..=k].first().is_some_and(|x| matches!(x.as_str(), "de" | "du" | "des" | "d'")) { nom_accorde(f, s + 1, t) } else { None }
                }),
            };
            if let Some((fem, pl)) = sujet
                && pl == pl_aux
            {
                cible = participe_accorde(&f[i], fem, pl, t).or_else(|| adjectif_au_nombre(&f[i], pl, t));
            }
        }
        if let Some(c) = cible {
            f[i] = c;
            change[i] = true;
        }
    }
}

/// Un mot rare dont une autre forme est connue (pluriel, féminin, conjugaison) : pas une faute.
fn bien_forme(m: &str, en: bool, t: &Table) -> bool {
    if en && m.ends_with("'s") {
        return true;
    }
    let fins: &[&str] = if en { &["s", "es", "ed", "ing", "er", "ly"] } else { &["s", "x", "e", "es", "ent", "er", "é", "ée", "és", "ées", "ant", "ante", "antes", "ants", "ez", "ons", "ait", "ais", "aient", "era", "eront"] };
    fins.iter().filter_map(|f| m.strip_suffix(f)).filter(|b| b.chars().count() >= 3).any(|b| {
        let autres: &[&str] = if en { &["", "e", "s"] } else { &["er", "é", "ant", "ante", "e", "es", "s", ""] };
        let autres = if b.chars().count() == 3 { &autres[..autres.len().min(2)] } else { autres };
        autres.iter().any(|a| { let x = format!("{b}{a}"); x != m && t.compte(&x) >= if en { 30 } else { 3 } })
    })
}

/// `b` est `a` avec une lettre doublée ou dédoublée (« tomorow » / « tomorrow », « untill » / « until »).
fn lettre_doublee(a: &str, b: &str) -> bool {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (court, long) = if x.len() < y.len() { (x, y) } else { (y, x) };
    if long.len() != court.len() + 1 {
        return false;
    }
    (1..long.len()).any(|k| long[k] == long[k - 1] && long[..k] == court[..k] && long[k + 1..] == court[k..])
}

fn memes_lettres(a: &str, b: &str) -> bool {
    let tri = |x: &str| { let mut v: Vec<char> = x.chars().collect(); v.sort(); v };
    a.chars().next() == b.chars().next() && tri(a) == tri(b)
}

/// `c` est-il `m` avec une faute de frappe ou d'accent plausible ? Une consonne mise pour une autre change
/// trop souvent de mot (« tchat » n'est pas « tchad »).
fn faute_de_frappe(m: &str, c: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (sans_accent(m).chars().collect(), sans_accent(c).chars().collect());
    if a == b {
        // Un accent final fait un autre mot (« franchisé » n'est pas « franchise »).
        let participe = |x: &str| ["é", "ée", "és", "ées"].iter().any(|f| x.ends_with(f));
        return (m.chars().last() == c.chars().last() || m.is_ascii()) && (participe(c) || !participe(m));
    }
    if a.len() != b.len() {
        return true;
    }
    let diff: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
    let voyelle = |x: char| "aeiouy".contains(x);
    diff.len() != 1 || (diff[0] > 0 && voyelle(a[diff[0]]) && voyelle(b[diff[0]]))
}

const ETRE: &[&str] = &["suis", "es", "est", "sommes", "êtes", "sont", "étais", "était", "étions", "étiez", "étaient", "sera", "seront", "serait", "seraient", "été", "être"];

/// Un mot connu changé en un autre : seulement si sa place le permet. Les voisins seuls ne suffisent pas
/// (« vous pouvez renommer la page » n'est pas « renommé », « la facture échue » n'est pas « échut »).
fn echange_permis(f: &[String], i: usize, c: &str) -> bool {
    let m = f[i].as_str();
    let avant = if i == 0 { FIN } else { f[i - 1].as_str() };
    let avoir_etre = AUX_AVOIR.contains(&avant) || ETRE.contains(&avant);
    // Des mots que le sens seul distingue, ou dont l'accent ne se retire pas sans risque.
    if matches!((m, c), ("ces", "ses") | ("ses", "ces") | ("où", "ou") | ("dû", "du") | ("sûr", "sur") | ("prêt", "près") | ("ça", "sa") | ("là", "la")) {
        return false;
    }
    match (m, c) {
        ("et", "est") => return matches!(avant, "il" | "elle" | "on" | "qui" | "c'" | "n'" | "cela" | "ça"),
        ("est", "et") => return false,
        // « semblable à Pickle » : « a » seulement après un sujet, ou devant un participe.
        ("à", "a") => return matches!(avant, "il" | "elle" | "on" | "qui" | "y" | "ça" | "cela") || f.get(i + 1).is_some_and(|x| x.ends_with('é')),
        _ => {}
    }
    if homophone(m, c, false) {
        return true;
    }
    // Mêmes lettres, autres accents : on en ajoute, on n'en retire pas ; l'accent final fait un participe.
    if sans_accent(m) == sans_accent(c) {
        let (n_m, n_c) = (m.chars().filter(|x| !x.is_ascii()).count(), c.chars().filter(|x| !x.is_ascii()).count());
        if n_c <= n_m {
            return false;
        }
        let participe = |x: &str| ["é", "ée", "és", "ées"].iter().any(|f| x.ends_with(f));
        return participe(m) == participe(c) || avoir_etre;
    }
    // Infinitif, participe, « vous » : le mot d'avant décide.
    if c.ends_with('é') && (m.ends_with("er") || m.ends_with("ez")) {
        return avoir_etre;
    }
    if c.ends_with("er") && (m.ends_with('é') || m.ends_with("ez")) {
        return matches!(avant, "à" | "de" | "d'" | "pour" | "sans" | "peut" | "peux" | "pouvez" | "pouvons" | "peuvent" | "doit" | "dois" | "devez" | "devons" | "doivent" | "veut" | "veux" | "voulez" | "voulons" | "veulent" | "faut" | "va" | "vais" | "vas" | "allez" | "allons" | "vont") && !(matches!(avant, "à" | "de" | "d'" | "pour" | "sans") && m.ends_with("ez") && i == 0);
    }
    if c.ends_with("ez") && (m.ends_with('é') || m.ends_with("er")) {
        return avant == "vous" && (i == 1 || f[i - 2] == FIN || f[i - 2] == ",");
    }
    // Le nombre d'un nom ou d'un verbe a ses propres gardes, plus bas.
    let nombre = |a: &str, b: &str| b.strip_suffix(['s', 'x']) == Some(a);
    if nombre(m, c) || nombre(c, m) || c.ends_with("ent") || m.ends_with("ent") {
        return true;
    }
    // Le reste est de la conjugaison : il faut un pronom sujet, que le mot écrit contredit.
    // « est-il soumis » : un sujet inversé ne dit pas la forme du participe.
    let inverse = i >= 2 && (AUX_AVOIR.contains(&f[i - 2].as_str()) || ETRE.contains(&f[i - 2].as_str()));
    !inverse && pronom_sujet(f, i).is_some_and(|p| va_avec(p, c) && !va_avec(p, m))
}

/// En anglais, les seuls échanges que les voisins suffisent à décider.
fn echange_anglais(m: &str, c: &str) -> bool {
    !matches!((m, c), ("off", "of") | ("of", "off") | ("were", "where") | ("where", "were") | ("too", "to") | ("then", "than") | ("there", "their") | ("you're", "your") | ("its", "it's") | ("it's", "its") | ("than", "then") | ("hear", "here"))
}

/// Un mot mal écrit si souvent dans les textes comptés qu'il y est connu (« premiere », « recieved »,
/// « aujourdhui ») : un mot voisin est incomparablement plus fréquent, et ses voisins de phrase le réclament.
fn faute_courante(f: &[String], i: usize, majuscule: bool, t: &Table) -> Option<String> {
    let m = &f[i];
    let n = m.chars().count();
    let k = t.compte(m);
    if n < 4 || k > 1000 {
        return None;
    }
    let avant = if i == 0 { FIN } else { f[i - 1].as_str() };
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let vues = |x: &str| t.paire(avant, x) + t.paire(x, apres);
    let note = |x: &str| t.log_suite(avant, x) + t.log_suite(x, apres);
    let sa = sans_accent(m);
    let mut cs: Vec<(f64, String)> = voisins(m, t, false)
        .into_iter()
        .filter(|(c, _)| {
            // Les accents seuls (ou l'apostrophe) manquent : 50 fois plus fréquent suffit. Une lettre fausse :
            // mille fois, et le mot écrit est très rare (un vrai mot rare n'est pas une faute).
            let accents = sans_accent(c) == sa || c.replace('\'', "") == *m;
            let assez = if accents { t.compte(c) >= k.saturating_mul(50) } else { n >= 6 && k <= 30 && !majuscule && faute_de_frappe(m, c) && !bien_forme(m, c.contains('\'') || f.iter().any(|x| x == "the"), t) && t.compte(c) >= k.saturating_mul(1000) };
            let participe = |x: &str| ["é", "ée", "és", "ées"].iter().any(|f| x.ends_with(f));
            let assez = assez && !(participe(c) && !participe(m)) && (!majuscule || t.compte(c) >= 2000) && (!accents || m.is_ascii() || m.chars().last() == c.chars().last());
            assez && vues(c) >= 5 && vues(c) >= 20 * vues(m) && note(c) - note(m) >= 4.0
        })
        .map(|(c, cout)| (note(&c) - cout, c))
        .collect();
    cs.sort_by(|a, b| b.0.total_cmp(&a.0));
    match cs.as_slice() {
        [] => None,
        [seul] => Some(seul.1.clone()),
        [a, b, ..] => (a.0 - b.0 >= 2.5).then(|| a.1.clone()),
    }
}

/// Le verbe que son pronom sujet, juste devant, réclame : « je peut » → « peux », « tu a » → « as »,
/// « nous somme » → « sommes », « je ne sait » → « sais », « on c'est » → « s'est », « il ma dit » → « m'a dit ».
fn verbe_du_sujet(f: &[String], i: usize, t: &Table) -> Option<String> {
    if i == 0 {
        return None;
    }
    let m = f[i].as_str();
    match (f[i - 1].as_str(), m) {
        ("vais" | "vas" | "allons" | "allez" | "vont" | "grâce" | "jusqu'" | "quant", "a") => return Some("à".into()),
        ("a" | "aura" | "aurait" | "eu" | "avoir" | "avait", "lieux") if f.get(i + 1).is_none_or(|x| !matches!(x.as_str(), "communs" | "publics")) => return Some("lieu".into()),
        _ => {}
    }
    let s = if matches!(f[i - 1].as_str(), "ne" | "n'") && i >= 2 { i - 2 } else { i - 1 };
    let p = f[s].as_str();
    // « elle », « nous », « vous » sont aussi compléments (« pour elle ») : sujets en tête de proposition seulement.
    let tete = s == 0 || matches!(f[s - 1].as_str(), FIN | "," | "que" | "qu'" | "et" | "mais" | "car" | "donc" | "si" | "quand");
    if !(matches!(p, "je" | "j'" | "tu" | "il" | "on") || (tete && matches!(p, "elle" | "nous" | "ils" | "elles"))) {
        return None;
    }
    let (il, je) = (matches!(p, "il" | "elle" | "on"), matches!(p, "je" | "j'" | "tu"));
    // Un groupe « je », un groupe « il » : jamais d'un nombre à l'autre (« il ont » : il a, ou ils ont ?).
    const PAIRES: &[(&str, &str)] = &[
        ("peux", "peut"), ("veux", "veut"), ("sais", "sait"), ("fais", "fait"), ("dois", "doit"), ("viens", "vient"), ("dis", "dit"), ("mets", "met"), ("prends", "prend"), ("vois", "voit"), ("crois", "croit"),
        ("pars", "part"), ("écris", "écrit"), ("reçois", "reçoit"), ("tiens", "tient"), ("sors", "sort"), ("connais", "connaît"), ("attends", "attend"), ("entends", "entend"), ("comprends", "comprend"),
        ("rends", "rend"), ("perds", "perd"), ("réponds", "répond"), ("deviens", "devient"), ("reviens", "revient"), ("souhaiterais", "souhaiterait"), ("voudrais", "voudrait"), ("pourrais", "pourrait"), ("devrais", "devrait"), ("aimerais", "aimerait"),
    ];
    if je && let Some((c, _)) = PAIRES.iter().find(|x| x.1 == m) {
        return Some(c.to_string());
    }
    if il && let Some((_, c)) = PAIRES.iter().find(|x| x.0 == m) {
        return Some(c.to_string());
    }
    let directe = s + 1 == i;
    match (p, m) {
        ("tu", "a") => return Some("as".into()),
        ("tu", "est") => return Some("es".into()),
        ("nous", "somme") if directe => return Some("sommes".into()),
        // « Je voudrai un devis » : une demande polie est au conditionnel.
        ("je" | "j'", "voudrai" | "souhaiterai" | "aimerai") if directe && f.get(i + 1).is_some_and(|x| matches!(x.as_str(), "un" | "une" | "des" | "avoir" | "savoir" | "vous" | "prendre" | "recevoir" | "obtenir" | "connaître")) => return Some(format!("{m}s")),
        ("on" | "il" | "elle", "c'") if directe && f.get(i + 1).is_some_and(|x| matches!(x.as_str(), "est" | "était")) => return Some("s'".into()),
        ("ils" | "elles", _) if directe && m.ends_with('e') && m.chars().count() >= 4 => {
            let c = format!("{m}nt");
            return (t.paire(p, &c) >= 10 && t.paire(p, &c) >= 20 * t.paire(p, m)).then_some(c);
        }
        _ => {}
    }
    if (il || p == "tu") && directe && matches!(m, "ma" | "ta") {
        // Devant un participe (« il ma dit »), jamais devant un nom (« il ma vue » reste).
        let suite = f.get(i + 1)?;
        if suite.ends_with(['é', 'i', 't', 'u', 's']) && t.paire("a", suite) >= 100 && t.paire(m, suite) * 20 <= t.paire("a", suite) {
            return Some(format!("{}'a{}", &m[..1], if p == "tu" { "s" } else { "" }));
        }
    }
    None
}

/// Le participe d'un temps composé : après « avoir » et un adverbe (« vous avez bien travailler »), après
/// « avoir » sans complément devant (« nous avons reçus votre lettre »), après « être » avec un sujet « elle »,
/// « ils », « elles » (« elle est parti »).
fn temps_compose(f: &[String], i: usize, t: &Table) -> Option<String> {
    if i < 2 {
        return None;
    }
    let m = f[i].as_str();
    let aux = |x: &str| AUX_AVOIR.contains(&x);
    if let Some(b) = m.strip_suffix("er") {
        let c = format!("{b}é");
        if matches!(f[i - 1].as_str(), "bien" | "déjà" | "toujours" | "jamais" | "beaucoup" | "souvent" | "encore") && aux(&f[i - 2]) && t.compte(&c) >= 100 {
            return Some(c);
        }
    }
    let sujet = f[i - 2].as_str();
    let tete = i == 2 || f[i - 3] == FIN;
    if tete && aux(&f[i - 1]) && matches!(sujet, "je" | "j'" | "tu" | "il" | "elle" | "on" | "nous" | "vous" | "ils" | "elles") && f.get(i + 1).is_some_and(|x| DET_PLURIEL.contains(&x.as_str()) || DET_MASCULIN.contains(&x.as_str()) || DET_FEMININ.contains(&x.as_str()) || DET_SINGULIER.contains(&x.as_str())) {
        let b = m.strip_suffix("es").or_else(|| m.strip_suffix('s')).or_else(|| m.strip_suffix('e')).unwrap_or(m);
        if b != m && b.ends_with(['é', 'u']) && t.paire(&f[i - 1], b) >= 20 {
            return Some(b.to_string());
        }
    }
    const DE_MOUVEMENT: &[&str] = &["parti", "allé", "venu", "arrivé", "resté", "tombé", "devenu", "revenu", "entré", "rentré", "retourné", "né"];
    if tete && matches!(f[i - 1].as_str(), "est" | "était" | "sera" | "sont" | "étaient" | "seront") {
        let b = DE_MOUVEMENT.iter().find(|b| m == **b || m == format!("{b}e") || m == format!("{b}s") || m == format!("{b}es"))?;
        let c = match (sujet, f[i - 1].starts_with('s') && f[i - 1] != "sera" || f[i - 1] == "étaient") {
            ("il", false) => b.to_string(),
            ("elle", false) => format!("{b}e"),
            ("ils", true) => format!("{b}s"),
            ("elles", true) => format!("{b}es"),
            _ => return None,
        };
        return (c != m).then_some(c);
    }
    // « Les filles sont parti » : le sujet est un nom avec son déterminant, en tête de phrase.
    let pluriel = matches!(f[i - 1].as_str(), "sont" | "étaient" | "seront");
    if i >= 3 && (i == 3 || f[i - 4] == FIN) && (pluriel || matches!(f[i - 1].as_str(), "est" | "était" | "sera")) && let Some(b) = DE_MOUVEMENT.iter().find(|b| m == **b || m == format!("{b}e") || m == format!("{b}s") || m == format!("{b}es")) && let Some((fem, pl)) = nom_accorde(f, i - 2, t) && pl == pluriel {
        let c = format!("{b}{}{}", if fem { "e" } else { "" }, if pl { "s" } else { "" });
        return (c != m).then_some(c);
    }
    None
}

/// L'accord du verbe anglais en tête de phrase : « He dont » → « doesn't », « She have » → « has »,
/// « We was » → « were » ; « Its a » → « it's a ».
fn verbe_anglais(f: &[String], i: usize) -> Option<String> {
    let tete = |k: usize| k == 0 || f[k - 1] == FIN;
    // Les contractions sans apostrophe ne sont pas des mots anglais ; « alot » non plus.
    if !(i > 0 && tete(i - 1) && matches!(f[i - 1].as_str(), "he" | "she" | "it") && f[i] == "dont") {
        let c = match f[i].as_str() {
            "dont" => "don't",
            "doesnt" => "doesn't",
            "didnt" => "didn't",
            "isnt" => "isn't",
            "arent" => "aren't",
            "wasnt" => "wasn't",
            "werent" => "weren't",
            "couldnt" => "couldn't",
            "wouldnt" => "wouldn't",
            "shouldnt" => "shouldn't",
            "havent" => "haven't",
            "hasnt" => "hasn't",
            "alot" => "a lot",
            _ => "",
        };
        if !c.is_empty() {
            return Some(c.into());
        }
    }
    if f[i] == "its" && f.get(i + 1).is_some_and(|x| matches!(x.as_str(), "a" | "an" | "the" | "not" | "been")) && tete(i) {
        return Some("it's".into());
    }
    if f[i] == "too" && f.get(i + 1).is_some_and(|x| matches!(x.as_str(), "the" | "my" | "your" | "his" | "our" | "their")) {
        return Some("to".into());
    }
    if f[i] == "their" && tete(i) && f.get(i + 1).is_some_and(|x| matches!(x.as_str(), "going" | "coming" | "not" | "here")) {
        return Some("they're".into());
    }
    if i == 0 || !tete(i - 1) {
        return None;
    }
    let c = match (f[i - 1].as_str(), f[i].as_str()) {
        ("he" | "she" | "it", "dont" | "don't") => "doesn't",
        ("he" | "she" | "it", "have") => "has",
        ("we" | "you" | "they", "was") => "were",
        ("we" | "you" | "they", "has") => "have",
        ("i" | "we" | "you" | "they", "doesn't" | "dont") => "don't",
        _ => return None,
    };
    Some(c.into())
}

/// Les mots devant « que » qui demandent le subjonctif : « il faut que », « pour que », « avant que »…
const AVANT_SUBJONCTIF: &[&str] = &["faut", "pour", "avant", "afin", "bien", "sans", "condition", "veux", "veut", "voulez", "voudrais", "voudrait", "souhaite", "souhaiterais", "aimerais", "préfère", "important", "nécessaire", "essentiel", "dommage", "attendant", "exige", "demande"];

/// La place `i` est-elle le verbe d'une proposition au subjonctif (« il faut que tu VIENNES ») ?
fn place_subjonctif(f: &[String], i: usize) -> Option<&str> {
    if i < 3 {
        return None;
    }
    // « que nous y retournions » : des pronoms compléments peuvent se glisser avant le verbe.
    let mut k = i - 1;
    while k > 2 && matches!(f[k].as_str(), "y" | "en" | "le" | "la" | "les" | "l'" | "lui" | "leur" | "me" | "m'" | "te" | "t'" | "se" | "s'" | "ne" | "n'") && i - k <= 2 {
        k -= 1;
    }
    if matches!(f[k].as_str(), "nous" | "vous") && k > 2 && PRONOMS_SUJETS.contains(&f[k - 1].as_str()) && i - k <= 2 {
        k -= 1;
    }
    let p = f[k].as_str();
    if !PRONOMS_SUJETS.contains(&p) || k < 2 || !matches!(f[k - 1].as_str(), "que" | "qu'") {
        return None;
    }
    AVANT_SUBJONCTIF.contains(&f[k - 2].as_str()).then_some(p)
}

/// Le subjonctif présent de quelques verbes courants : indicatif → (je/il, tu, ils, nous, vous).
const SUBJONCTIFS: &[(&[&str], [&str; 5])] = &[
    (&["suis", "es", "est", "sont", "sommes", "êtes"], ["soit", "sois", "soient", "soyons", "soyez"]),
    (&["ai", "as", "a", "ont", "avons", "avez"], ["ait", "aies", "aient", "ayons", "ayez"]),
    (&["vais", "vas", "va", "vont", "allons", "allez"], ["aille", "ailles", "aillent", "allions", "alliez"]),
    (&["fais", "fait", "font", "faisons", "faites"], ["fasse", "fasses", "fassent", "fassions", "fassiez"]),
    (&["peux", "peut", "peuvent", "pouvons", "pouvez"], ["puisse", "puisses", "puissent", "puissions", "puissiez"]),
    (&["sais", "sait", "savent", "savons", "savez"], ["sache", "saches", "sachent", "sachions", "sachiez"]),
    (&["veux", "veut", "veulent", "voulons", "voulez"], ["veuille", "veuilles", "veuillent", "voulions", "vouliez"]),
    (&["viens", "vient", "viennent", "venons", "venez"], ["vienne", "viennes", "viennent", "venions", "veniez"]),
    (&["prends", "prend", "prennent", "prenons", "prenez"], ["prenne", "prennes", "prennent", "prenions", "preniez"]),
    (&["dois", "doit", "doivent", "devons", "devez"], ["doive", "doives", "doivent", "devions", "deviez"]),
    (&["tiens", "tient", "tiennent", "tenons", "tenez"], ["tienne", "tiennes", "tiennent", "tenions", "teniez"]),
    (&["vois", "voit", "voient", "voyons", "voyez"], ["voie", "voies", "voient", "voyions", "voyiez"]),
    (&["reçois", "reçoit", "reçoivent", "recevons", "recevez"], ["reçoive", "reçoives", "reçoivent", "recevions", "receviez"]),
];

/// Le verbe mis au subjonctif, si la forme écrite est l'indicatif (« il faut que nous partons » →
/// « partions », « que tu viens » → « viennes »).
fn subjonctif(f: &[String], i: usize, t: &Table) -> Option<String> {
    let p = place_subjonctif(f, i)?;
    let v = f[i].as_str();
    let rang = match p {
        "je" | "j'" | "il" | "elle" | "on" => 0,
        "tu" => 1,
        "ils" | "elles" => 2,
        "nous" => 3,
        _ => 4,
    };
    if let Some((_, s)) = SUBJONCTIFS.iter().find(|(ind, _)| ind.contains(&v)) {
        return (s[rang] != v).then(|| s[rang].to_string());
    }
    let c = match rang {
        // « partons » → « partions », « étudions » → « étudiions » ; « partions » reste.
        3 => v.strip_suffix("ons").filter(|b| !(b.ends_with('i') && t.compte(&format!("{b}ions")) < 3)).map(|b| format!("{b}ions")),
        4 => v.strip_suffix("ez").filter(|b| !(b.ends_with('i') && t.compte(&format!("{b}iez")) < 3)).map(|b| format!("{b}iez")),
        _ => {
            // Verbes en -ir, -re : le radical du pluriel (« partent », « finissent », « attendent »).
            let b = v.strip_suffix(['s', 't', 'x']).unwrap_or(v);
            if v.ends_with('e') || v.ends_with("es") || v.ends_with("ent") {
                return None;
            }
            let fin = ["e", "es", "ent"][rang];
            [format!("{b}"), format!("{b}t"), format!("{b}ss"), format!("{b}n")]
                .into_iter()
                .find(|r| t.compte(&format!("{r}ent")) >= 20 && t.compte(&format!("{r}e")) >= 5)
                .map(|r| format!("{r}{fin}"))
        }
    }?;
    (c != v && t.compte(&c) >= 3).then_some(c)
}

/// Des fautes que la grammaire règle seule, quels que soient les voisins.
fn regle_fixe(f: &[String], i: usize, t: &Table) -> Option<String> {
    let m = f[i].as_str();
    let avant = if i == 0 { FIN } else { f[i - 1].as_str() };
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let debut = i == 0 || avant == FIN;
    let c = match m {
        // « quand à moi » → « quant à moi ».
        "quand" if matches!(apres, "à" | "aux" | "au") => "quant",
        // « tout les élèves » → « tous les élèves ».
        "tout" if matches!(apres, "les" | "ces" | "mes" | "tes" | "ses" | "nos" | "vos" | "leurs") => "tous",
        // « Se sont des amis » → « Ce sont ».
        "se" if debut && matches!(apres, "sont" | "est" | "serait" | "seront" | "sera" | "était" | "étaient") && f.get(i + 2).is_some_and(|x| DET_PLURIEL.contains(&x.as_str()) || DET_MASCULIN.contains(&x.as_str()) || DET_FEMININ.contains(&x.as_str())) => "ce",
        // « nous avons du partir » → « dû ».
        "du" if AUX_AVOIR.contains(&avant) && (apres.ends_with("er") || apres.ends_with("ir") || apres.ends_with("re")) && t.paire("de", apres) < t.paire("doit", apres) * 50 + 1000 => "dû",
        // « leurs ont paru » : devant un verbe, c'est le pronom « leur ».
        "leurs" if AUX_AVOIR.contains(&apres) || ETRE.contains(&apres) => "leur",
        // « sur leurs terrasse » : devant un nom au singulier, « leur ».
        "leurs" if !apres.ends_with(['s', 'x']) && apres.chars().count() >= 3 && t.compte(&format!("{apres}s")) >= 20 && t.paire("leur", apres) >= 10 * t.paire("leurs", apres).max(1) => "leur",
        // « pour se retrouvé » : après « se », sans « être », l'infinitif.
        _ if m.ends_with('é') && matches!(avant, "se" | "s'" | "me" | "m'" | "te" | "t'") && i >= 2 && matches!(f[i - 2].as_str(), "pour" | "de" | "d'" | "à" | "sans" | "peut" | "peuvent" | "veut" | "veulent" | "doit" | "doivent" | "va" | "vont" | "faut" | "aller" | "pouvoir" | "devoir") => {
            let c = format!("{}er", m.trim_end_matches('é'));
            return (t.compte(&c) >= 20).then_some(c);
        }
        // « chacune ont présenté » → « a ».
        "ont" if matches!(avant, "chacun" | "chacune") => "a",
        "sont" if matches!(avant, "chacun" | "chacune") => "est",
        // « je vous serais gré » → « saurais ».
        "serais" | "serait" | "serions" | "seriez" if apres == "gré" => return Some(format!("sau{}", &m[2..])),
        // « quatre vingt euros » → « vingts » ; « deux cent euros » → « cents ».
        "vingt" if avant == "quatre" && !matches!(apres, "un" | "deux" | "trois" | "quatre" | "cinq" | "six" | "sept" | "huit" | "neuf" | "dix" | "onze" | "douze" | "treize" | "quatorze" | "quinze" | "seize" | "et" | "0" | "mille" | FIN) && apres.chars().all(char::is_alphabetic) => "vingts",
        "cent" if matches!(avant, "deux" | "trois" | "quatre" | "cinq" | "six" | "sept" | "huit" | "neuf") && !matches!(apres, "un" | "deux" | "trois" | "quatre" | "cinq" | "six" | "sept" | "huit" | "neuf" | "dix" | "onze" | "douze" | "vingt" | "trente" | "quarante" | "cinquante" | "soixante" | "mille" | "0" | FIN) && apres.chars().all(char::is_alphabetic) => "cents",
        _ => return None,
    };
    Some(c.into())
}

/// Les participes irréguliers anglais, et les prétérits réguliers fautifs (« buyed »).
const IRREGULIERS_EN: &[(&str, &str, &str)] = &[
    ("buy", "bought", "bought"), ("spend", "spent", "spent"), ("teach", "taught", "taught"), ("think", "thought", "thought"), ("catch", "caught", "caught"), ("bring", "brought", "brought"),
    ("go", "went", "gone"), ("run", "ran", "run"), ("write", "wrote", "written"), ("eat", "ate", "eaten"), ("drink", "drank", "drunk"), ("know", "knew", "known"), ("grow", "grew", "grown"),
    ("throw", "threw", "thrown"), ("sleep", "slept", "slept"), ("keep", "kept", "kept"), ("leave", "left", "left"), ("feel", "felt", "felt"), ("meet", "met", "met"), ("send", "sent", "sent"),
    ("build", "built", "built"), ("lose", "lost", "lost"), ("pay", "paid", "paid"), ("say", "said", "said"), ("make", "made", "made"), ("take", "took", "taken"), ("give", "gave", "given"),
    ("come", "came", "come"), ("find", "found", "found"), ("hold", "held", "held"), ("stand", "stood", "stood"), ("understand", "understood", "understood"), ("tell", "told", "told"),
    ("sell", "sold", "sold"), ("swim", "swam", "swum"), ("begin", "began", "begun"), ("choose", "chose", "chosen"), ("fall", "fell", "fallen"), ("feed", "fed", "fed"), ("fight", "fought", "fought"),
    ("forget", "forgot", "forgotten"), ("speak", "spoke", "spoken"), ("steal", "stole", "stolen"), ("drive", "drove", "driven"), ("ride", "rode", "ridden"), ("break", "broke", "broken"),
    ("see", "saw", "seen"), ("do", "did", "done"), ("wear", "wore", "worn"), ("win", "won", "won"), ("shoot", "shot", "shot"), ("get", "got", "gotten"), ("sing", "sang", "sung"), ("fly", "flew", "flown"),
    ("hide", "hid", "hidden"), ("shake", "shook", "shaken"), ("wake", "woke", "woken"), ("freeze", "froze", "frozen"), ("tear", "tore", "torn"), ("rise", "rose", "risen"), ("bite", "bit", "bitten"),
];

/// Des fautes anglaises que la grammaire règle seule.
fn regle_fixe_anglais(f: &[String], i: usize) -> Option<String> {
    let m = f[i].as_str();
    let avant = if i == 0 { FIN } else { f[i - 1].as_str() };
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let have = matches!(avant, "have" | "has" | "had" | "having") || (i >= 2 && matches!(f[i - 2].as_str(), "have" | "has" | "had") && matches!(avant, "already" | "never" | "just" | "always" | "not" | "ever"));
    // « buyed », « spended » : la forme irrégulière.
    if m.ends_with("ed")
        && let Some((_, pret, part)) = IRREGULIERS_EN.iter().find(|x| m.strip_suffix("ed") == Some(x.0) || m.strip_suffix('d') == Some(x.0))
    {
        return Some(if have { part } else { pret }.to_string());
    }
    if have && let Some((_, pret, part)) = IRREGULIERS_EN.iter().find(|x| x.1 == m && x.1 != x.2) {
        let _ = pret;
        return Some(part.to_string());
    }
    // « couldn't found » : après un modal, la base du verbe.
    if matches!(avant, "couldn't" | "can't" | "could" | "can" | "would" | "should" | "will" | "won't" | "didn't" | "doesn't" | "don't" | "must" | "might" | "may" | "did" | "does")
        && let Some((base, _, _)) = IRREGULIERS_EN.iter().find(|x| x.1 == m && x.0 != x.1)
    {
        return Some(base.to_string());
    }
    // « was suppose to » → « supposed ».
    if matches!(m, "suppose" | "use") && apres == "to" && matches!(avant, "was" | "were" | "is" | "are" | "am" | "be" | "been" | "being" | "get" | "got") {
        return Some(format!("{m}d"));
    }
    // Mots collés.
    let colle = match m {
        "eachother" => "each other",
        "infront" => "in front",
        "aswell" => "as well",
        "incase" => "in case",
        "alright" => "",
        _ => "",
    };
    if !colle.is_empty() {
        return Some(colle.into());
    }
    // « this shoes » → « these shoes ».
    if matches!(m, "this" | "that") && apres.ends_with('s') && !apres.ends_with("ss") && !apres.ends_with("us") && !apres.ends_with("is") && apres.chars().count() >= 4 && matches!(f.get(i + 2).map(String::as_str), Some("are" | "were" | "have" | FIN | ",") | None) {
        return Some(if m == "this" { "these" } else { "those" }.into());
    }
    // « had being ignored » → « been ».
    if m == "being" && matches!(avant, "has" | "have" | "had") {
        return Some("been".into());
    }
    // « a earlier » → « an earlier ».
    if m == "a" && apres.starts_with(['a', 'e', 'i', 'o']) && apres.chars().all(char::is_alphabetic) && !apres.starts_with("one") && !apres.starts_with("eu") && apres.chars().count() >= 2 {
        return Some("an".into());
    }
    // « between you and I » → « me ».
    if m == "i" && avant == "and" && i >= 3 && matches!(f[i - 3].as_str(), "between" | "for" | "to" | "with" | "from" | "about" | "like" | "against") {
        return Some("me".into());
    }
    // « more experienced then his predecessor » → « than ».
    if m == "then" {
        let k0 = i.saturating_sub(4);
        if f[k0..i].iter().any(|x| matches!(x.as_str(), "more" | "less" | "rather" | "better" | "worse" | "fewer" | "other")) && !f[k0..i].iter().any(|x| x == FIN || x == ",") {
            return Some("than".into());
        }
    }
    None
}

/// « il a partit », « elles sont partit » : après un auxiliaire, le participe, pas le passé simple.
fn participe_en_it(f: &[String], i: usize, t: &Table) -> Option<String> {
    let m = f[i].as_str();
    if i == 0 || !(AUX_AVOIR.contains(&f[i - 1].as_str()) || ETRE.contains(&f[i - 1].as_str())) {
        return None;
    }
    let b = m.strip_suffix("it")?;
    let c = format!("{b}i");
    let aux = f[i - 1].as_str();
    // « nous sommes sortit » → « sortis » : après « être » au pluriel, le participe au pluriel.
    if matches!(aux, "sommes" | "êtes" | "sont" | "étions" | "étiez" | "étaient" | "serons" | "serez" | "seront") {
        let cs = format!("{c}s");
        return (b.chars().count() >= 3 && t.compte(&cs) >= 20 && t.paire("sont", &cs) >= 5 && t.paire("est", &c) >= 5 * t.paire("est", m).max(1)).then_some(cs);
    }
    (b.chars().count() >= 3 && t.compte(&c) >= 20 && t.paire(aux, &c) >= 5 * t.paire(aux, m).max(1)).then_some(c)
}

/// « Elles sont tous parties » → « toutes » : « tous » après le verbe d'un sujet féminin pluriel.
fn tous_toutes(f: &[String], i: usize, t: &Table) -> Option<String> {
    if f[i] != "tous" || i < 2 {
        return None;
    }
    let verbe = |x: &str| ETRE.contains(&x) || AUX_AVOIR.contains(&x);
    if !verbe(&f[i - 1]) {
        return None;
    }
    let mut k = i - 2;
    if matches!(f[k].as_str(), "se" | "s'" | "les" | "ne" | "n'") && k > 0 {
        k -= 1;
    }
    let feminin = f[k] == "elles" || ((k == 1 || (k >= 2 && f[k - 2] == FIN)) && nom_accorde(f, k, t) == Some((true, true)));
    feminin.then(|| "toutes".to_string())
}

/// « les documents demandé » → « demandés », « les pièces manquante » → « manquantes » : un participe
/// ou un adjectif juste après un nom au pluriel, avec son déterminant.
fn accord_apres_nom(f: &[String], i: usize, t: &Table) -> Option<String> {
    if i < 2 || !DET_PLURIEL.contains(&f[i - 2].as_str()) || f[i - 2] == "aux" {
        return None;
    }
    let (fem, pl) = nom_accorde(f, i - 1, t)?;
    if !pl {
        return None;
    }
    let m = f[i].as_str();
    if m.ends_with('s') || m.ends_with('x') {
        return None;
    }
    let c = if m.ends_with('é') || m.ends_with("ée") {
        let b = m.trim_end_matches('e');
        format!("{b}{}s", if fem { "e" } else { "" })
    } else if ["ante", "ente", "ive", "elle", "ique", "able", "ible", "aire", "euse"].iter().any(|x| m.ends_with(x)) {
        format!("{m}s")
    } else {
        return None;
    };
    (t.compte(&c) >= 3 && t.paire(&f[i - 1], &c) >= t.paire(&f[i - 1], m)).then_some(c)
}

/// « nous avions prévus » → « prévu » : après « avoir », sans complément placé avant, le participe ne
/// s'accorde pas.
fn participe_sans_complement(f: &[String], i: usize, t: &Table) -> Option<String> {
    if i < 2 {
        return None;
    }
    // 03/12 : un adverbe entre l'auxiliaire et le participe (« a finalement acceptée »), « n'y » entre
    // le sujet et l'auxiliaire (« je n'y avais jamais pensée »).
    let a = if (ADVERBES.contains(&f[i - 1].as_str()) || f[i - 1].ends_with("ment")) && i >= 3 { i - 2 } else { i - 1 };
    if !AUX_AVOIR.contains(&f[a].as_str()) || a == 0 {
        return None;
    }
    let mut s = a - 1;
    while s > 0 && matches!(f[s].as_str(), "n'" | "ne" | "y" | "en" | "n'y" | "n'en") {
        s -= 1;
    }
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let cod_apres = DET_MASCULIN.contains(&apres) || DET_FEMININ.contains(&apres) || matches!(apres, "les" | "des" | "ses" | "mes" | "tes" | "nos" | "vos" | "leurs");
    if !PRONOMS_SUJETS.contains(&f[s].as_str()) && !cod_apres {
        return None;
    }
    let m = f[i].as_str();
    let mut k0 = i.saturating_sub(7);
    // La proposition commence après une virgule suivie du sujet (« Après qu'il soit parti, nous avons… »).
    if s >= 1 && f[s - 1] == "," && PRONOMS_SUJETS.contains(&f[s].as_str()) {
        k0 = k0.max(s);
    }
    if let Some(p) = f[k0..s].iter().rposition(|x| x == FIN) {
        k0 += p + 1;
    }
    if f[k0..a].iter().any(|x| matches!(x.as_str(), "que" | "qu'" | "les" | "la" | "l'" | "me" | "m'" | "te" | "t'" | "combien" | "quel" | "quels" | "quelle" | "quelles")) || f[i - 2] == "nous" && i.checked_sub(3).and_then(|k| f.get(k)).is_some_and(|x| PRONOMS_SUJETS.contains(&x.as_str())) {
        return None;
    }
    let b = m.strip_suffix("ées").or_else(|| m.strip_suffix("és")).map(|b| format!("{b}é")).or_else(|| m.strip_suffix("ée").map(|b| format!("{b}é"))).or_else(|| m.strip_suffix("is").map(|b| format!("{b}i"))).or_else(|| m.strip_suffix("us").map(|b| format!("{b}u")))?;
    // Un complément juste après (« a acceptée le poste ») : le participe sans accord, s'il est bien connu.
    let connu = if cod_apres { t.compte(&b) >= 50 && t.paire("a", m) <= 5 } else { t.paire("a", &b) >= 50 && t.paire("a", &b) >= 20 * t.paire("a", m).max(1) };
    (b.chars().count() >= 4 && connu).then_some(b)
}

/// « Each of the students have » → « has » : le sujet « each », « everyone »… veut le singulier.
fn chacun_anglais(f: &[String], i: usize) -> Option<String> {
    let c = match f[i].as_str() {
        "have" => "has",
        "are" => "is",
        "were" => "was",
        "do" => "does",
        "don't" => "doesn't",
        _ => return None,
    };
    let mut k = i;
    for _ in 0..7 {
        if k == 0 {
            return None;
        }
        k -= 1;
        let x = f[k].as_str();
        if x == FIN || x == "," || matches!(x, "and" | "who" | "that" | "which" | "they" | "we" | "you" | "i") {
            return None;
        }
        let tete = k == 0 || f[k - 1] == FIN || f[k - 1] == ",";
        if tete && (matches!(x, "everyone" | "everybody" | "nobody" | "somebody" | "someone" | "anyone" | "anybody") || (x == "each" && f.get(k + 1).is_some_and(|y| y == "of")) || (x == "every" && k + 2 == i)) {
            return Some(c.into());
        }
    }
    None
}

/// Le conditionnel après « si » (« si j'aurais su ») : l'imparfait. (radical du conditionnel, de l'imparfait)
const CONDITIONNEL_IMPARFAIT: &[(&str, &str)] = &[("aur", "av"), ("ser", "ét"), ("pourr", "pouv"), ("voudr", "voul"), ("devr", "dev"), ("saur", "sav"), ("fer", "fais"), ("ir", "all")];
const NOMBRES_FR: &[&str] = &["deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "quinze", "vingt", "trente", "quarante", "cinquante", "cent", "plusieurs"];
const NOMBRES_EN: &[&str] = &["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "twelve", "twenty", "several"];
/// Adjectifs placés avant le nom (« de bons gâteaux ») : singulier, pluriel.
const ADJ_AVANT: &[(&str, &str)] = &[
    ("bon", "bons"), ("bonne", "bonnes"), ("beau", "beaux"), ("belle", "belles"), ("nouveau", "nouveaux"), ("nouvelle", "nouvelles"), ("petit", "petits"), ("petite", "petites"),
    ("grand", "grands"), ("grande", "grandes"), ("joli", "jolis"), ("jolie", "jolies"), ("vieille", "vieilles"), ("jeune", "jeunes"), ("long", "longs"), ("longue", "longues"),
    ("vrai", "vrais"), ("vraie", "vraies"), ("premier", "premiers"), ("première", "premières"), ("dernier", "derniers"), ("dernière", "dernières"), ("meilleur", "meilleurs"), ("meilleure", "meilleures"),
];
const ADVERBES: &[&str] = &["bien", "déjà", "toujours", "jamais", "beaucoup", "souvent", "encore", "longtemps", "enfin", "vraiment", "finalement", "pas", "plus", "trop", "tout"];

/// Des fautes françaises que quelques mots autour suffisent à régler (03/12, « moins de silences »).
fn regle_fixe2(f: &[String], i: usize, t: &Table) -> Option<String> {
    let m = f[i].as_str();
    let avant = if i == 0 { FIN } else { f[i - 1].as_str() };
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let apres2 = f.get(i + 2).map_or(FIN, String::as_str);
    let debut = i == 0 || avant == FIN;
    let tete = |k: usize| k == 0 || matches!(f[k - 1].as_str(), FIN | "," | "même");
    let infinitif = |x: &str| (x.ends_with("er") || x.ends_with("ir") || x.ends_with("re")) && t.paire("pour", x) >= 20;
    // « Si j'aurais su » → « avais ».
    if i >= 2 && PRONOMS_SUJETS.contains(&avant) && matches!(f[i - 2].as_str(), "si" | "s'") && tete(i - 2) {
        for fin in ["aient", "ais", "ait", "ions", "iez"] {
            if let Some(b) = m.strip_suffix(fin)
                && let Some((_, imp)) = CONDITIONNEL_IMPARFAIT.iter().find(|x| x.0 == b)
            {
                let c = format!("{imp}{fin}");
                return (t.compte(&c) >= 20).then_some(c);
            }
        }
    }
    // « Après qu'il soit parti » : après « après que », l'indicatif.
    if i >= 3 && PRONOMS_SUJETS.contains(&avant) && matches!(f[i - 2].as_str(), "que" | "qu'") && f[i - 3] == "après" {
        let c = match m {
            "soit" => "est",
            "soient" => "sont",
            "sois" => "es",
            "ait" => "a",
            "aient" => "ont",
            "aies" => "as",
            _ => "",
        };
        if !c.is_empty() {
            return Some(c.into());
        }
    }
    let c = match m {
        // « S'est une bonne idée » → « C'est ».
        "s'" if debut && apres == "est" && (DET_MASCULIN.contains(&apres2) || DET_FEMININ.contains(&apres2) || matches!(apres2, "l'" | "vrai" | "dommage" | "normal" | "parfait" | "génial" | "super" | "juste" | "possible" | "impossible" | "toujours")) => "c'",
        // « Ou as-tu rangé » → « Où ».
        "ou" if debut && ((matches!(apres, "as" | "est" | "sont" | "vas" | "va" | "allez" | "vont" | "êtes" | "es" | "était" | "habites" | "habitez" | "habite" | "avez" | "ai") && matches!(apres2, "tu" | "il" | "elle" | "on" | "vous" | "ils" | "elles" | "je" | "ce")) || (apres == "est" && apres2 == "ce")) => "où",
        // « Malgré qu'il pleuve » → « Bien qu'il ».
        "malgré" if matches!(apres, "que" | "qu'") && PRONOMS_SUJETS.contains(&apres2) => "bien",
        // « Peut importe » → « Peu importe ».
        "peut" if apres == "importe" && (debut || avant == ",") => "peu",
        // « Je ni avais jamais pensé » → « n'y ».
        "ni" if PRONOMS_SUJETS.contains(&avant) && f[i + 1..f.len().min(i + 4)].iter().any(|x| matches!(x.as_str(), "jamais" | "pas" | "plus" | "rien" | "personne")) && (AUX_AVOIR.contains(&apres) || ETRE.contains(&apres) || t.paire("il", apres) >= 50) => "n'y",
        // « Il est sensé arriver » → « censé ».
        "sensé" | "sensée" | "sensés" | "sensées" if ETRE.contains(&avant) && (infinitif(apres) || apres.ends_with('é') || matches!(apres, "être" | "avoir" | "faire")) => return Some(format!("c{}", &m[1..])),
        // « Elle s'est faite couper » : « fait » devant un infinitif ne s'accorde pas.
        "faite" | "faites" | "faits" if (ETRE.contains(&avant) || AUX_AVOIR.contains(&avant)) && infinitif(apres) => "fait",
        // « Vous faisez » → « faites ».
        "faisez" if avant == "vous" => "faites",
        "disez" if avant == "vous" => "dites",
        // « Leur enfants » → « Leurs » : devant un nom au pluriel.
        "leur" if apres.ends_with(['s', 'x']) && t.compte(&apres[..apres.len() - 1]) >= 20 && t.paire("leurs", apres) >= 20 && t.paire("leurs", apres) >= 10 * t.paire("leur", apres).max(1) && !AUX_AVOIR.contains(&apres) => "leurs",
        // « leurs ressemblent » → « leur » : devant un verbe.
        "leurs" if apres.ends_with("ent") && t.paire("ils", apres) >= 20 && t.paire("leur", apres) >= 5 * t.paire("leurs", apres).max(1) => "leur",
        // « plus qu'a installer » → « qu'à ».
        "a" if avant == "qu'" && infinitif(apres) => "à",
        // « une demie-heure » → « demi- ».
        "demie" if matches!(apres, "heure" | "heures" | "journée" | "journées" | "douzaine" | "litre" | "tour" | "finale" | "mesure" | "pension" | "saison") && matches!(avant, "une" | "la" | "cette") => "demi",
        // « deux heures et demi » → « demie ».
        "demi" if avant == "et" && i >= 2 && matches!(f[i - 2].as_str(), "heure" | "heures") => "demie",
        _ => "",
    };
    if !c.is_empty() {
        return Some(c.into());
    }
    // « censé arrivé » → « arriver ».
    if m.ends_with('é') && matches!(avant, "censé" | "censée" | "censés" | "censées" | "sensé" | "sensée" | "sensés" | "sensées") {
        let c = format!("{}er", m.trim_end_matches('é'));
        return (t.compte(&c) >= 20).then_some(c);
    }
    // « vient d'arrivé » → « d'arriver ».
    if m.ends_with('é') && matches!(avant, "de" | "d'") && m.chars().count() >= 5 {
        let c = format!("{}er", m.trim_end_matches('é'));
        if t.compte(&c) >= 50 && t.paire(avant, &c) >= 30 * t.paire(avant, m).max(1) {
            return Some(c);
        }
    }
    // « après avoir longtemps hésiter » → « hésité ».
    if let Some(b) = m.strip_suffix("er")
        && (matches!(avant, "avoir" | "ayant") || (i >= 2 && matches!(f[i - 2].as_str(), "avoir" | "ayant") && (ADVERBES.contains(&avant) || avant.ends_with("ment"))))
    {
        let c = format!("{b}é");
        return (t.compte(&c) >= 50 && t.paire("avoir", &c) >= 5).then_some(c);
    }
    let nom_fr = |x: &str| !matches!(x, "de" | "du" | "des" | "le" | "la" | "les" | "et" | "ou" | "en" | "à" | "au" | "aux" | "sur" | "par" | "pour" | "dans" | "avec" | "fois" | "ans") && t.paire("le", x) + t.paire("la", x) + t.paire("un", x) + t.paire("une", x) >= 20;

    // « trois chat » → « chats ».
    if NOMBRES_FR.contains(&avant) && !NOMBRES_FR.contains(&m) && !m.ends_with(['s', 'x', 'z']) && m.chars().count() >= 3 {
        let c = if m.ends_with("eau") || m.ends_with("eu") { format!("{m}x") } else { format!("{m}s") };
        if t.compte(&c) >= 100 && nom_fr(m) && t.paire(avant, &c) >= 3 * t.paire(avant, m) {
            return Some(c);
        }
    }
    // « de bon gâteaux » → « bons » : l'adjectif avant un nom au pluriel.
    if (DET_PLURIEL.contains(&avant) || avant == "de") && let Some((_, pl)) = ADJ_AVANT.iter().find(|x| x.0 == m) && apres.ends_with(['s', 'x']) && t.compte(&apres[..apres.len() - 1]) >= 20 && t.compte(apres) >= 20 {
        return Some(pl.to_string());
    }    // « Le chat dors » → « dort », « notre équipe vous aideras » → « aidera » : le verbe d'un nom sujet au singulier.
    verbe_nom_sujet(f, i, t)
}

fn verbe_nom_sujet(f: &[String], i: usize, t: &Table) -> Option<String> {
    let m = f[i].as_str();
    if i < 2 || m.chars().count() < 3 {
        return None;
    }
    let mut k = i - 1;
    while k > 0 && matches!(f[k].as_str(), "vous" | "nous" | "le" | "la" | "les" | "lui" | "leur" | "me" | "te" | "y" | "en" | "ne" | "n'" | "m'" | "t'" | "l'") && i - k <= 2 {
        k -= 1;
    }
    // k : le nom ; k - 1 : son déterminant au singulier, en tête de proposition.
    if k == 0 {
        return None;
    }
    let det = f[k - 1].as_str();
    let det_sg = DET_MASCULIN.contains(&det) || DET_FEMININ.contains(&det) || matches!(det, "l'" | "notre" | "votre" | "chaque");
    if !det_sg || !(k == 1 || matches!(f[k - 2].as_str(), FIN | "," | "mais" | "car")) || t.paire(det, &f[k]) < 3 || f[k].ends_with(['s', 'x']) {
        return None;
    }
    // Ce n'est pas déjà une 3ᵉ personne du singulier, mais une autre personne d'un verbe.
    let il = |x: &str| t.paire("il", x) + t.paire("elle", x);
    if il(m) * 5 >= t.paire("je", m) + t.paire("tu", m) + t.paire("ils", m) + t.paire("nous", m) + 1 {
        return None;
    }
    let mut candidats: Vec<String> = Vec::new();
    if let Some(b) = m.strip_suffix("ront") {
        candidats.push(format!("{b}ra"));
    }
    if let Some(b) = m.strip_suffix("ras") {
        candidats.push(format!("{b}ra"));
    }
    if let Some(b) = m.strip_suffix('s').filter(|_| !m.ends_with("ss")) {
        candidats.push(b.to_string());
        candidats.push(format!("{b}t"));
    }
    if let Some(b) = m.strip_suffix('x') {
        candidats.push(format!("{b}t"));
    }
    if let Some(b) = m.strip_suffix("ent") {
        candidats.push(format!("{b}e"));
    }
    candidats.into_iter().filter(|c| il(c) >= 15).max_by_key(|c| il(c))
}

/// Des fautes anglaises que quelques mots autour suffisent à régler (03/12).
fn regle_fixe_anglais2(f: &[String], i: usize, t: &Table) -> Option<String> {
    let m = f[i].as_str();
    let avant = if i == 0 { FIN } else { f[i - 1].as_str() };
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let apres2 = f.get(i + 2).map_or(FIN, String::as_str);
    let avoir = |x: &str| matches!(x, "have" | "has" | "had" | "having");
    let pronom = |x: &str| matches!(x, "i" | "you" | "he" | "she" | "it" | "we" | "they");
    let c = match m {
        // « a umbrella », « a hour » → « an ».
        "a" if (apres.starts_with('u') && apres.chars().count() >= 3 && !["uni", "use", "usu", "uti", "ure", "uro", "ura", "uk", "ub", "uga", "ukr"].iter().any(|p| apres.starts_with(p)) && apres.chars().all(char::is_alphabetic)) || matches!(apres, "hour" | "hours" | "honest" | "honour" | "honor" | "heir" | "honorable" | "honourable") => "an",
        // « would of » → « would have ».
        "of" if matches!(avant, "would" | "could" | "should" | "must" | "might" | "may") => "have",
        // « If I would have known » → « If I had known ».
        "would" if pronom(avant) && i >= 2 && f[i - 2] == "if" && matches!(apres, "have" | "of") && apres2.ends_with(['d', 'n', 't']) => "had",
        "have" | "of" if avant == "had" && i >= 3 && pronom(&f[i - 2]) && f[i - 3] == "if" => "",
        // « The childrens » → « children ».
        "childrens" if apres != "'s" => "children",
        "womens" => "women",
        "feets" => "feet",
        "teeths" => "teeth",
        // « Your welcome to » → « You're welcome ».
        "your" if apres == "welcome" && matches!(apres2, "to" | FIN | "," | "back") => "you're",
        // « Its raining » → « It's ».
        "its" if apres.ends_with("ing") && apres.chars().count() >= 5 && t.paire("it's", apres) >= 5 && t.paire("it's", apres) >= 3 * t.paire("its", apres).max(1) => "it's",
        // « I think its Anna's » → « it's ».
        "its" if apres.ends_with("'s") && apres.len() > 3 => "it's",
        // « It's authors argue » → « Its ».
        "it's" if apres.ends_with('s') && !apres.ends_with("ss") && t.paire("its", apres) >= 10 && t.paire("its", apres) >= 10 * t.paire("it's", apres).max(1) => "its",
        // « Who's bag » → « Whose ».
        "who's" if (t.paire("the", apres) >= 20 && !apres.ends_with("ing") && matches!(apres2, "is" | "was" | "are" | "were" | "has" | "had" | "have")) || t.paire("whose", apres) >= 5 && t.paire("whose", apres) >= 5 * t.paire("who's", apres).max(1) && !apres.ends_with("ing") && !apres.ends_with("ed") => "whose",
        // « There parents » → « Their ».
        "there" if apres.ends_with('s') && t.paire("their", apres) >= 20 && t.paire("their", apres) >= 20 * t.paire("there", apres).max(1) && !matches!(apres, "is" | "was" | "has" | "seems" | "remains" | "exists" | "goes" | "comes" | "lies" | "stands") => "their",
        // « taller then his father » → « than ».
        "then" if i >= 2 && avant.ends_with("er") && matches!(f[i - 2].as_str(), "is" | "are" | "was" | "were" | "am" | "be" | "been" | "much" | "far" | "even" | "slightly" | "no" | "lot" | "bit" | "get" | "got" | "become" | "became" | "looks" | "look" | "seems" | "feel" | "feels") && t.paire(avant, "than") >= 20 => "than",
        _ => "*",
    };
    if c != "*" {
        return Some(c.into());
    }
    // « the parade begun » → « began » : un participe seul, sans « have ».
    if !avoir(avant) && !matches!(avant, "be" | "been" | "being" | "is" | "was" | "were" | "are" | "am" | "already" | "just" | "never" | "not" | "ever" | "'ve" | "get" | "got") && !(i >= 2 && avoir(&f[i - 2]))
        && let Some((_, pret, _)) = IRREGULIERS_EN.iter().find(|x| x.2 == m && matches!(m, "begun" | "swum" | "sung" | "rung" | "sunk" | "shrunk"))
    {
        return Some(pret.to_string());
    }
    // « had hardly fade » → « faded » : après « have », le participe.
    let aux_avant = avoir(avant) || (i >= 2 && avoir(&f[i - 2]) && (avant.ends_with("ly") || matches!(avant, "already" | "never" | "just" | "always" | "ever" | "not")));
    if aux_avant && !m.ends_with("ed") && m.chars().count() >= 3 && !IRREGULIERS_EN.iter().any(|x| x.0 == m || x.2 == m) {
        let c = if m.ends_with('e') { format!("{m}d") } else { format!("{m}ed") };
        if t.paire("had", &c) >= 10 && t.paire("had", &c) >= 10 * t.paire("had", m).max(1) && t.paire("to", m) >= 20 {
            return Some(c);
        }
    }
    // « and three egg. » → « eggs » : seulement en fin d'énumération (« two house cats », « grade six
    // teacher » sont justes).
    let fin_liste = matches!(apres, FIN | "," | "and" | "or") && i >= 2 && matches!(f[i - 2].as_str(), "and" | "," | "of" | "with" | "buy" | "bought" | "need" | "needs" | "add" | "has" | "have" | "had");
    if fin_liste && NOMBRES_EN.contains(&avant) && !NOMBRES_EN.contains(&m) && !m.ends_with('s') && m.chars().count() >= 3 {
        let c = format!("{m}s");
        if t.compte(&c) >= 100 && t.paire("the", m) >= 20 && t.paire(avant, &c) >= 3 * t.paire(avant, m) {
            return Some(c);
        }
    }
    None
}


// ——— 03/12 soir (« 97 points ») : accords à distance, homophones et mots mal formés. ———

/// Verbes dont le « se » est un complément indirect (« se sont téléphoné », « se sont demandé ») :
/// leur participe ne s'accorde pas avec le sujet.
const PRONOMINAUX_INDIRECTS: &[&str] = &[
    "demandé", "téléphoné", "succédé", "parlé", "souri", "plu", "déplu", "complu", "menti", "nui", "ressemblé", "suffi", "écrit", "dit", "promis",
    "permis", "répondu", "souhaité", "rendu", "ri", "survécu", "convenu", "donné", "envoyé", "accordé", "offert", "acheté", "imaginé",
];
/// Petits mots qui peuvent séparer l'auxiliaire du participe (« ne sont pas perdues », « se sont ensuite serré »).
const ENTRE_AUX: &[&str] = &["pas", "jamais", "plus", "ensuite", "bien", "déjà", "toujours", "finalement", "vraiment", "enfin", "tous", "toutes", "tout", "aussi", "souvent", "rien", "encore", "alors", "donc", "presque", "très", "trop", "peu", "beaucoup", "longtemps", "particulièrement"];
const FRONTIERES: &[&str] = &[FIN, ",", ";", ":"];

fn adverbe_fr(x: &str) -> bool {
    ENTRE_AUX.contains(&x) || (x.ends_with("ment") && x.chars().count() >= 6)
}

/// Le groupe nominal qui finit en `n` (le nom) : genre et nombre, avec un adjectif ou un nombre
/// possible entre le déterminant et le nom (« les longues balades », « les deux sœurs »).
fn nom_gn(f: &[String], n: usize, t: &Table) -> Option<(bool, bool)> {
    if let Some(x) = f.get(n)
        && let Some(b) = x.strip_suffix("-là").or_else(|| x.strip_suffix("-ci"))
    {
        let mut v = f[..n].to_vec();
        v.push(b.to_string());
        return nom_gn(&v, n, t);
    }
    match f.get(n).map(String::as_str) {
        Some("ceux") => return Some((false, true)),
        Some("celles") => return Some((true, true)),
        _ => {}
    }
    // « frais », « temps », « prix » : le même au singulier ; « frai » n'est pas son singulier.
    if !(n >= 1 && (DET_MASCULIN.contains(&f[n - 1].as_str()) || DET_FEMININ.contains(&f[n - 1].as_str())))
        && let Some(s) = f.get(n).and_then(|x| x.strip_suffix(['s', 'x']))
        && t.compte(s) * 10 < t.compte(&f[n]) {
        return None;
    }
    if let Some(r) = nom_accorde(f, n, t) {
        return Some(r);
    }
    if n >= 2 && (ADJ_AVANT.iter().any(|x| x.0 == f[n - 1] || x.1 == f[n - 1]) || NOMBRES_FR.contains(&f[n - 1].as_str()) || matches!(f[n - 1].as_str(), "longues" | "longue" | "vieux" | "quelques")) {
        let v = vec![f[n - 2].clone(), f[n].clone()];
        return nom_accorde(&v, 1, t);
    }
    None
}

/// Le sujet nominal de la proposition qui contient `i` : le premier groupe nominal après le début de
/// la proposition (« Les lettres que j'ai écrites hier sont… »). Rend (féminin, pluriel, relative ?).
fn sujet_nominal(f: &[String], i: usize, t: &Table) -> Option<(bool, bool, bool)> {
    sujet_nominal_large(f, i, t, false)
}

/// Comme `sujet_nominal` ; avec `nombre_seul`, un nom dont le genre est incertain compte quand même
/// (pour accorder un verbe, seul le nombre sert).
fn sujet_nominal_large(f: &[String], i: usize, t: &Table, nombre_seul: bool) -> Option<(bool, bool, bool)> {
    let est_det = |x: &str| DET_PLURIEL.contains(&x) || DET_MASCULIN.contains(&x) || DET_FEMININ.contains(&x);
    // Le début de la proposition : ponctuation, « , et », ou une conjonction suivie d'un déterminant
    // (« si le montant… », « selon que le salarié… », « où le décès… »). Un « que » après un nom
    // ouvre une relative : la proposition continue.
    let mut s = i;
    while s > 0 {
        let x = f[s - 1].as_str();
        let suivi_det = f.get(s).is_some_and(|y| est_det(y) || DET_SINGULIER.contains(&y.as_str()));
        if FRONTIERES.contains(&x)
            || (matches!(x, "et" | "mais" | "puis" | "ou") && suivi_det && s >= 2 && f[s - 2] == ",")
            || matches!(x, "car" | "si" | "s'" | "quand" | "lorsque" | "lorsqu'" | "puisque" | "puisqu'" | "où" | "comme" | "parce" | "dès" | "tandis")
            || (matches!(x, "que" | "qu'") && suivi_det && (s < 2 || nom_gn(f, s - 2, t).is_none()))
        {
            break;
        }
        s -= 1;
    }
    let d = f.get(s)?.as_str();
    if !(est_det(d) || DET_SINGULIER.contains(&d)) || matches!(d, "aux" | "au" | "du") {
        return None;
    }
    let mut n = s + 1;
    if n < i && (NOMBRES_FR.contains(&f[n].as_str()) || ADJ_AVANT.iter().any(|x| x.0 == f[n] || x.1 == f[n])) {
        n += 1;
    }
    if n >= i {
        return None;
    }
    let (fem, pl) = nom_gn(f, n, t).or_else(|| (nombre_seul && DET_PLURIEL.contains(&d)).then_some((false, true)))?;
    let entre = &f[n + 1..i];
    // Une relative juste après le nom (« Les lettres que j'ai écrites… ») ; un « que » plus loin
    // appartient à une autre proposition.
    let relative = entre.first().is_some_and(|x| matches!(x.as_str(), "que" | "qu'" | "dont" | "qui"));
    if !relative && entre.iter().any(|x| matches!(x.as_str(), "que" | "qu'" | "dont" | "qui")) {
        return None;
    }
    // Hors relative : ni autre sujet, ni sujets coordonnés (« les bottes et les coupe-vents »), et un
    // complément du nom seulement juste après lui (« Les résultats du concours »).
    if !relative {
        if entre.iter().any(|x| (PRONOMS_SUJETS.contains(&x.as_str()) && !matches!(x.as_str(), "nous" | "vous")) || matches!(x.as_str(), "et" | "ou")) {
            return None;
        }
        if entre.len() > 4 || entre[..entre.len().saturating_sub(1)].iter().enumerate().any(|(p, x)| (est_det(x) || DET_SINGULIER.contains(&x.as_str()) || matches!(x.as_str(), "de" | "d'")) && !(p == 0 && matches!(x.as_str(), "du" | "des" | "de" | "d'"))) {
            return None;
        }
    }
    Some((fem, pl, relative))
}

/// Le masculin singulier d'un participe ou d'un adjectif, s'il est connu.
fn masculin_singulier(w: &str, t: &Table) -> Option<String> {
    let mut cands: Vec<String> = Vec::new();
    for (fin, rem) in [("aux", "al"), ("ales", "al"), ("ale", "al"), ("eaux", "eau"), ("ées", "é"), ("és", "é"), ("ée", "é"), ("ies", "i"), ("ie", "i"), ("is", "i"), ("ues", "u"), ("ue", "u"), ("us", "u"), ("ises", "is"), ("ise", "is"), ("ites", "it"), ("ite", "it"), ("ts", "t"), ("tes", "t"), ("te", "t"), ("res", "r"), ("re", "r"), ("rs", "r"), ("es", ""), ("s", ""), ("x", "")] {
        if let Some(b) = w.strip_suffix(fin) {
            cands.push(format!("{b}{rem}"));
        }
    }
    cands.push(w.to_string());
    // « pris » n'est pas « pri » + s : la forme raccourcie doit être assez courante.
    let n = t.compte(w);
    cands.into_iter().find(|c| c.chars().count() >= 2 && t.compte(c) >= 10 && (c == w || (t.compte(c) * 5 >= n && (c.ends_with('é') || t.paire("a", c) * 2 >= t.paire("a", w)))))
}

/// Un participe ou un adjectif mis au genre et au nombre voulus (« mûrs » → « mûres », « beaux » →
/// « beau », « médicale » → « médical »).
fn accorde_mot(w: &str, fem: bool, pl: bool, t: &Table) -> Option<String> {
    if w.chars().count() < 2 || !w.chars().all(char::is_alphabetic) || DET_PLURIEL.contains(&w) || DET_MASCULIN.contains(&w) || DET_FEMININ.contains(&w) || adverbe_fr(w) {
        return None;
    }
    let ms = masculin_singulier(w, t)?;
    let f_sg = if ms.ends_with('e') && !ms.ends_with("ée") {
        ms.clone()
    } else if ms == "beau" {
        "belle".into()
    } else if ms == "nouveau" {
        "nouvelle".into()
    } else if let Some(b) = ms.strip_suffix("eux") {
        format!("{b}euse")
    } else if let Some(b) = ms.strip_suffix("if") {
        format!("{b}ive")
    } else {
        format!("{ms}e")
    };
    let r = match (fem, pl) {
        (false, false) => ms.clone(),
        (true, false) => f_sg,
        (true, true) => format!("{f_sg}s"),
        (false, true) => {
            if let Some(b) = ms.strip_suffix("al") {
                format!("{b}aux")
            } else if ms.ends_with("eau") {
                format!("{ms}x")
            } else if ms.ends_with(['s', 'x']) {
                ms.clone()
            } else {
                format!("{ms}s")
            }
        }
    };
    // Les autres formes doivent exister : c'est bien un mot qui s'accorde.
    // Un participe en -é, -i, -u s'accorde toujours ; un adjectif en -e ne prend que le pluriel.
    let verbe = ["a", "est", "été", "sont", "ont", "avait", "était"].iter().map(|x| t.paire(x, &ms)).sum::<u32>();
    let nom = ["le", "la", "un", "une", "du", "l'"].iter().map(|x| t.paire(x, &ms)).sum::<u32>();
    if ms.ends_with(['é', 'i', 'u']) && ms.chars().count() >= 3 && verbe >= 10 && verbe >= 2 * nom {
        return (r != w).then_some(r);
    }
    let vues = if ms.ends_with("eau") { 2 * usize::from(t.compte(&format!("{ms}x")) >= 3) } else if ms.ends_with('e') { 2 * usize::from(t.compte(&format!("{ms}s")) >= 3) } else { [format!("{ms}s"), format!("{ms}e"), format!("{ms}es")].iter().filter(|x| t.compte(x) >= 3).count() + usize::from(ms.ends_with("al") || ms.ends_with("eau")) };
    (r != w && t.compte(&r) >= 3 && vues >= 2).then_some(r)
}

/// Une forme qui ressemble à un participe passé ou à un adjectif (pas à un verbe conjugué).
fn allure_participe(w: &str) -> bool {
    ["é", "ée", "és", "ées", "is", "ise", "ises", "it", "ite", "its", "ites", "u", "ue", "us", "ues", "i", "ie", "ies", "al", "ale", "ales", "aux", "eau", "eaux", "if", "ive", "ifs", "ives", "eux", "euse", "euses", "ert", "erte", "erts", "ertes", "int", "inte", "ints", "intes", "ique", "iques", "able", "ables", "ible", "ibles", "ûr", "ûre", "ûrs", "ûres"].iter().any(|x| w.ends_with(x))
}

/// L'antécédent du pronom « les » (ou « l' ») : le plus proche « ils », « elles », « ceux »… dans la
/// phrase ou la précédente, sinon le premier groupe nominal de la phrase ou de la précédente.
fn antecedent(f: &[String], i: usize, pluriel: bool, t: &Table) -> Option<bool> {
    let debut = |k: usize| f[..k].iter().rposition(|x| x == FIN).map_or(0, |p| p + 1);
    let d1 = debut(i);
    let d0 = if d1 >= 1 { debut(d1 - 1) } else { d1 };
    let pron: &[(&str, bool)] = if pluriel { &[("ils", false), ("elles", true), ("ceux-ci", false), ("celles-ci", true), ("ceux", false), ("celles", true)] } else { &[("il", false), ("elle", true)] };
    for k in (d0..i).rev() {
        if let Some((_, fem)) = pron.iter().find(|p| p.0 == f[k]) {
            return Some(*fem);
        }
    }
    if !pluriel {
        // « Ses collègues l'ont accueillie chaleureusement, et elle ne regrette pas » : plus loin
        // dans la phrase ; seulement vers le féminin (« l'a lavée » ne se défait jamais).
        let fin = f[i..].iter().position(|x| x == FIN).map_or(f.len(), |p| i + p);
        return f[i..fin].iter().find_map(|x| pron.iter().find(|p| p.0 == x).map(|p| p.1)).filter(|fem| *fem);
    }
    for d in [d1, d0] {
        if d + 1 < f.len() && DET_PLURIEL.contains(&f[d].as_str()) && let Some((fem, true)) = nom_gn(f, d + 1, t) {
            return Some(fem);
        }
    }
    None
}

/// Le participe passé après « avoir », accordé avec un complément placé avant.
fn accord_avoir(f: &[String], i: usize, t: &Table) -> Option<String> {
    let w = f[i].as_str();
    if w == "été" || !allure_participe(w) || i < 2 {
        return None;
    }
    // L'auxiliaire, avec au plus deux petits mots entre (« les ai tous lus », « a finalement accepté »),
    // ou le sujet inversé (« les ont-ils laissées »).
    let mut a = i - 1;
    if i >= 3 && matches!(f[i - 1].as_str(), "ils" | "elles" | "il" | "elle" | "on" | "-ils" | "-elles" | "-il" | "-elle" | "-on" | "t-il" | "t-elle" | "-t-il" | "-t-elle") && AUX_AVOIR.contains(&f[i - 2].as_str()) {
        a = i - 2;
    }
    while a > 0 && i - a <= 2 && adverbe_fr(&f[a]) {
        a -= 1;
    }
    let apres_det = |x: &str| DET_MASCULIN.contains(&x) || DET_FEMININ.contains(&x) || matches!(x, "les" | "des" | "ses" | "mes" | "tes" | "nos" | "vos" | "leurs" | "l'" | "notre" | "votre");
    // « nous avons rangé la salle et éteint les lumières » : un second participe, complément après.
    if f[i - 1] == "et" && !w.ends_with(['é', 'i', 'u', 't']) && apres_det(f.get(i + 1).map_or(FIN, String::as_str)) && f[i.saturating_sub(8)..i - 1].iter().any(|x| AUX_AVOIR.contains(&x.as_str())) {
        return masculin_singulier(w, t).filter(|ms| ms != w && t.compte(ms) >= 50);
    }
    if !AUX_AVOIR.contains(&f[a].as_str()) {
        return None;
    }
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    // Avant l'auxiliaire : les pronoms compléments, « ne ».
    let mut k = a;
    let mut cod: Option<&str> = None;
    while k > 0 && a - k < 4 {
        k -= 1;
        let x = f[k].as_str();
        if matches!(x, "les" | "l'" | "la" | "le" | "m'" | "t'" | "me" | "te" | "nous" | "vous") && cod.is_none() {
            cod = Some(x);
        } else if !matches!(x, "ne" | "n'" | "y" | "en" | "lui" | "leur") {
            break;
        }
    }
    // Relative : « N que … avoir PARTICIPE », « … dont … ».
    let mut q = None;
    let mut j = a;
    while j > 0 && a - j <= 6 {
        j -= 1;
        if FRONTIERES.contains(&f[j].as_str()) {
            break;
        }
        if AUX_AVOIR.contains(&f[j].as_str()) || ETRE.contains(&f[j].as_str()) {
            break;
        }
        if matches!(f[j].as_str(), "que" | "qu'" | "dont") {
            q = Some(j);
            break;
        }
    }
    // Un complément juste après (« elle avait oublié ses clés », « nous a offert un morceau ») : pas
    // d'accord, sauf avec un pronom « les », « l' » placé avant ; « l'an dernier » n'est pas un complément.
    let temps = matches!(f.get(i + 2).map_or(FIN, String::as_str), "an" | "année" | "semaine" | "mois" | "jour" | "matin" | "soir" | "été" | "hiver" | "automne" | "printemps" | "veille" | "lendemain" | "dernier" | "dernière" | "prochain" | "prochaine" | "autre");
    if apres_det(apres) && !temps && !matches!(cod, Some("les" | "l'" | "la" | "le")) && !w.ends_with(['é', 'i', 'u', 't']) {
        return masculin_singulier(w, t).filter(|ms| ms != w && t.compte(ms) >= 50);
    }
    if let Some(q) = q
        && matches!(masculin_singulier(w, t).as_deref(), Some("coûté" | "valu" | "pesé" | "mesuré" | "duré" | "vécu" | "dormi" | "couru" | "régné" | "marché"))
    {
        return None;
    }
    if let Some(q) = q {
        let entre = &f[q + 1..a];
        if entre.iter().any(|x| AUX_AVOIR.contains(&x.as_str()) || ETRE.contains(&x.as_str()) || (allure_participe(x) && x.chars().count() > 3 && !PRONOMS_SUJETS.contains(&x.as_str()) && !COMPLEMENTS.contains(&x.as_str()))) || entre.len() > 4 || (f[q] != "dont" && apres_det(apres)) {
            return None;
        }
    }
    let cible = if let Some(q) = q {
        if f[q] == "dont" {
            Some((false, false))
        } else if q >= 1 && !matches!(f[q - 1].as_str(), "fois" | "façon" | "manière" | "sorte" | "condition" | "ce" | "pendant" | "après" | "avant" | "dès" | "alors" | "bien" | "tandis" | "sans" | "pour" | "afin" | "parce" | "lorsque" | "depuis" | "plus" | "moins" | "aussi" | "autant" | "si" | "tant" | "même" | "puisque" | "temps" | "jour" | "moment") {
            // L'antécédent : juste avant, ou avant une virgule ou un adjectif (« un repas délicieux, que »).
            let mut n = q - 1;
            if f[n] == "," && n >= 1 {
                n -= 1;
            }
            nom_gn(f, n, t).or_else(|| (n >= 1).then(|| nom_gn(f, n - 1, t)).flatten())
        } else {
            None
        }
    } else {
        match cod {
            Some("les") => antecedent(f, k, true, t).map(|fem| (fem, true)),
            Some("l'") => antecedent(f, k, false, t).map(|fem| (fem, false)),
            Some("m'" | "t'" | "me" | "te") if w.ends_with('s') && !w.ends_with("es") => {
                // Une seule personne : pas de pluriel (« ne m'ont pas ruiné »).
                return masculin_singulier(w, t).filter(|ms| t.compte(ms) >= 50 && ms != w);
            }
            None if !w.ends_with(['é', 'i', 'u', 't']) && (DET_MASCULIN.contains(&apres) || DET_FEMININ.contains(&apres) || matches!(apres, "les" | "des" | "ses" | "mes" | "tes" | "nos" | "vos" | "leurs" | "l'" | "notre" | "votre")) => {
                // « nous a envoyé une carte » : le complément vient après, pas d'accord.
                Some((false, false))
            }
            _ => None,
        }
    };
    let (fem, pl) = cible?;
    let r = accorde_mot(w, fem, pl, t)?;
    Some(r)
}

/// L'attribut ou le participe après « être » (ou « avoir été »), accordé avec le sujet, même loin.
fn accord_etre(f: &[String], i: usize, t: &Table) -> Option<String> {
    let w = f[i].as_str();
    if i < 2 || w.chars().count() < 3 || !allure_participe(w) || !w.chars().all(char::is_alphabetic) || w == "été" {
        return None;
    }
    let mut a = i - 1;
    while a > 0 && i - a <= 2 && adverbe_fr(&f[a]) {
        a -= 1;
    }
    let (pl_aux, mut k) = if ETRE_PLURIEL.contains(&f[a].as_str()) {
        (true, a)
    } else if ETRE_SINGULIER.contains(&f[a].as_str()) {
        (false, a)
    } else if f[a] == "été" && a >= 1 && AUX_AVOIR.contains(&f[a - 1].as_str()) {
        (f[a - 1].ends_with("ont") || f[a - 1].ends_with("aient") || matches!(f[a - 1].as_str(), "avons" | "avez"), a - 1)
    } else {
        return None;
    };
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let mut pronominal = false;
    while k > 0 {
        let x = f[k - 1].as_str();
        if matches!(x, "se" | "s'") {
            pronominal = true;
        } else if !matches!(x, "ne" | "n'" | "y" | "en" | "nous" | "vous" | "lui" | "leur" | "me" | "m'" | "te" | "t'") {
            break;
        }
        k -= 1;
    }
    // Les verbes pronominaux : pas d'accord si « se » est indirect ou si un complément suit.
    if pronominal {
        let ms = masculin_singulier(w, t)?;
        let cod_apres = DET_MASCULIN.contains(&apres) || DET_FEMININ.contains(&apres) || matches!(apres, "les" | "des" | "l'" | "compte");
        if matches!(ms.as_str(), "fait" | "laissé") && (apres.ends_with("er") || apres.ends_with("ir") || apres.ends_with("re")) {
            return (ms != w).then_some(ms);
        }
        if PRONOMINAUX_INDIRECTS.contains(&ms.as_str()) || cod_apres {
            return (ms != w && allure_participe(w)).then_some(ms);
        }
    }
    if k == 0 {
        return None;
    }
    let s = k - 1;
    let pronom = |x: &str| match x {
        "il" => Some((false, false)),
        "elle" => Some((true, false)),
        "ils" => Some((false, true)),
        "elles" => Some((true, true)),
        _ => None,
    };
    let sujet = match f[s].as_str() {
        "il" | "elle" | "ils" | "elles" => pronom(&f[s]),
        "qui" if s >= 2 => {
            if f[s - 1] == "," { nom_gn(f, s - 2, t) } else { nom_gn(f, s - 1, t) }
        }
        // « et se sont souvenues » : le sujet d'avant, dans la phrase.
        "et" if pronominal => {
            let d = f[..s].iter().rposition(|x| x == FIN).map_or(0, |p| p + 1);
            f[d..s].iter().rev().find_map(|x| pronom(x))
        }
        _ => {
            let tete = s < 2 || matches!(f[s - 2].as_str(), FIN | "," | ";" | ":" | "que" | "qu'" | "qui" | "dont" | "et" | "mais" | "car" | "si" | "quand" | "lorsque" | "où" | "puisque" | "comme");
            let det_avant = tete && s >= 1 && !matches!(f[s - 1].as_str(), "son" | "mon" | "ton") && (DET_PLURIEL.contains(&f[s - 1].as_str()) || DET_MASCULIN.contains(&f[s - 1].as_str()) || DET_FEMININ.contains(&f[s - 1].as_str()) || DET_SINGULIER.contains(&f[s - 1].as_str()));
            let complement = (s >= 1 && matches!(f[s - 1].as_str(), "du" | "des" | "au" | "aux" | "d'" | "de")) || (s >= 2 && matches!(f[s - 2].as_str(), "de" | "d'" | "à" | "en" | "par" | "pour" | "sur" | "dans" | "avec" | "sans" | "sous" | "vers" | "chez" | "entre" | "devant" | "derrière" | "près" | "auprès" | "contre" | "malgré" | "parmi" | "envers" | "durant" | "hors" | "selon" | "après" | "avant" | "depuis" | "pendant"));
            if complement {
                // « Les résultats du concours seront… » : le nom de tête, en début de proposition.
                sujet_nominal(f, s + 1, t).map(|(fe, p, _)| (fe, p))
            } else if det_avant {
                nom_gn(f, s, t)
            } else {
                sujet_nominal(f, s + 1, t).map(|(fe, p, _)| (fe, p))
            }
        }
    };
    let (fem, pl) = sujet?;
    if pl != pl_aux {
        return None;
    }
    accorde_mot(w, fem, pl, t)
}

/// Un participe ou un adjectif juste après un nom (« les fenêtres changées », « un certificat
/// médical », « un spectacle aussi beau »).
fn accord_epithete(f: &[String], i: usize, t: &Table) -> Option<String> {
    let w = f[i].as_str();
    if i < 2 || !allure_participe(w) || w.ends_with('i') || w.ends_with('u') || w.ends_with("it") {
        return None;
    }
    let n = if matches!(f[i - 1].as_str(), "aussi" | "très" | "si" | "trop" | "assez" | "bien") { i - 2 } else { i - 1 };
    if n < 1 || matches!(f[n].as_str(), "fois" | "cas" | "titre" | "sorte" | "façon" | "manière") {
        return None;
    }
    if n < 2 || matches!(f[n - 1].as_str(), "du" | "des" | "au" | "aux" | "son" | "mon" | "ton") || matches!(f[n - 2].as_str(), "par" | "à" | "de" | "d'" | "en" | "dans" | "sur" | "pour" | "avec" | "sans" | "sous" | "vers" | "chez" | "entre" | "selon" | "après" | "avant" | "depuis" | "pendant" | "et" | "ou" | "au" | "aux" | "du" | "des") || adverbe_fr(&f[n]) || matches!(f[n].as_str(), "moins" | "suite" | "fin" | "fois") || t.paire(&f[n - 1], &f[n]) < 3 || ["le", "la", "un", "une", "les"].iter().map(|x| t.paire(x, &f[n])).sum::<u32>() < 10 || ETRE.contains(&f[n].as_str()) || AUX_AVOIR.contains(&f[n].as_str()) || DET_PLURIEL.contains(&f[n].as_str()) || DET_MASCULIN.contains(&f[n].as_str()) || DET_FEMININ.contains(&f[n].as_str()) || DET_SINGULIER.contains(&f[n].as_str()) || f[n].chars().count() < 3 {
        return None;
    }
    let (fem, pl) = nom_gn(f, n, t)?;
    let r = accorde_mot(w, fem, pl, t)?;
    // Le nom et l'adjectif vont ensemble : vus côte à côte, ou un participe en « -é ».
    (masculin_singulier(w, t).is_some_and(|ms| ms.ends_with('é')) || t.paire(&f[n], &r) >= 1 || n + 2 == i).then_some(r)
}

/// Le verbe d'un sujet nominal au pluriel, séparé par une relative ou un adjectif (« Les feuilles que
/// le vent a arrachées jonchent », « les passants pressés les écrasent »).
fn verbe_sujet_pluriel(f: &[String], i: usize, t: &Table) -> Option<String> {
    let w = f[i].as_str();
    if i < 3 || !w.ends_with('e') || w.chars().count() < 4 {
        return None;
    }
    let c = format!("{w}nt");
    if t.compte(&c) < 10 || matches!(f[i - 2].as_str(), "sur" | "dans" | "pour" | "par" | "avec" | "de" | "à" | "en" | "sous" | "vers" | "chez" | "sans" | "entre" | "contre" | "dès" | "depuis") {
        return None;
    }
    let avant = f[i - 1].as_str();
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    if matches!(apres, "que" | "qu'") {
        return None;
    }
    // Un verbe, pas un nom (« prise en charge », « entre », « compte »).
    let v = ["il", "elle", "qui", "on"].iter().map(|x| t.paire(x, w)).sum::<u32>();
    let nm = ["le", "la", "un", "une", "en", "du", "de", "l'", "sur", "dans"].iter().map(|x| t.paire(x, w)).sum::<u32>();
    if v < nm || DET_MASCULIN.contains(&avant) && !matches!(avant, "le") {
        return None;
    }
    let (_, pl, relative) = sujet_nominal_large(f, i, t, true)?;
    if !pl {
        return None;
    }
    let ok = if relative {
        [ "é", "ée", "és", "ées", "is", "ise", "ises", "ite", "ites", "ts"].iter().any(|x| avant.ends_with(x))
    } else {
        matches!(avant, "les" | "la" | "le" | "l'" | "nous" | "vous" | "lui" | "leur" | "me" | "te" | "se" | "s'") && allure_participe(&f[i - 2])
    };
    ok.then_some(c)
}

/// Des homophones et des mots mal formés que le contexte proche règle (03/12 soir).
fn regle_fixe3(f: &[String], i: usize, t: &Table) -> Option<String> {
    let m = f[i].as_str();
    let avant = if i == 0 { FIN } else { f[i - 1].as_str() };
    let avant2 = if i < 2 { FIN } else { f[i - 2].as_str() };
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let apres2 = f.get(i + 2).map_or(FIN, String::as_str);
    let apres3 = f.get(i + 3).map_or(FIN, String::as_str);
    let det = |x: &str| DET_MASCULIN.contains(&x) || DET_FEMININ.contains(&x) || DET_PLURIEL.contains(&x) || DET_SINGULIER.contains(&x) || matches!(x, "son" | "ses" | "mon" | "ton");
    let infinitif = |x: &str| (x.ends_with("er") || x.ends_with("ir") || x.ends_with("re")) && t.paire("pour", x) >= 20;
    let fin = |x: &str| matches!(x, FIN | "," | ";" | ":");
    match m {
        // « partis a l'école », « tenu a conduire » → « à ».
        "a" if (det(apres) || infinitif(apres)) && ["é", "és", "ée", "ées", "i", "is", "ie", "ies", "u", "us", "ue", "ues"].iter().any(|x| avant.ends_with(x)) && (ETRE.contains(&avant2) || AUX_AVOIR.contains(&avant2)) && !PRONOMS_SUJETS.contains(&avant) && t.paire(avant, "à") >= 5 && t.paire(avant, "à") >= 5 * t.paire(avant, "a").max(1) => return Some("à".into()),
        // « Quelque soit ton choix » → « Quel que soit » ; « quelque soient les raisons » → « quelles que soient ».
        "quelque" | "quelques" if matches!(apres, "soit" | "soient") => {
            let (fem, pl) = nom_accorde(f, i + 3, t).or_else(|| det(apres2).then_some((false, DET_PLURIEL.contains(&apres2))))?;
            return Some(format!("quel{}{} que", if fem { "le" } else { "" }, if pl { "s" } else { "" }));
        }
        "soit" | "soient" if matches!(avant, "quelque" | "quelques") || avant.ends_with(" que") => {
            let (_, pl) = nom_accorde(f, i + 2, t).or_else(|| det(apres).then_some((false, DET_PLURIEL.contains(&apres))))?;
            return Some(if pl { "soient" } else { "soit" }.into());
        }
        // « mais ton manteau. » → « mets ».
        "mais" if matches!(apres, "ton" | "ta" | "tes" | "votre" | "vos") && fin(apres3) => return Some("mets".into()),
        // « jusqu'au quinze mais. » → « mai ».
        "mais" if (NOMBRES_FR.contains(&avant) || (!avant.is_empty() && avant.chars().all(|c| c.is_ascii_digit())) || matches!(avant, "premier" | "1er")) && (fin(apres) || apres.chars().all(|c| c.is_ascii_digit())) => return Some("mai".into()),
        // « Les fleurs que tu m'es offertes » → « m'as » : « tu » + participe, c'est « avoir ».
        "es" if avant2 == "tu" && matches!(avant, "m'" | "t'" | "l'" | "nous" | "vous" | "les" | "leur" | "lui" | "en" | "y") && allure_participe(apres) && masculin_singulier(apres, t).is_some_and(|ms| t.paire("a", &ms) >= 20) => return Some("as".into()),
        // « Il s'en ait fallu » → « est » : un verbe pronominal se conjugue avec « être ».
        "ait" | "aient" | "ai" | "as" if matches!(avant, "s'" | "se") || (matches!(avant, "en" | "y") && matches!(avant2, "s'" | "se")) => {
            return Some(match m { "ait" => "est", "aient" => "sont", "ai" => "suis", _ => "es" }.into());
        }
        // « nous avons du en appeler » → « dû ».
        "du" if (AUX_AVOIR.contains(&avant) || (adverbe_fr(avant) && AUX_AVOIR.contains(&avant2))) && (infinitif(apres) || (matches!(apres, "en" | "y" | "le" | "la" | "les" | "l'" | "lui" | "leur" | "me" | "te" | "se" | "nous" | "vous") && infinitif(apres2))) => return Some("dû".into()),
        // « Je me demande ou ils sont » → « où ».
        "ou" if matches!(avant2, "me" | "te" | "se" | "nous" | "vous" | "je" | "j'" | "tu" | "il" | "elle" | "on" | "ils" | "elles" | "ne" | "pas" | "sais" | "sait") && matches!(avant, "demande" | "demandes" | "demandent" | "demandais" | "demandait" | "sais" | "sait" | "savoir" | "savez" | "savons" | "ignore" | "ignorais" | "voir" | "dire" | "dis" | "devine" | "comprends" | "montre" | "explique" | "là" | "jusqu'") && PRONOMS_SUJETS.contains(&apres) => return Some("où".into()),
        // « Quoiqu'on en dise » → « Quoi qu'on ».
        "quoiqu'" if matches!(apres, "on" | "il" | "elle" | "ils" | "elles") && (matches!(apres2, "dise" | "disent" | "fasse" | "fassent" | "arrive" | "pense" | "pensent" | "fasses" | "dises") || (apres2 == "en" && matches!(apres3, "dise" | "disent" | "pense" | "pensent"))) => return Some("quoi qu'".into()),
        // « sur leurs terrasse » → « leur » : devant un nom au singulier.
        "leurs" if !apres.ends_with(['s', 'x']) && t.compte(&format!("{apres}s")) >= 20 && t.paire("leur", apres) >= 5 * t.paire("leurs", apres).max(1) && t.paire("le", apres) + t.paire("la", apres) >= 20 => return Some("leur".into()),
        // « m'ont particulièrement plus, » → « plu ».
        "plus" if fin(apres) && adverbe_fr(avant) && avant != "plus" && AUX_AVOIR.contains(&avant2) && !f[i.saturating_sub(6)..i].iter().any(|x| matches!(x.as_str(), "ne" | "n'")) => return Some("plu".into()),
        _ => {}
    }
    // « Nous avons fouiller » → « fouillé » (pas après « a », qui peut être « à »).
    if let Some(b) = m.strip_suffix("er")
        && AUX_AVOIR.contains(&avant)
        && avant != "a"
    {
        let c = format!("{b}é");
        if t.compte(&c) >= 50 && t.paire(avant, m) == 0 && t.paire("a", &c) >= 3 {
            return Some(c);
        }
    }
    // « le professeur est entrer » → « entré » : après « être », le participe.
    if let Some(b) = m.strip_suffix("er")
        && (ETRE_SINGULIER.contains(&avant) || ETRE_PLURIEL.contains(&avant) || matches!(avant, "suis" | "es" | "sommes" | "êtes"))
    {
        let c = format!("{b}é");
        if t.compte(&c) >= 50 && t.paire(avant, &c) >= 20 && t.paire(avant, &c) >= 20 * t.paire(avant, m).max(1) {
            return Some(c);
        }
    }
    // « n'a rien voulut » → « voulu » : après « avoir », le participe, pas le passé simple.
    if let Some(b) = m.strip_suffix("ut")
        && i >= 1
        && m.chars().count() >= 5
        && t.paire(&f[i - 1], m) * 5 <= t.paire(&f[i - 1], &format!("{b}u")).max(1)
    {
        let mut a = i - 1;
        while a > 0 && i - a <= 2 && adverbe_fr(&f[a]) {
            a -= 1;
        }
        let c = format!("{b}u");
        if AUX_AVOIR.contains(&f[a].as_str()) && t.compte(&c) >= 50 && t.paire("a", &c) >= 20 {
            return Some(c);
        }
    }
    // « sans y prêté attention » → « prêter » : après une préposition et un pronom, l'infinitif.
    if let Some(b) = m.strip_suffix('é')
        && matches!(avant, "y" | "en" | "lui" | "leur" | "me" | "te" | "se" | "s'")
        && matches!(avant2, "sans" | "pour" | "de" | "d'" | "à")
    {
        let c = format!("{b}er");
        if t.compte(&c) >= 50 && t.paire(avant, &c) >= 3 * t.paire(avant, m).max(1) {
            return Some(c);
        }
    }
    // « sur le cite » → « site » : après un déterminant, l'homophone qui est un nom.
    if det(avant) && let Some(r) = m.strip_prefix('c') {
        let c = format!("s{r}");
        if t.paire(avant, &c) >= 200 && t.paire(avant, &c) >= 50 * t.paire(avant, m).max(1) {
            return Some(c);
        }
    }
    None
}

/// Un mot inconnu à qui il manque ou qu'il a de trop une lettre selon des fautes courantes
/// (« apperçu », « regrète », « raccourcisent », « continurons », « immediatly », « wating »).
fn mot_mal_forme(m: &str, t: &Table, en: bool) -> Option<String> {
    if t.compte(m) > 5 || m.chars().count() < 5 || !m.chars().all(char::is_alphabetic) {
        return None;
    }
    let ch: Vec<char> = m.chars().collect();
    let voyelle = |c: char| "aeiouyéèêàâîôûù".contains(c);
    let mut cands: Vec<String> = Vec::new();
    // Une consonne doublée en trop (en français : en anglais, trop de noms propres).
    for k in 1..ch.len() {
        if !en && ch[k] == ch[k - 1] && !voyelle(ch[k]) {
            let mut v = ch.clone();
            v.remove(k);
            cands.push(v.into_iter().collect());
        }
    }
    if !en {
        // « regrète » → « regrette », « appèle » → « appelle ».
        for k in 0..ch.len().saturating_sub(2) {
            if ch[k] == 'è' && !voyelle(ch[k + 1]) && ch[k + 2] == 'e' {
                let mut v = ch.clone();
                v[k] = 'e';
                v.insert(k + 1, ch[k + 1]);
                cands.push(v.into_iter().collect());
            }
        }
        // « raccourcisent » → « raccourcissent ».
        if let Some(b) = m.strip_suffix("isent") {
            cands.push(format!("{b}issent"));
        }
        // « continurons » → « continuerons ».
        for fin in ["rons", "rez", "ront", "rai", "ras", "rait", "rais", "raient"] {
            if let Some(b) = m.strip_suffix(fin) {
                cands.push(format!("{b}e{fin}"));
            }
        }
    } else {
        // « immediatly » → « immediately », « wating » → « waiting ».
        if let Some(b) = m.strip_suffix("tly") {
            cands.push(format!("{b}tely"));
        }
        for k in 1..ch.len() {
            for c in ['i', 'e', 'a'] {
                let mut v = ch.clone();
                v.insert(k, c);
                cands.push(v.into_iter().collect());
            }
        }
    }
    let plancher = if en { 50 } else { 15 };
    let n = t.compte(m);
    let mut best: Vec<(u32, String)> = cands.into_iter().map(|c| (t.compte(&c), c)).filter(|x| x.0 >= plancher && x.0 >= 100 * n).collect();
    best.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    best.dedup_by(|a, b| a.1 == b.1);
    match best.as_slice() {
        [] => None,
        [seul] => Some(seul.1.clone()),
        [a, b, ..] => (a.0 >= 10 * b.0).then(|| a.1.clone()),
    }
}

/// Des fautes anglaises qui demandent de regarder un peu plus loin (03/12 soir).
fn regle_fixe_anglais3(f: &[String], i: usize, t: &Table) -> Option<String> {
    let m = f[i].as_str();
    let avant = if i == 0 { FIN } else { f[i - 1].as_str() };
    let apres = f.get(i + 1).map_or(FIN, String::as_str);
    let apres2 = f.get(i + 2).map_or(FIN, String::as_str);
    let etre = |x: &str| matches!(x, "is" | "are" | "was" | "were" | "be" | "been" | "'s" | "'re" | "am");
    let pronom = |x: &str| matches!(x, "i" | "you" | "he" | "she" | "it" | "we" | "they");
    let nom = |x: &str| t.paire("the", x) >= 50 && !x.ends_with("ing") && !matches!(x, "to" | "and" | "of" | "for" | "that" | "time");
    let pluriel = |x: &str| (x.ends_with('s') && !x.ends_with("ss") && !x.ends_with("us") && !x.ends_with("is")) || matches!(x, "children" | "people" | "men" | "women" | "feet" | "teeth" | "mice");
    match m {
        // « There are to many cars » → « too ».
        "to" if matches!(apres, "many" | "much") && (etre(avant) || matches!(avant, "far" | "way")) => return Some("too".into()),
        // « announced it's new policy » → « its ».
        "it's" if avant.ends_with("ed") && !apres.ends_with("ing") && !matches!(apres, "a" | "an" | "the" | "not" | "to" | "been" | "very" | "so" | "too") && nom(apres2) => return Some("its".into()),
        // « my phone had dyed. » → « died ».
        "dyed" if matches!(apres, FIN | "," | "in" | "of" | "from" | "at" | "last" | "yesterday" | "suddenly" | "and") => return Some("died".into()),
        // « looses theirs » → « loses ».
        "looses" | "loosing" if pronom(avant) || matches!(avant, "anyone" | "someone" | "everyone" | "nobody" | "who" | "team" | "and" | "never" | "always") || matches!(apres, "his" | "her" | "their" | "theirs" | "my" | "your" | "our" | "its" | "the" | "a" | "weight") => return Some(if m == "looses" { "loses" } else { "losing" }.into()),
        // « a shady spot were they could sit » → « where ».
        "were" if pronom(apres) && matches!(apres2, "could" | "can" | "would" | "will" | "might" | "should" | "must" | "had" | "live" | "lived" | "found") && !matches!(avant, FIN | "," | "if" | "as" | "and" | "but") => return Some("where".into()),
        _ => {}
    }
    // « the museum, which were » → « was » : la relative reprend le nom juste avant la virgule.
    if matches!(m, "were" | "are" | "have") && matches!(avant, "which" | "who" | "that") && i >= 4 && f[i - 2] == "," && matches!(f[i - 4].as_str(), "the" | "a" | "an" | "this" | "that" | "my" | "our" | "his" | "her" | "their" | "your") && nom(&f[i - 3]) && !pluriel(&f[i - 3]) {
        return Some(match m { "were" => "was", "are" => "is", _ => "has" }.into());
    }
    // « The children, who had been waiting since noon, was exhausted » : le verbe après la relative
    // entre virgules s'accorde avec le nom d'avant.
    if matches!(m, "was" | "were" | "is" | "are" | "has" | "have") && avant == "," && i >= 2 {
        let ouvre = f[..i - 1].iter().rposition(|x| x == "," || x == FIN)?;
        if f[ouvre] == "," && ouvre >= 2 && f.get(ouvre + 1).is_some_and(|x| matches!(x.as_str(), "which" | "who" | "that")) {
            let tete = f[ouvre - 1].as_str();
            let debut = f[..ouvre].iter().rposition(|x| x == FIN).map_or(0, |p| p + 1);
            if ouvre - debut <= 4 && matches!(f[debut].as_str(), "the" | "a" | "an" | "this" | "my" | "our" | "his" | "her" | "their" | "your" | "its") && (nom(tete) || pluriel(tete)) {
                let c = match (m, pluriel(tete)) {
                    ("was", true) => "were",
                    ("were", false) => "was",
                    ("is", true) => "are",
                    ("are", false) => "is",
                    ("has", true) => "have",
                    ("have", false) => "has",
                    _ => "",
                };
                if !c.is_empty() {
                    return Some(c.into());
                }
            }
        }
    }
    // « as replacements takes a while » → « take » : un nom au pluriel sujet.
    if i >= 2 && m.ends_with('s') && !m.ends_with("ss") && pluriel(avant) && avant.len() > 1 && nom(&avant[..avant.len() - 1]) && matches!(f[i - 2].as_str(), "as" | "because" | "when" | "," | "since" | "while" | "if") {
        let b = &m[..m.len() - 1];
        if t.paire("they", b) >= 20 && t.paire("it", m) >= 20 && t.paire("the", avant) >= 20 && !matches!(apres, "of" | "and" | ",") {
            return Some(b.to_string());
        }
    }
    // « The recipe call for » → « calls » : le verbe d'un nom au singulier en tête de phrase.
    if i >= 2 && (i == 2 || f[i - 3] == FIN) && matches!(f[i - 2].as_str(), "the" | "a" | "this" | "my" | "our" | "your" | "his" | "her" | "its") && !pluriel(avant) && !matches!(avant, "police" | "staff" | "people" | "team" | "family" | "government" | "rest" | "majority" | "number" | "couple" | "pair" | "group" | "crew" | "class" | "jury" | "audience" | "public") && matches!(apres, "for" | "the" | "a" | "an" | "to" | "me" | "us" | "him" | "her" | "them" | "it" | "my" | "your" | "his" | "our") {
        let c = format!("{m}s");
        if !m.ends_with('s') && t.paire("it", &c) >= 20 && t.paire("they", m) >= 20 && t.paire(avant, m) <= t.paire(avant, &c) {
            return Some(c);
        }
    }
    // « Although the museum was crowded, we manage to see » → « managed » : le récit est au passé.
    if i >= 2 && pronom(avant) && apres == "to" && f[i - 2] == "," {
        let debut = f[..i].iter().rposition(|x| x == FIN).map_or(0, |p| p + 1);
        if matches!(f[debut].as_str(), "although" | "when" | "because" | "as" | "while" | "since" | "after" | "though") && f[debut..i].iter().any(|x| matches!(x.as_str(), "was" | "were" | "had")) {
            let c = if m.ends_with('e') { format!("{m}d") } else { format!("{m}ed") };
            if t.paire(avant, &c) >= 10 && t.paire(avant, m) >= 10 {
                return Some(c);
            }
        }
    }
    None
}

/// 4. La dernière passe : les accords à distance et les règles du 03/12 soir.
fn passe_finale(formes: &mut [String], touchable: &[bool], change: &mut [bool], t: &Table, en: bool) {
    for i in 0..formes.len() {
        if !touchable[i] {
            continue;
        }
        if let Some(c) = mot_mal_forme(&formes[i], t, en) {
            formes[i] = c;
            change[i] = true;
        }
        let c = if en { regle_fixe_anglais3(formes, i, t) } else { regle_fixe3(formes, i, t) };
        if let Some(c) = c {
            formes[i] = c;
            change[i] = true;
        }
    }
    if en {
        return;
    }
    for i in 0..formes.len() {
        if !touchable[i] {
            continue;
        }
        let tous = || (formes[i] == "tous" && i >= 2 && (AUX_AVOIR.contains(&formes[i - 1].as_str()) || ETRE.contains(&formes[i - 1].as_str())) && sujet_nominal(formes, i - 1, t).is_some_and(|s| s.0 && s.1)).then(|| "toutes".to_string());
        let c = accord_etre(formes, i, t).or_else(|| accord_avoir(formes, i, t)).or_else(|| accord_epithete(formes, i, t)).or_else(|| verbe_sujet_pluriel(formes, i, t)).or_else(tous);
        if let Some(c) = c {
            formes[i] = c;
            change[i] = true;
        }
    }
}

/// Reste-t-il dans le texte (déjà corrigé) une faute que le correcteur reconnaît sans savoir la
/// corriger ? Il vaut mieux alors se taire que rendre un texte à moitié corrigé.
pub fn reste_douteux(texte: &str, en: bool, t: &Table) -> bool {
    raison_douteux(texte, en, t).is_some()
}

/// Pourquoi il se tairait (pour les essais).
pub fn raison_douteux(texte: &str, en: bool, t: &Table) -> Option<&'static str> {
    let js = jetons(texte);
    let f: Vec<String> = js.iter().map(|j| j.forme.clone()).collect();
    for i in 0..f.len() {
        let m = f[i].as_str();
        let ecrit = &texte[js[i].debut..js[i].fin];
        let debut = i == 0 || f[i - 1] == FIN;
        // Un mot inconnu laissé tel quel.
        if js[i].mot && m.chars().count() >= 4 && m.chars().all(|c| c.is_alphabetic() || c == '\'') && (debut || !ecrit.starts_with(char::is_uppercase)) && !ecrit.chars().skip(1).any(char::is_uppercase) && t.compte(m) < 3 && !bien_forme(m, en, t) {
            return Some("inconnu");
        }
        if en {
            continue;
        }
        // Le subjonctif attendu, pas trouvé.
        if place_subjonctif(&f, i).is_some() && subjonctif(&f, i, t).is_some() {
            return Some("subjonctif");
        }
        if i < 2 {
            continue;
        }
        let aux = if matches!(f[i - 1].as_str(), "pas" | "plus" | "jamais" | "bien" | "déjà" | "très" | "toujours") && i >= 3 { f[i - 2].as_str() } else { f[i - 1].as_str() };
        let participe = |x: &str| x.chars().count() >= 3 && (x.ends_with('é') || ((x.ends_with('i') || x.ends_with('u')) && t.paire("a", x) >= 20));
        // Après « être » au pluriel, un participe au singulier (« elles sont arrivé »).
        if ETRE_PLURIEL.contains(&aux) && (participe(m) || (m.ends_with('e') && m.chars().count() >= 4 && t.compte(&format!("{m}s")) >= 3 && !matches!(m, "même" | "comme" | "presque" | "encore" | "ensemble" | "libre"))) {
            return Some("etre_pluriel");
        }
        // Après un sujet féminin, un participe masculin (« elle est arrivé », « elles se sont levés »).
        let mut k = i - 2;
        if matches!(f[k].as_str(), "se" | "s'" | "ne" | "n'") && k > 0 {
            k -= 1;
        }
        if ETRE.contains(&aux) && matches!(f[k].as_str(), "elle" | "elles") {
            let b = m.strip_suffix('s').unwrap_or(m);
            if participe(b) && t.compte(&format!("{b}e")) >= 3 {
                return Some("feminin");
            }
        }
        // Un verbe pronominal au passé (« se sont demandé », « s'est brisée ») : l'accord dépend du
        // complément, que le correcteur ne lit pas.
        if ETRE.contains(&aux) && matches!(f[i - 2].as_str(), "se" | "s'") && (participe(m.trim_end_matches('s').trim_end_matches('e')) || participe(m)) {
            return Some("pronominal");
        }
        // « les a félicité » : le complément « les » placé avant veut l'accord.
        if AUX_AVOIR.contains(&aux) && f[i - 2] == "les" && participe(m) {
            return Some("les_a");
        }
        // « quelque soit » : « quel que soit », accordé au nom qui suit.
        if matches!(m, "soit" | "soient") && matches!(f[i - 1].as_str(), "quelque" | "quelques") {
            return Some("quelque_soit");
        }
        // « tous » après un sujet féminin pluriel.
        if m == "tous" && f[k] == "elles" {
            return Some("tous_elles");
        }
        // Après « avoir », un participe accordé sans complément placé avant (« nous avons dégustés »).
        if AUX_AVOIR.contains(&aux) && (m.ends_with("és") || m.ends_with("ées") || m.ends_with("ée")) {
            let b = m.trim_end_matches('s').trim_end_matches('e');
            let k0 = i.saturating_sub(6);
            let complement = f[k0..i - 1].iter().any(|x| matches!(x.as_str(), "que" | "qu'" | "les" | "la" | "l'" | "me" | "m'" | "te" | "t'" | "nous" | "vous"));
            if participe(b) && !complement {
                return Some("accorde_sans_complement");
            }
        }
        // Après « avoir », un participe sans accord alors qu'un complément au pluriel est placé
        // avant (« les livres que j'ai lu »).
        if AUX_AVOIR.contains(&aux) && participe(m) {
            let mut q = i - 1;
            while q > 0 && i - 1 - q <= 4 {
                q -= 1;
                if f[q] == FIN || f[q] == "," {
                    break;
                }
                if (f[q] == "que" || f[q] == "qu'") && q >= 2 && (2..=4).any(|d| q >= d && DET_PLURIEL.contains(&f[q - d].as_str()) && f[q - d + 1..q].iter().all(|x| x.chars().all(char::is_alphabetic))) && !matches!(f[q - 1].as_str(), "fois" | "façon" | "manière") && !(m.ends_with('s')) {
                    return Some("complement_pluriel");
                }
            }
        }
    }
    None
}

/// Réglages : à partir de combien un mot est « connu », et de combien un remplaçant doit être
/// plus probable que le mot écrit.
#[derive(Clone, Copy, Debug)]
pub struct Reglages {
    pub connu: u32,
    /// Écart minimal (log) pour remplacer un mot connu.
    pub ecart_connu: f64,
    /// Écart minimal (log) entre le meilleur et le deuxième remplaçant d'un mot inconnu.
    pub ecart_inconnu: f64,
    /// Compte minimal d'un remplaçant de mot inconnu.
    pub compte_remplacant: u32,
    /// Chercher aussi les mots à deux lettres près (français, anglais).
    pub deux_fr: bool,
    pub deux_en: bool,
}

pub const REGLAGES: Reglages = Reglages { connu: 3, ecart_connu: 7.0, ecart_inconnu: 2.5, compte_remplacant: 30, deux_fr: false, deux_en: false };

/// Une correction : la position du mot dans le texte et ce qui le remplace.
#[derive(Debug, Clone)]
pub struct Correction {
    pub debut: usize,
    pub fin: usize,
    pub ecrit: String,
    pub juste: String,
}

/// Les corrections sûres du texte (vide si rien n'est sûr, ou si les comptes manquent).
pub fn corrections(texte: &str, en: bool) -> Vec<Correction> {
    match table(en) {
        // Puis le JEPA mot caché, sur les mots inconnus laissés (accord de Tony, 01/12).
        Some(t) => {
            let mut cs = corrections_avec(texte, en, t, REGLAGES);
            let plus = crate::mot_cache::ajouts(texte, en, t, &cs);
            cs.extend(plus);
            cs.sort_by_key(|c| c.debut);
            cs
        }
        None => Vec::new(),
    }
}

pub fn corrections_avec(texte: &str, en: bool, t: &Table, r: Reglages) -> Vec<Correction> {
    let js = jetons(texte);
    let mut formes: Vec<String> = js.iter().map(|j| j.forme.clone()).collect();
    // Les mots auxquels on peut toucher : pas les noms propres (majuscule hors début de phrase),
    // ni les sigles, ni les morceaux de liens ou d'adresses.
    let touchable: Vec<bool> = (0..js.len())
        .map(|i| {
            let j = &js[i];
            if !j.mot {
                return false;
            }
            let ecrit = &texte[j.debut..j.fin];
            let debut_phrase = i == 0 || js[i - 1].forme == FIN;
            let majuscule = ecrit.chars().next().is_some_and(char::is_uppercase);
            let sigle = ecrit.chars().filter(|c| c.is_alphabetic()).count() > 1 && ecrit.chars().all(|c| !c.is_lowercase());
            let lien = texte[..j.debut].ends_with(['@', '/', '.', '_', '-']) || texte[j.fin..].starts_with(['@', '/', '_']) || (texte[j.fin..].starts_with('.') && texte[j.fin + 1..].starts_with(|c: char| c.is_alphabetic()));
            let capitale_au_milieu = ecrit.chars().skip(1).any(char::is_uppercase);
            if (en && ecrit == "I") || (!en && matches!(j.forme.as_str(), "vingt" | "cent") && texte[..j.debut].ends_with('-')) || (!en && j.forme == "demie" && texte[j.fin..].starts_with('-')) {
                return true;
            }
            !((majuscule && !debut_phrase) || capitale_au_milieu || sigle || lien || texte[j.fin..].strip_prefix('-').is_some_and(|x| x.starts_with(char::is_alphabetic)) || j.forme == "fonds")
        })
        .collect();
    let contexte = |formes: &[String], i: usize| (if i == 0 { FIN.to_string() } else { formes[i - 1].clone() }, formes.get(i + 1).cloned().unwrap_or_else(|| FIN.to_string()));
    let mut change = vec![false; js.len()];
    // Après « il faut que tu », « pour qu'il »… le verbe est au subjonctif : ses formes ne se
    // devinent pas sur les voisins, on n'y touche pas.
    let apres_que = |formes: &[String], i: usize| i >= 2 && PRONOMS_SUJETS.contains(&formes[i - 1].as_str()) && (formes[i - 2] == "que" || formes[i - 2] == "qu'");
    if en {
        for i in 0..js.len() {
            if touchable[i] && let Some(c) = regle_fixe_anglais(&formes, i).or_else(|| regle_fixe_anglais2(&formes, i, t)) {
                formes[i] = c;
                change[i] = true;
            }
        }
    }
    // 1. Les mots inconnus : c'est une faute, on cherche le mot voulu.
    for _ in 0..2 {
        for i in 0..js.len() {
            if !touchable[i] || change[i] || t.compte(&js[i].forme) >= r.connu {
                continue;
            }
            // « vous faisez » : une faute que la grammaire règle seule.
            if !en && let Some(c) = regle_fixe2(&formes, i, t) {
                formes[i] = c;
                change[i] = true;
                continue;
            }
            if !en && apres_que(&formes, i) {
                // « il faut que tu vien » : l'indicatif à une lettre près, mis au subjonctif.
                let essai = ["s", "t"].iter().find_map(|x| {
                    let mut g = formes.clone();
                    g[i] = format!("{}{x}", formes[i]);
                    (t.compte(&g[i]) >= 100).then(|| self::subjonctif(&g, i, t)).flatten()
                });
                if let Some(c) = essai {
                    formes[i] = c;
                    change[i] = true;
                }
                continue;
            }
            let (avant, apres) = contexte(&formes, i);
            let note = |m: &str| t.log_suite(&avant, m) + t.log_suite(m, &apres);
            // Un mot rare mais bien formé (« pliantes » : « pliante » est connu) n'est pas une faute.
            if bien_forme(&js[i].forme, en, t) {
                continue;
            }
            let majuscule = texte[js[i].debut..].starts_with(char::is_uppercase);
            // Un mot anglais inconnu et court, ou avec des capitales au milieu, est souvent un vrai mot ou un sigle.
            let court = en && js[i].forme.chars().count() < 8;
            if en && (js[i].forme.chars().count() < 5 || texte[js[i].debut..js[i].fin].chars().skip(1).any(char::is_uppercase)) {
                continue;
            }
            let mut cs: Vec<(f64, String)> = voisins(&js[i].forme, t, if en { r.deux_en } else { r.deux_fr })
                .into_iter()
                // Un mot anglais court : deux lettres inversées seulement (« freind »), le reste est trop incertain.
                // 03/12 : ou une lettre doublée ou dédoublée (« tomorow », « untill »).
                // Autrement, il faut le mot voulu des deux côtés (« been wating for » → « waiting »).
                .filter(|(c, _)| !court || memes_lettres(&js[i].forme, c) || lettre_doublee(&js[i].forme, c) || (t.paire(&avant, c) >= 20 && t.paire(c, &apres) >= 20 && t.compte(c) >= 500))
                .filter(|(c, _)| faute_de_frappe(&js[i].forme, c) && (!majuscule || t.compte(c) >= 2000))
                .filter(|(c, _)| t.compte(c) >= r.compte_remplacant && (t.paire(&avant, c) > 0 || t.paire(c, &apres) > 0))
                .map(|(c, cout)| (note(&c) - cout, c))
                .collect();
            cs.sort_by(|a, b| b.0.total_cmp(&a.0));
            let choix = match cs.as_slice() {
                [] => None,
                [seul] => Some(seul.1.clone()),
                [a, b, ..] => (a.0 - b.0 >= r.ecart_inconnu).then(|| a.1.clone()),
            };
            if let Some(c) = choix {
                formes[i] = c;
                change[i] = true;
            }
        }
    }
    // 1 bis. Les fautes si courantes que la table les connaît, et les verbes que leur sujet réclame.
    for i in 0..js.len() {
        if touchable[i] && !change[i] && t.compte(&formes[i]) >= r.connu {
            let majuscule = texte[js[i].debut..].starts_with(char::is_uppercase);
            let c = if en { verbe_anglais(&formes, i).or_else(|| chacun_anglais(&formes, i)).or_else(|| regle_fixe_anglais(&formes, i)).or_else(|| regle_fixe_anglais2(&formes, i, t)) } else { regle_fixe(&formes, i, t).or_else(|| regle_fixe2(&formes, i, t)) }
                .or_else(|| faute_courante(&formes, i, majuscule, t))
                .or_else(|| if en { None } else { subjonctif(&formes, i, t).or_else(|| verbe_du_sujet(&formes, i, t)).or_else(|| temps_compose(&formes, i, t)).or_else(|| participe_en_it(&formes, i, t)) });
            if let Some(c) = c {
                formes[i] = c;
                change[i] = true;
            }
        }
    }
    // 2. Les mots connus : à chaque tour, la correction qui gagne le plus, si elle gagne assez.
    // Si un voisin pourrait aussi être corrigé pour rendre la suite juste (« frère à acheté » :
    // « a acheté » ou « à acheter » ?), c'est ambigu : on ne touche à aucun des deux.
    let mut bloque = vec![false; js.len()];
    for _ in 0..8 {
        let mut possibles: Vec<(f64, usize, String)> = Vec::new();
        // Les corrections écartées par les règles d'accord comptent quand même comme rivales :
        // elles montrent que la suite peut se réparer autrement.
        let mut rivales: Vec<(f64, usize)> = Vec::new();
        for i in 0..js.len() {
            if !touchable[i] || change[i] || bloque[i] || t.compte(&formes[i]) < r.connu || (!en && apres_que(&formes, i)) {
                continue;
            }
            let (avant, apres) = contexte(&formes, i);
            let note = |m: &str| t.log_suite(&avant, m) + t.log_suite(m, &apres);
            let base = note(&formes[i]);
            let m = &formes[i];
            for c in variantes(m, en, t) {
                if (!en && !echange_permis(&formes, i, &c)) || (en && !echange_anglais(m, &c)) {
                    rivales.push((note(&c) - base, i));
                    continue;
                }
                // Le nombre d'un verbe (« mange » / « mangent ») se lit sur son sujet : seulement
                // juste après un pronom sujet, ou vers le pluriel après un nom au pluriel.
                if !en {
                    let pluriel_verbe = |x: &str| x.ends_with("ent");
                    if pluriel_verbe(m) != pluriel_verbe(&c) {
                        let pronom = matches!(avant.as_str(), "il" | "elle" | "on" | "ils" | "elles");
                        let nom_pluriel = pluriel_verbe(&c) && avant.ends_with(['s', 'x']) && i >= 2 && DET_PLURIEL.contains(&formes[i - 2].as_str());
                        if !pronom && !nom_pluriel {
                            rivales.push((note(&c) - base, i));
                            continue;
                        }
                    }
                }
                // Singulier ou pluriel (« enfant » / « enfants ») : c'est le déterminant juste avant
                // qui le dit. Ailleurs, l'accord dépend d'un mot plus loin.
                if !en {
                    let nombre = |a: &str, b: &str| b.strip_suffix(['s', 'x']) == Some(a);
                    if (nombre(m, &c) && !DET_PLURIEL.contains(&avant.as_str())) || (nombre(&c, m) && !(DET_MASCULIN.contains(&avant.as_str()) || DET_FEMININ.contains(&avant.as_str()) || DET_SINGULIER.contains(&avant.as_str()))) {
                        rivales.push((note(&c) - base, i));
                        continue;
                    }
                }
                // La personne d'un verbe (« aidera » / « aiderai », « avais » / « avait ») se lit sur
                // son pronom sujet : sans pronom, ou si le mot écrit va déjà avec, on n'y touche pas.
                if !en {
                    let personne = |x: &str| ["rai", "rais", "rait", "raient", "ra", "ras", "ais", "ait", "aient"].iter().any(|f| x.ends_with(f));
                    if personne(m) && personne(&c) {
                        let ok = pronom_sujet(&formes, i).is_some_and(|p| va_avec(p, &c) && !va_avec(p, m));
                        if !ok {
                            rivales.push((note(&c) - base, i));
                            continue;
                        }
                    }
                }
                // En anglais, une terminaison (-s, -ed) ne change que si le mot d'avant la réclame :
                // « he go » → « goes », « has fix » → « fixed ».
                if en && !homophone(m, &c, en) {
                    let ok = if c.ends_with("ed") && !m.ends_with("ed") && !m.ends_with('s') {
                        matches!(avant.as_str(), "has" | "have" | "had")
                    } else if c.ends_with('s') && !m.ends_with('s') {
                        // « did she admit », « let it melt » : le pronom n'est pas le sujet d'un présent.
                        let tete = i < 2 || matches!(formes[i - 2].as_str(), FIN | "," | "and" | "but" | "because" | "when" | "if");
                        (tete || !matches!(avant.as_str(), "he" | "she" | "it")) && matches!(avant.as_str(), "he" | "she" | "it" | "these" | "those" | "many" | "several" | "two" | "three" | "few")
                    } else if m.ends_with('s') && !c.ends_with('s') && !c.ends_with("ed") {
                        matches!(avant.as_str(), "i" | "you" | "we" | "they" | "a" | "an" | "this" | "each" | "every")
                    } else {
                        false
                    };
                    if !ok {
                        rivales.push((note(&c) - base, i));
                        continue;
                    }
                }
                // Un verbe changé en petit mot (« sont » → « son ») quand la phrase s'arrête juste
                // après le mot suivant : « … sont magnifique. » est un accord manqué, pas « son ».
                if !en && matches!((m.as_str(), c.as_str()), ("sont", "son") | ("est", "et") | ("ont", "on") | ("a", "à")) && formes.get(i + 2).is_none_or(|x| x == FIN || x == ",") {
                    rivales.push((note(&c) - base, i));
                    continue;
                }
                let gain = note(&c) - base;
                if gain >= r.ecart_connu && (t.paire(&avant, &c) > 0 || t.paire(&c, &apres) > 0) {
                    rivales.push((gain, i));
                    possibles.push((gain, i, c));
                }
            }
        }
        possibles.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some((g, i, c)) = possibles.first().cloned() else { break };
        // « Ma sœur à mangé » : après un sujet, c'est « a mangé », pas « à manger ».
        let a_auxiliaire = |p: &(f64, usize, String)| {
            !en && formes[p.1] == "à" && p.2 == "a" && p.1 >= 1 && formes.get(p.1 + 1).is_some_and(|x| x.ends_with('é')) && (matches!(formes[p.1 - 1].as_str(), "il" | "elle" | "on" | "qui" | "y") || nom_accorde(&formes, p.1 - 1, t).is_some())
        };
        if let Some(p) = possibles.iter().find(|p| a_auxiliaire(p)).cloned() {
            formes[p.1] = p.2;
            change[p.1] = true;
            continue;
        }
        if let Some(rival) = rivales.iter().find(|p| p.1 != i && p.1.abs_diff(i) == 1 && p.0 >= g - ECART_RIVAL) {
            bloque[i] = true;
            bloque[rival.1] = true;
            continue;
        }
        formes[i] = c;
        change[i] = true;
    }
    // 3. Les accords avec un mot plus loin.
    if !en {
        accords_lointains(&mut formes, &touchable, &mut change, t);
        for i in 0..formes.len() {
            if touchable[i] && let Some(c) = accord_apres_nom(&formes, i, t).or_else(|| participe_sans_complement(&formes, i, t)) {
                formes[i] = c;
                change[i] = true;
            }
        }
        for i in 0..formes.len() {
            if touchable[i] && let Some(c) = tous_toutes(&formes, i, t) {
                formes[i] = c;
                change[i] = true;
            }
        }
    }
    // 4. 03/12 soir : les accords à distance et les dernières règles.
    passe_finale(&mut formes, &touchable, &mut change, t, en);
    let mut sortie: Vec<Correction> = (0..js.len())
        .filter(|&i| change[i] && formes[i] != js[i].forme)
        .map(|i| Correction { debut: js[i].debut, fin: js[i].fin, ecrit: texte[js[i].debut..js[i].fin].to_string(), juste: formes[i].clone() })
        .collect();
    sortie.sort_by_key(|c| c.debut);
    sortie
}

/// Le mot de remplacement écrit comme le mot d'origine (majuscule au début).
fn meme_casse(ecrit: &str, juste: &str) -> String {
    let juste = if juste.ends_with('\'') && ecrit.ends_with('’') { format!("{}’", &juste[..juste.len() - 1]) } else { juste.to_string() };
    if ecrit.chars().next().is_some_and(char::is_uppercase) {
        let mut c = juste.chars();
        c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    } else {
        juste
    }
}

/// Se taire quand il reste une faute reconnue mais pas corrigée (03/12 nuit). Le 03/12 après-midi, Tony
/// demande moins de 20 % de silences, quitte à 10 % de fausses : il répond dès qu'il a corrigé quelque chose.
const SE_TAIRE_SI_DOUTEUX: bool = false;

/// Le texte corrigé, `None` si rien n'est sûr.
pub fn corriger(texte: &str, en: bool) -> Option<String> {
    let cs = corrections(texte, en);
    let r = appliquer(texte, &cs)?;
    // Une faute reconnue mais pas corrigée : un texte à moitié corrigé serait une réponse fausse.
    if SE_TAIRE_SI_DOUTEUX && table(en).is_some_and(|t| reste_douteux(&r, en, t)) {
        return None;
    }
    Some(r)
}

/// 03/12 (Tony : « 0 abstention partout ») : le texte au mieux corrigé, jamais de silence. Si rien de sûr,
/// un second passage moins prudent ; s'il ne trouve toujours rien, le texte tel quel (il n'y voit pas de faute).
pub fn corriger_au_mieux(texte: &str, en: bool) -> String {
    if let Some(r) = corriger(texte, en) {
        return r;
    }
    let Some(t) = table(en) else { return texte.to_string() };
    let large = Reglages { connu: 3, ecart_connu: 3.0, ecart_inconnu: 1.0, compte_remplacant: 5, deux_fr: true, deux_en: true };
    appliquer(texte, &corrections_avec(texte, en, t, large)).unwrap_or_else(|| texte.to_string())
}

/// Faut-il se taire sur ce texte ? Oui s'il y reste, après correction, une faute reconnue que le
/// correcteur ne sait pas corriger.
/// Le texte corrigé sans silence, et pourquoi il se tairait (pour les essais).
pub fn raison_silence(texte: &str, en: bool) -> (String, Option<&'static str>) {
    let Some(t) = table(en) else { return (texte.to_string(), None) };
    let r = appliquer(texte, &corrections(texte, en)).unwrap_or_else(|| texte.to_string());
    let raison = raison_douteux(&r, en, t);
    (r, raison)
}

pub fn a_taire(texte: &str, en: bool) -> bool {
    if !SE_TAIRE_SI_DOUTEUX {
        return false;
    }
    let Some(t) = table(en) else { return false };
    let cs = corrections(texte, en);
    let r = appliquer(texte, &cs).unwrap_or_else(|| texte.to_string());
    reste_douteux(&r, en, t)
}

pub fn appliquer(texte: &str, cs: &[Correction]) -> Option<String> {
    if cs.is_empty() {
        return None;
    }
    let mut r = String::with_capacity(texte.len() + 16);
    let mut p = 0;
    for c in cs {
        // Un mot retiré (« If I would have known » → « If I had known ») : son espace part avec lui.
        if c.juste.is_empty() {
            r.push_str(texte[p..c.debut].trim_end());
            p = c.fin;
            continue;
        }
        r.push_str(&texte[p..c.debut]);
        r.push_str(&meme_casse(&c.ecrit, &c.juste));
        p = c.fin;
    }
    r.push_str(&texte[p..]);
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoupe_les_elisions() {
        let f: Vec<String> = jetons("L'école d’été, aujourd'hui. Don't 3,5 km").into_iter().map(|j| j.forme).collect();
        assert_eq!(f, ["l'", "école", "d'", "été", ",", "aujourd'hui", FIN, "don't", "0", "km"]);
    }

    /// Avec les comptes livrés (sautés s'ils manquent) : des fautes courantes réparées, et rien
    /// touché dans des phrases justes.
    #[test]
    fn corrige_les_fautes_sures() {
        if table(false).is_none() || table(true).is_none() {
            return;
        }
        let fr = |t: &str| corriger(t, false).unwrap_or_else(|| t.to_string());
        assert_eq!(fr("Ma soeur à mangé une pomme."), "Ma soeur a mangé une pomme.");
        assert_eq!(fr("Les filles sont parti tôt."), "Les filles sont parties tôt.");
        assert_eq!(fr("Les chaises que nous avons acheté sont belles."), "Les chaises que nous avons achetées sont belles.");
        assert_eq!(fr("Les voitures de mon voisin sont garé devant la maison."), "Les voitures de mon voisin sont garées devant la maison.");
        assert_eq!(fr("Mon père à réparé la porte."), "Mon père a réparé la porte.");
        let en = |t: &str| corriger(t, true).unwrap_or_else(|| t.to_string());
        assert_eq!(en("I will definately reply tomorrow."), "I will definitely reply tomorrow.");
        // Phrases justes : rien ne change.
        for p in ["Il ne pleut plus et il a plu hier.", "Les enfants jouent dans le jardin.", "Elle est partie à Lyon avec son frère.", "Je vous remercie pour votre message."] {
            assert_eq!(corriger(p, false), None, "{p}");
        }
        for p in ["They are going to the beach tomorrow.", "He has already fixed the problem."] {
            assert_eq!(corriger(p, true), None, "{p}");
        }
    }

    /// 30/11 : les fautes courantes réparées, et les phrases justes que le correcteur abîmait.
    #[test]
    fn repare_sans_abimer() {
        if table(false).is_none() || table(true).is_none() {
            return;
        }
        for (f, j) in [
            ("C'est la premiere fois", "C'est la première fois"), ("J'espere que tu vas bien", "J'espère que tu vas bien"), ("Tu a raison", "Tu as raison"), ("Nous somme en retard", "Nous sommes en retard"),
            ("Je peut venir lundi", "Je peux venir lundi"), ("Je ne sait pas", "Je ne sais pas"), ("On c'est vu hier", "On s'est vu hier"), ("Il ma dit bonjour", "Il m'a dit bonjour"),
            ("Elle est parti hier", "Elle est partie hier"), ("Nous avons reçus votre lettre", "Nous avons reçu votre lettre"), ("Vous avez bien travailler", "Vous avez bien travaillé"), ("Je vais a Paris", "Je vais à Paris"),
        ] {
            assert_eq!(corriger(f, false).as_deref(), Some(j), "{f}");
        }
        for p in ["Vous pouvez renommer la page.", "Une facture échue le 13 avril reste impayée.", "Un devis pour 8 tables pliantes.", "Appuyez sur la touche, puis tapez votre nom.", "Un module semblable à Pickle.", "Une fois qu'on a exécuté le script, il s'arrête.", "Il est convoqué demain.", "Elle est là où tu vas."] {
            assert_eq!(corriger(p, false), None, "{p}");
        }
        assert_eq!(corriger("I recieved your letter", true).as_deref(), Some("I received your letter"));
        assert_eq!(corriger("He dont like coffee", true).as_deref(), Some("He doesn't like coffee"));
    }

    #[test]
    fn table_aller_retour() {
        let t = Table::nouvelle(vec!["a".into(), "b".into()], vec![3, 4], vec![1], vec![2]);
        let u = Table::depuis_octets(&t.vers_octets()).unwrap();
        assert_eq!(u.paire("a", "b"), 2);
        assert_eq!(u.compte("b"), 4);
    }
}
