// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le livre de culture du JEPA connaissance (03/12, cap de Tony : « 0 silence ») : quand la base de faits ne
//! connaît pas la réponse, il cherche les passages qui parlent de la question dans des textes encyclopédiques
//! (Wikipédia, Wikijunior, manuels, en français et en anglais, `poids-preentraines/jepa-connaissance/culture.bin`,
//! chiffré par blocs) et fait voter les mots de ces passages : le candidat qui revient le plus souvent, près des
//! mots de la question et rare ailleurs, est sa meilleure hypothèse. Jamais construit à partir des questions d'un
//! banc ; `construire-culture` le fabrique depuis les textes.
//!
//! Format (en clair, avant chiffrement) : « CULT1 », nombre de passages (u32), nombre de mots (u32), puis les
//! positions (u64) des sections : mots, passages, listes, textes. Mots : longueur (u8), mot, nombre de passages
//! (u32), position (u64) et longueur (u32) de sa liste. Passages : n + 1 positions de texte (u64), n longueurs (u16),
//! la langue (un bit par passage, 1 = anglais). Listes : écarts entre passages, en varint.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Le JEPA qui choisit un candidat d'après les phrases où il apparaît.
#[path = "selecteur.rs"]
pub mod selecteur;

/// Un candidat : sa forme normalisée, ses voix, son texte d'origine.
pub type Vote = (String, f32, String);

pub const MAGIQUE: &[u8; 5] = b"CULT1";
/// Un mot présent dans plus de passages n'a pas de liste : il ne trie rien.
pub const LISTE_MAX: usize = 300_000;

fn plier(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'œ' => 'o',
        _ => c,
    }
}

/// Minuscules sans accents.
pub fn norm(s: &str) -> String {
    s.chars().flat_map(|c| c.to_lowercase()).map(plier).collect()
}

/// Les mots (position en octets, mot).
pub fn mots(t: &str) -> Vec<(usize, &str)> {
    let mut v = Vec::new();
    let mut debut = None;
    for (i, c) in t.char_indices() {
        if c.is_alphanumeric() {
            if debut.is_none() {
                debut = Some(i);
            }
        } else if let Some(d) = debut.take() {
            v.push((d, &t[d..i]));
        }
    }
    if let Some(d) = debut {
        v.push((d, &t[d..]));
    }
    v
}

/// Les mots gardés dans l'index : deux lettres au moins, ou un nombre.
pub fn indexe(m: &str) -> bool {
    m.len() >= 2 || m.chars().all(|c| c.is_ascii_digit())
}

const VIDES: &[&str] = &[
    "le", "la", "les", "l", "un", "une", "des", "de", "du", "d", "et", "ou", "a", "au", "aux", "en", "dans", "sur", "par", "pour", "avec", "sans", "que", "qui", "quoi", "quel", "quelle", "quels", "quelles", "est", "sont", "etait", "ce", "cette", "ces", "il", "elle",
    "ils", "elles", "on", "se", "s", "sa", "son", "ses", "leur", "leurs", "plus", "moins", "tres", "ne", "pas", "y", "t", "c", "qu", "n", "m", "j", "lequel", "laquelle", "combien", "comment", "pourquoi", "quand", "donc", "mais", "ete", "avoir", "etre", "fait",
    "faire", "as", "ont", "avait", "entre", "comme", "aussi", "tout", "tous", "toute", "toutes", "apres", "avant", "depuis", "lors", "dont", "nom", "appelle", "appelee", "appele", "surnomme", "surnommee", "souvent", "the", "an", "of", "in", "on", "at", "to",
    "for", "by", "with", "from", "is", "are", "was", "were", "be", "been", "what", "which", "who", "whom", "whose", "how", "many", "much", "when", "where", "why", "does", "do", "did", "has", "have", "had", "it", "its", "this", "that", "these", "those", "and", "or",
    "as", "into", "than", "most", "more", "called", "known", "name", "also", "there", "their", "his", "her", "he", "she", "they", "would", "you", "your", "can", "one",
];

pub fn vide(m: &str) -> bool {
    VIDES.contains(&m)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Genre {
    Nombre,
    Annee,
    Personne,
    Lieu,
    Autre,
}

fn genre(q: &str) -> Genre {
    let q = format!(" {} ", mots(&norm(q)).iter().map(|x| x.1).collect::<Vec<_>>().join(" "));
    let a = |m: &[&str]| m.iter().any(|x| q.contains(&format!(" {x} ")));
    // 09/12 : « when did the eagles win », « when was … passed » : une date, donc d'abord une année.
    if a(&["quelle annee", "en quelle annee", "what year", "which year", "in what year", "when did", "when was", "when were", "when is", "when does", "en quelle annee"]) {
        return Genre::Annee;
    }
    if a(&["combien", "how many", "how much", "quel nombre", "what number", "boiling point", "freezing point", "point d ebullition", "temperature"]) {
        return Genre::Nombre;
    }
    if a(&["qui", "who", "whom", "quel savant", "quel ecrivain", "quel peintre", "quel compositeur", "quel poete", "quel scientifique", "quel philosophe", "which scientist", "which composer", "which painter", "which writer", "quelle reine", "quel roi"]) {
        return Genre::Personne;
    }
    if a(&["dans quel pays", "quel pays", "dans quelle ville", "quelle ville", "in which country", "which country", "what country", "in which city", "which city", "ou se trouve", "where"]) {
        return Genre::Lieu;
    }
    Genre::Autre
}

/// La question est en anglais (plus de mots-outils anglais que français).
pub fn anglais(q: &str) -> bool {
    let n = norm(q);
    let m = mots(&n);
    let en = ["the", "what", "which", "who", "how", "is", "of", "in", "does", "was", "did", "whose"];
    let fr = ["le", "la", "les", "quel", "quelle", "qui", "est", "de", "du", "combien", "des", "dans", "a"];
    m.iter().filter(|x| en.contains(&x.1)).count() > m.iter().filter(|x| fr.contains(&x.1)).count()
}

/// Le livre ouvert : les mots et la table des passages en mémoire (≈ 60 Mo), les listes et les textes lus sur
/// le disque à la demande.
pub struct Livre {
    fichier: Mutex<crate::coffre::Fichier>,
    mots: HashMap<String, (u32, u64, u32)>,
    positions: Vec<u64>,
    longueurs: Vec<u16>,
    langue: Vec<u8>,
    listes: u64,
    textes: u64,
}

fn u32_a(o: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(o[i..i + 4].try_into().unwrap())
}
fn u64_a(o: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(o[i..i + 8].try_into().unwrap())
}

impl Livre {
    pub fn ouvrir(chemin: &std::path::Path) -> Option<Livre> {
        let mut f = crate::coffre::Fichier::ouvrir(chemin)?;
        let mut t = [0u8; 5 + 4 + 4 + 32];
        if !f.lire(0, &mut t) || &t[..5] != MAGIQUE {
            return None;
        }
        let (n, nm) = (u32_a(&t, 5) as usize, u32_a(&t, 9) as usize);
        let (p_mots, p_pass, listes, textes) = (u64_a(&t, 13), u64_a(&t, 21), u64_a(&t, 29), u64_a(&t, 37));
        let mut o = vec![0u8; (p_pass - p_mots) as usize];
        if !f.lire(p_mots, &mut o) {
            return None;
        }
        let mut mots = HashMap::with_capacity(nm);
        let mut i = 0;
        for _ in 0..nm {
            let l = o[i] as usize;
            let m = std::str::from_utf8(&o[i + 1..i + 1 + l]).ok()?.to_string();
            i += 1 + l;
            mots.insert(m, (u32_a(&o, i), u64_a(&o, i + 4), u32_a(&o, i + 12)));
            i += 16;
        }
        let mut o = vec![0u8; (listes - p_pass) as usize];
        if !f.lire(p_pass, &mut o) {
            return None;
        }
        let positions: Vec<u64> = (0..=n).map(|k| u64_a(&o, 8 * k)).collect();
        let b = 8 * (n + 1);
        let longueurs: Vec<u16> = (0..n).map(|k| u16::from_le_bytes([o[b + 2 * k], o[b + 2 * k + 1]])).collect();
        let langue = o[b + 2 * n..].to_vec();
        Some(Livre { fichier: Mutex::new(f), mots, positions, longueurs, langue, listes, textes })
    }

    pub fn n(&self) -> usize {
        self.longueurs.len()
    }

    pub fn est_anglais(&self, p: u32) -> bool {
        self.langue[p as usize / 8] >> (p % 8) & 1 == 1
    }

    fn df(&self, m: &str) -> usize {
        self.mots.get(m).map_or(0, |x| x.0 as usize)
    }

    fn idf(&self, m: &str) -> f32 {
        ((self.n() as f32 + 1.0) / (self.df(m) as f32 + 1.0)).ln()
    }

    fn liste(&self, m: &str) -> Vec<u32> {
        let Some(&(_, debut, long)) = self.mots.get(m) else { return Vec::new() };
        let mut o = vec![0u8; long as usize];
        if long == 0 || !self.fichier.lock().unwrap().lire(self.listes + debut, &mut o) {
            return Vec::new();
        }
        let (mut v, mut prec, mut x, mut d) = (Vec::new(), 0u32, 0u32, 0);
        for b in o {
            x |= ((b & 0x7f) as u32) << d;
            if b & 0x80 == 0 {
                prec += x;
                v.push(prec);
                x = 0;
                d = 0;
            } else {
                d += 7;
            }
        }
        v
    }

    pub fn texte(&self, p: u32) -> String {
        let (a, b) = (self.positions[p as usize], self.positions[p as usize + 1]);
        let mut o = vec![0u8; (b - a) as usize];
        if !self.fichier.lock().unwrap().lire(self.textes + a, &mut o) {
            return String::new();
        }
        String::from_utf8(o).unwrap_or_default()
    }

    /// La meilleure hypothèse pour la question (texte d'origine du candidat), s'il y a au moins un passage.
    pub fn hypothese(&self, q: &str) -> Option<String> {
        if let Some(r) = par_les_questions(q) {
            return Some(r);
        }
        // 10/12 : le JEPA sélecteur lit les phrases où paraît chaque candidat.
        if let Some(s) = selecteur::installe() {
            return s.choisir(self, q);
        }
        let v = self.votes(q);
        // 10/12 : le JEPA intuition choisit parmi les candidats du livre (poids du mélange appris).
        if let Some(i) = crate::intuition::installee() {
            return choisir_par_intuition(i, q, v);
        }
        v.into_iter().next().map(|x| x.2)
    }

    /// Les passages qui parlent de la question, du meilleur au moins bon, et leurs textes.
    fn passages_classes(&self, nq: &str, qm: &[String], en: bool) -> (Vec<(u32, f32)>, HashMap<u32, String>) {
        // Les passages : somme des idf des mots de la question trouvés, un peu pénalisée par la longueur.
        let mut acc: HashMap<u32, f32> = HashMap::new();
        for m in qm {
            let w = self.idf(m);
            for p in self.liste(m) {
                if self.est_anglais(p) == en {
                    *acc.entry(p).or_insert(0.0) += w;
                }
            }
        }
        let long = |p: u32| 1.0 + self.longueurs[p as usize] as f32 / 400.0;
        let mut ps: Vec<(u32, f32)> = acc.into_iter().map(|(p, s)| (p, s / long(p))).collect();
        ps.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        ps.truncate(2000);
        // Les suites de deux mots de la question retrouvées telles quelles dans le passage.
        let qt: Vec<&str> = mots(&nq).iter().map(|x| x.1).collect();
        let paires: Vec<(String, f32)> = qt.windows(2).filter(|w| !(vide(w[0]) && vide(w[1]))).map(|w| (format!(" {} {} ", w[0], w[1]), (self.idf(w[0]) + self.idf(w[1])) / 2.0)).collect();
        let mut textes: HashMap<u32, String> = HashMap::new();
        for (p, s) in ps.iter_mut() {
            let t = self.texte(*p);
            let plat = format!(" {} ", mots(&norm(&t)).iter().map(|x| x.1).collect::<Vec<_>>().join(" "));
            let b: f32 = paires.iter().filter(|(c, _)| plat.contains(c.as_str())).map(|(_, w)| *w).sum();
            *s += b / long(*p);
            textes.insert(*p, t);
        }
        ps.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        (ps, textes)
    }

    /// Les `k` passages lus pour la question (pour mesurer ce que le livre sait).
    pub fn passages_de(&self, q: &str, k: usize) -> Vec<u32> {
        let nq = norm(q);
        let qm: Vec<String> = mots(&nq).iter().map(|x| x.1.to_string()).filter(|m| !vide(m)).collect();
        self.passages_classes(&nq, &qm, anglais(q)).0.into_iter().take(k).map(|x| x.0).collect()
    }

    /// Un passage de la langue de la question contient tous les mots de `reponse` et le mot le plus rare de la question.
    pub fn ensemble(&self, q: &str, reponse: &str) -> bool {
        let en = anglais(q);
        let (nq, nr) = (norm(q), norm(reponse));
        let r: Vec<&str> = mots(&nr).iter().map(|x| x.1).collect();
        let Some(rare) = mots(&nq).iter().map(|x| x.1).filter(|m| !vide(m) && !r.contains(m) && !self.liste(m).is_empty()).max_by(|a, b| self.idf(a).total_cmp(&self.idf(b))) else { return false };
        let mut communs: std::collections::HashSet<u32> = self.liste(rare).into_iter().filter(|&p| self.est_anglais(p) == en).collect();
        for m in r.iter().filter(|m| indexe(m)) {
            let l: std::collections::HashSet<u32> = self.liste(m).into_iter().collect();
            communs.retain(|p| l.contains(p));
        }
        !communs.is_empty()
    }

    /// 10/12 : ce que le livre pense des options d'une question de culture : part de ses voix qui désignent chaque
    /// option, puis part des passages lus qui la contiennent. Parts égales quand il ne sait rien.
    pub fn avis_options(&self, q: &str, options: &[&str]) -> Vec<Vec<f32>> {
        let en = anglais(q);
        let nq = norm(q);
        let qm: Vec<String> = mots(&nq).iter().map(|x| x.1.to_string()).filter(|m| !vide(m)).collect();
        // Les mots propres à chaque option (pas ceux de la question), avec leur rareté.
        let propres: Vec<Vec<(String, f32)>> = options
            .iter()
            .map(|o| {
                let n = norm(o);
                let mut v: Vec<String> = mots(&n).iter().map(|x| x.1.to_string()).filter(|m| !vide(m) && !qm.contains(m)).collect();
                v.sort();
                v.dedup();
                v.into_iter().map(|m| { let w = self.idf(&m).max(0.1); (m, w) }).collect()
            })
            .collect();
        let part = |o: &[(String, f32)], t: &std::collections::HashSet<&str>| {
            let s: f32 = o.iter().map(|x| x.1).sum();
            if s <= 0.0 { 0.0 } else { (o.iter().filter(|x| t.contains(x.0.as_str())).map(|x| x.1).sum::<f32>() / s).powi(2) }
        };
        let parts = |e: Vec<f32>| {
            let s: f32 = e.iter().map(|x| x + 0.02).sum();
            e.iter().map(|x| (x + 0.02) / s).collect::<Vec<f32>>()
        };
        let mut voix = vec![0.0f32; options.len()];
        let v = self.votes(q);
        let v = &v[..v.len().min(CANDIDATS)];
        let total: f32 = v.iter().map(|x| x.1).sum::<f32>().max(1e-6);
        for (_, w, t) in v {
            let t = norm(t);
            let m: std::collections::HashSet<&str> = mots(&t).iter().map(|x| x.1).collect();
            for (e, o) in voix.iter_mut().zip(&propres) {
                *e += w / total * part(o, &m);
            }
        }
        let mut passages = vec![0.0f32; options.len()];
        if !qm.is_empty() {
            let (ps, textes) = self.passages_classes(&nq, &qm, en);
            let ps = &ps[..ps.len().min(30)];
            let top = ps.first().map_or(1.0, |x| x.1).max(1e-6);
            let total: f32 = ps.iter().map(|x| (x.1 / top).powi(3)).sum::<f32>().max(1e-6);
            for (p, s) in ps {
                let t = norm(&textes[p]);
                let m: std::collections::HashSet<&str> = mots(&t).iter().map(|x| x.1).collect();
                for (e, o) in passages.iter_mut().zip(&propres) {
                    *e += (s / top).powi(3) / total * part(o, &m);
                }
            }
        }
        vec![parts(voix), parts(passages)]
    }

    /// Les candidats et leurs voix, du meilleur au moins bon.
    pub fn votes(&self, q: &str) -> Vec<(String, f32, String)> {
        self.votes_et_passages(q).0
    }

    /// Les candidats, puis les passages lus (avec leur poids) et leurs textes.
    fn votes_et_passages(&self, q: &str) -> (Vec<Vote>, Vec<(u32, f32)>, HashMap<u32, String>) {
        const K: usize = 30;
        let en = anglais(q);
        let g = genre(q);
        let nq = norm(q);
        let qm: Vec<String> = mots(&nq).iter().map(|x| x.1.to_string()).filter(|m| !vide(m)).collect();
        if qm.is_empty() {
            return Default::default();
        }
        let (mut ps, textes) = self.passages_classes(&nq, &qm, en);
        // Un compte (« how many continents ») se lit dans plus de passages : la phrase qui le définit est rare.
        ps.truncate(if g == Genre::Nombre { 10 * K } else { K });
        let Some(top) = ps.first().map(|x| x.1) else { return Default::default() };
        // Le vote : chaque candidat gagne le poids du passage, plus s'il est près d'un mot de la question.
        let mut cands: HashMap<String, (f32, String)> = HashMap::new();
        let mut votes_nombres: HashMap<u32, f32> = HashMap::new();
        // Ce que l'on compte : le mot après « how many », « how much », « combien de ».
        let compte: Option<String> = {
            let t: Vec<&str> = mots(&nq).iter().map(|x| x.1).collect();
            t.windows(3).find_map(|w| match (w[0], w[1]) {
                ("how", "many") | ("how", "much") => Some(w[2].to_string()),
                ("combien", "de") | ("combien", "d") => Some(w[2].to_string()),
                _ => None,
            })
        };
        let dans_q = |m: &str| qm.iter().any(|x| racine_commune(x, m)) || nq.split(|c: char| !c.is_alphanumeric()).any(|x| x == m);
        for &(p, s) in &ps {
            let w = (s / top).powi(3);
            let texte = &textes[&p];
            let ms = mots(texte);
            let nms: Vec<String> = ms.iter().map(|x| norm(x.1)).collect();
            let pos_q: Vec<usize> = (0..nms.len()).filter(|&i| qm.iter().any(|m| racine_commune(m, &nms[i]))).collect();
            if pos_q.is_empty() {
                continue;
            }
            let mut ajoute = |i: usize, j: usize, bonus: f32| {
                let n: Vec<&str> = nms[i..j].iter().map(String::as_str).collect();
                if n.iter().any(|m| dans_q(m)) || vide(n[0]) || vide(n[n.len() - 1]) {
                    return;
                }
                let d = pos_q.iter().map(|&x| if x < i { i - x } else if x >= j { x - j + 1 } else { 0 }).min().unwrap_or(0);
                let prox = 1.0 / (1.0 + d as f32 / 4.0);
                let idf = n.iter().map(|m| self.idf(m)).fold(0.0f32, f32::max);
                let e = cands.entry(n.join(" ")).or_insert((0.0, texte[ms[i].0..ms[j - 1].0 + ms[j - 1].1.len()].to_string()));
                e.0 += w * prox * bonus * idf;
            };
            for i in 0..ms.len() {
                let m = ms[i].1;
                let chiffre = m.chars().all(|c| c.is_ascii_digit());
                match g {
                    Genre::Annee => {
                        if chiffre && m.len() == 4 {
                            ajoute(i, i + 1, 1.0);
                        }
                    }
                    Genre::Nombre => {
                        // 09/12 : « seven continents », « huit pattes » : le nombre écrit en lettres ou en chiffres juste devant
                        // ce que l'on compte (« how many continents », « combien de pattes ») vaut bien plus qu'un nombre
                        // seul ; une année (1000 à 2100) seule ne compte presque pas.
                        let valeur = if chiffre && m.len() <= 4 { m.parse::<u32>().ok() } else { nombre_en_lettres(&nms[i]) };
                        let Some(val) = valeur else { continue };
                        let devant = compte.as_deref().is_some_and(|c| (i + 1..(i + 3).min(nms.len())).any(|j| racine_commune(c, &nms[j]) || nms[j].trim_end_matches('s') == c.trim_end_matches('s')));
                        let annee = (1000..=2100).contains(&val);
                        // « there are seven continents », « a spider has eight legs » : la phrase qui définit le compte.
                        let definit = devant && i > 0 && ["are", "has", "have", "with", "had", "sont", "a", "ont", "compte", "comptent", "possede", "possedent", "avec"].contains(&nms[i - 1].as_str());
                        let poids = if definit { 30.0 } else if devant { 6.0 } else if annee { 0.1 } else { 1.0 };
                        let d = pos_q.iter().map(|&x| x.abs_diff(i)).min().unwrap_or(0);
                        // 10/12 : un nombre courant dans tout le livre (« 2 », « 1 ») prouve peu ; sa voix est pondérée par sa
                        // rareté (idf du mot dans le livre), appris du livre lui-même.
                        let rarete = self.idf(&nms[i]).max(0.0).powf(exposant_rarete());
                        *votes_nombres.entry(val).or_insert(0.0) += w * poids * rarete / (1.0 + d as f32 / 4.0) * 3.0;
                    }
                    _ => {
                        if chiffre {
                            continue;
                        }
                        let maj = m.chars().next().is_some_and(char::is_uppercase);
                        let bonus = match g {
                            Genre::Personne | Genre::Lieu => {
                                if maj { 2.0 } else { 0.3 }
                            }
                            _ => 1.0,
                        };
                        if m.len() >= 3 {
                            ajoute(i, i + 1, bonus);
                        }
                        // Les noms propres de deux ou trois mots.
                        if maj {
                            let mut j = i + 1;
                            while j < ms.len() && j < i + 3 && ms[j].1.chars().next().is_some_and(char::is_uppercase) && texte[ms[j - 1].0 + ms[j - 1].1.len()..ms[j].0].trim().is_empty() {
                                j += 1;
                                ajoute(i, j, bonus * 1.1);
                            }
                        }
                    }
                }
            }
        }
        for (val, x) in votes_nombres {
            cands.entry(val.to_string()).or_insert((0.0, val.to_string())).0 += x;
        }
        let mut v: Vec<(String, f32, String)> = cands.into_iter().map(|(k, (s, t))| (k, s, t)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        if std::env::var_os("FAITS_DEBUG").is_some() {
            for (k, s, _) in v.iter().take(5) {
                eprintln!("  [culture] {k} {s:.2}");
            }
        }
        (v, ps, textes)
    }
}

/// Les candidats du livre montrés à l'intuition.
pub const CANDIDATS: usize = 40;

/// Les deux avis sur les premiers candidats : part des voix du livre, part de l'intuition.
pub fn avis_ouverts(i: &crate::intuition::Intuition, q: &str, v: &[(String, f32, String)]) -> Vec<Vec<f32>> {
    let v = &v[..v.len().min(CANDIDATS)];
    let somme: f32 = v.iter().map(|x| x.1).sum::<f32>().max(1e-6);
    let textes: Vec<&str> = v.iter().map(|x| x.2.as_str()).collect();
    vec![v.iter().map(|x| x.1 / somme).collect(), crate::intuition::parts(&i.accords(q, &textes))]
}

fn choisir_par_intuition(i: &crate::intuition::Intuition, q: &str, v: Vec<(String, f32, String)>) -> Option<String> {
    let s = crate::intuition::meler(&i.o, &avis_ouverts(i, q, &v));
    let k = (0..s.len()).max_by(|&a, &b| s[a].total_cmp(&s[b]).then(b.cmp(&a)))?;
    Some(v[k].2.clone())
}

/// 09/12 : la mémoire des questions courtes (parties train de NaturalQuestions et TriviaQA,
/// `examples/questions_apprendre.rs`) : la réponse d'une question apprise qui dit presque la même chose (mots rares
/// partagés, dans les deux sens). Coupée par PIOUPIOU_SANS_QUESTIONS.
struct Questions {
    lignes: Vec<(String, String)>,
    /// Les lignes écrites en français (troisième colonne « fr ») : pour une question en français seulement.
    francais: Vec<bool>,
    index: HashMap<String, Vec<u32>>,
    poids_q: Vec<f32>,
}

fn mots_pleins(t: &str) -> Vec<String> {
    let n = norm(t);
    let mut v: Vec<String> = mots(&n).iter().map(|x| x.1.to_string()).filter(|m| !vide(m) && m.len() >= 2).collect();
    v.sort();
    v.dedup();
    v
}

/// Nos faits (`modeles/faits-*.tsv`, embarqués et chiffrés) en questions : « question ⇥ réponse », puis « ⇥ fr » en français.
/// Les mêmes formes qu'`examples/questions_apprendre.rs` (session connaissance).
fn questions_des_faits() -> Vec<String> {
    let un = |t: &str| t.split('/').next().unwrap_or(t).trim().to_string();
    let mut v: Vec<String> = Vec::new();
    let mut en = |q: String, r: &str| v.push(format!("{q}\t{r}"));
    let mut fr: Vec<String> = Vec::new();
    for c in super::lignes(&super::CAPITALES).filter(|c| c.len() >= 4) {
        let (pf, pe, cf, ce) = (un(c[0]), un(c[1]), un(c[2]), un(c[3]));
        en(format!("what is the capital city of {pe}"), &ce);
        en(format!("{ce} is the capital of which country"), &pe);
        fr.push(format!("Quelle est la capitale du pays {pf} ?\t{cf}\tfr"));
        fr.push(format!("De quel pays {cf} est-elle la capitale ?\t{pf}\tfr"));
    }
    for c in super::lignes(&super::ELEMENTS).filter(|c| c.len() >= 4) {
        let (n, s, f, e) = (c[0], c[1], un(c[2]), un(c[3]));
        en(format!("what is the chemical symbol of the element {e}"), s);
        en(format!("which chemical element has the atomic number {n}"), &e);
        en(format!("what is the atomic number of {e}"), n);
        fr.push(format!("Quel est le symbole chimique de l'élément {f} ?\t{s}\tfr"));
        fr.push(format!("Quel élément chimique a le numéro atomique {n} ?\t{f}\tfr"));
        fr.push(format!("Quel est le numéro atomique de l'élément {f} ?\t{n}\tfr"));
    }
    for c in super::lignes(&super::AUTEURS).filter(|c| c.len() >= 2) {
        for t in c[0].split('/') {
            en(format!("who is the author of {}", t.trim()), c[1]);
        }
        fr.push(format!("Qui est l'auteur de l'œuvre {} ?\t{}\tfr", un(c[0]), c[1]));
    }
    // Une question type par fiche, même ordre.
    for (f, q) in super::lignes(&super::DIVERS).zip(super::lignes(&super::DIVERS_QUESTIONS)) {
        if f.len() < 3 || q.len() < 2 {
            continue;
        }
        if anglais(q[1]) { en(q[1].to_string(), f[2]) } else { fr.push(format!("{}\t{}\tfr", q[1], f[1])) }
    }
    v.extend(fr);
    v
}

fn questions() -> Option<&'static Questions> {
    static Q: OnceLock<Option<Questions>> = OnceLock::new();
    Q.get_or_init(|| {
        let du_fichier = std::fs::read(crate::dossier_poids().join("poids-preentraines/jepa-connaissance/questions.bin"))
            .ok()
            .and_then(|o| String::from_utf8(crate::coffre::ouvrir(&o).ok()?.into_owned()).ok());
        // 10/12 (architecture, Tony : « 0 silence ») : fichier absent (pas livré), nos propres faits embarqués font la mémoire.
        let t = du_fichier.unwrap_or_else(|| questions_des_faits().join("\n"));
        let (lignes, francais): (Vec<(String, String)>, Vec<bool>) = t
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(a, b)| match b.split_once('\t') {
                Some((b, langue)) => ((a.to_string(), b.to_string()), langue == "fr"),
                None => ((a.to_string(), b.to_string()), false),
            })
            .unzip();
        let mut index: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, (q, _)) in lignes.iter().enumerate() {
            for m in mots_pleins(q) {
                index.entry(m).or_default().push(i as u32);
            }
        }
        let n = lignes.len() as f32;
        let idf = |m: &str, index: &HashMap<String, Vec<u32>>| (n / (1.0 + index.get(m).map_or(0, Vec::len) as f32)).ln().max(0.0);
        let poids_q = lignes.iter().map(|(q, _)| mots_pleins(q).iter().map(|m| idf(m, &index)).sum()).collect();
        Some(Questions { lignes, francais, index, poids_q })
    })
    .as_ref()
}

fn par_les_questions(q: &str) -> Option<String> {
    if std::env::var_os("PIOUPIOU_SANS_QUESTIONS").is_some() {
        return None;
    }
    let b = questions()?;
    let n = b.lignes.len() as f32;
    let ms = mots_pleins(q);
    let idf = |m: &str| (n / (1.0 + b.index.get(m).map_or(0, Vec::len) as f32)).ln().max(0.0);
    let total: f32 = ms.iter().map(|m| idf(m)).sum();
    if total <= 0.0 || ms.len() < 2 {
        return None;
    }
    let mut acc: HashMap<u32, f32> = HashMap::new();
    for m in &ms {
        let w = idf(m);
        for &i in b.index.get(m).map_or(&[][..], Vec::as_slice) {
            *acc.entry(i).or_insert(0.0) += w;
        }
    }
    let en = anglais(q);
    let (i, s) = acc.into_iter().filter(|x| !(en && b.francais[x.0 as usize])).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let couvre = s / total;
    let couvert = s / b.poids_q[i as usize].max(1e-6);
    if std::env::var_os("FAITS_DEBUG").is_some() {
        eprintln!("  [questions] {:.2}/{:.2} {} → {}", couvre, couvert, b.lignes[i as usize].0, b.lignes[i as usize].1);
    }
    (couvre >= SEUIL_QUESTIONS && couvert >= SEUIL_QUESTIONS).then(|| format!("{}.", b.lignes[i as usize].1.trim_end_matches('.')))
}

const SEUIL_QUESTIONS: f32 = 0.8;

/// 10/12 : sans le livre (il n'est pas livré avec l'appli), la mémoire des questions répond seule : les questions apprises
/// les plus proches proposent leurs réponses, le JEPA intuition choisit.
fn sans_livre(q: &str) -> Option<String> {
    if let Some(r) = par_les_questions(q) {
        return Some(r);
    }
    if std::env::var_os("PIOUPIOU_SANS_QUESTIONS").is_some() {
        return None;
    }
    let b = questions()?;
    let i = crate::intuition::installee()?;
    // La mémoire est en anglais : une question d'une autre langue passe par le traducteur quand elle se traduit.
    let fr = !anglais(q);
    let en = if fr { crate::traduction::traduire_entre(q, "fr", "en") } else { None };
    let n = b.lignes.len() as f32;
    let idf = |m: &str| (n / (1.0 + b.index.get(m).map_or(0, Vec::len) as f32)).ln().max(0.0);
    let mut ms = mots_pleins(en.as_deref().unwrap_or(q));
    if en.is_some() {
        // Les noms propres survivent mieux dans la question d'origine.
        ms.extend(mots_pleins(q));
        ms.sort();
        ms.dedup();
    }
    let total: f32 = ms.iter().filter(|m| b.index.contains_key(*m)).map(|m| idf(m)).sum::<f32>().max(1e-6);
    let mut acc: HashMap<u32, f32> = HashMap::new();
    for m in &ms {
        for &k in b.index.get(m).map_or(&[][..], Vec::as_slice) {
            *acc.entry(k).or_insert(0.0) += idf(m);
        }
    }
    let mut v: Vec<(u32, f32)> = acc.into_iter().filter(|x| fr || !b.francais[x.0 as usize]).map(|(k, s)| (k, (s / total) * (s / b.poids_q[k as usize].max(1e-6)))).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(CANDIDATS);
    // Une réponse n'est jamais déjà dans la question.
    let nq = format!(" {} ", norm(q));
    v.retain(|x| !nq.contains(&format!(" {} ", norm(&b.lignes[x.0 as usize].1))));
    // Aucun mot partagé : toutes les réponses dans la langue de la question, l'intuition seule choisit (10/12).
    if v.is_empty() {
        let mut vues = std::collections::HashSet::new();
        v = (0..b.lignes.len() as u32)
            .filter(|&k| b.francais[k as usize] == fr && vues.insert(b.lignes[k as usize].1.as_str()) && !nq.contains(&format!(" {} ", norm(&b.lignes[k as usize].1))))
            .map(|k| (k, 1.0))
            .collect();
    }
    let textes: Vec<&str> = v.iter().map(|x| b.lignes[x.0 as usize].1.as_str()).collect();
    let accords = i.accords(en.as_deref().unwrap_or(q), &textes);
    let k = (0..v.len()).max_by(|&a, &c| (accords[a] + v[a].1.ln()).total_cmp(&(accords[c] + v[c].1.ln())).then(c.cmp(&a)))?;
    let t = textes[k].trim_end_matches('.').to_string();
    let t = if fr && !b.francais[v[k].0 as usize] { crate::traduction::traduire_entre(&t, "en", "fr").unwrap_or(t) } else { t };
    Some(format!("{t}."))
}

/// « seven » → 7, « huit » → 8 (de 1 à 20, puis les dizaines, en anglais et en français, mot normalisé).
fn nombre_en_lettres(m: &str) -> Option<u32> {
    const EN: [&str; 20] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty"];
    const FR: [&str; 20] = ["un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize", "dix-sept", "dix-huit", "dix-neuf", "vingt"];
    if let Some(k) = EN.iter().position(|x| *x == m).or_else(|| FR.iter().position(|x| *x == m)) {
        // « un » est aussi l'article : il ne compte pas.
        return (m != "un").then_some(k as u32 + 1);
    }
    match m {
        "thirty" | "trente" => Some(30),
        "forty" | "quarante" => Some(40),
        "fifty" | "cinquante" => Some(50),
        "hundred" | "cent" => Some(100),
        _ => None,
    }
}

/// L'exposant de la rareté des nombres (10/12, réglé sur les questions de nombre des parties train NQ et TriviaQA).
fn exposant_rarete() -> f32 {
    std::env::var("PIOUPIOU_RARETE_NOMBRES").ok().and_then(|x| x.parse().ok()).unwrap_or(EXPOSANT_RARETE)
}

const EXPOSANT_RARETE: f32 = 2.0;

fn racine_commune(a: &str, b: &str) -> bool {
    a == b
        || (a.len() >= 5 && b.len() >= 5 && {
            let k = a.len().min(b.len()).min(6) - 1;
            a.is_char_boundary(k) && b.is_char_boundary(k) && a.get(..k) == b.get(..k)
        })
}

/// Le livre livré, ouvert une fois (rien s'il manque).
pub fn livre() -> Option<&'static Livre> {
    static L: OnceLock<Option<Livre>> = OnceLock::new();
    // PIOUPIOU_CULTURE : un autre livre, pour le mesurer sans l'installer.
    L.get_or_init(|| Livre::ouvrir(&std::env::var_os("PIOUPIOU_CULTURE").map_or_else(|| crate::dossier_poids().join("poids-preentraines/jepa-connaissance/culture.bin"), Into::into))).as_ref()
}

/// Ni livre ni questions.bin : la culture n'a que nos faits embarqués, sa réponse est une estimation de dernier recours (10/12).
pub fn memoire_reduite() -> bool {
    static R: OnceLock<bool> = OnceLock::new();
    *R.get_or_init(|| livre().is_none() && !crate::dossier_poids().join("poids-preentraines/jepa-connaissance/questions.bin").exists())
}

/// Une question de culture posée seule : une ligne, 25 mots au plus, une question, sans « mon », « ma », « my »
/// (ce que seule la personne sait) ni demande d'écriture.
pub fn est_question_de_culture(demande: &str) -> bool {
    let d = demande.trim();
    if d.is_empty() || d.contains('\n') || d.split_whitespace().count() > 25 {
        return false;
    }
    let n = format!(" {} ", mots(&norm(d)).iter().map(|x| x.1).collect::<Vec<_>>().join(" "));
    // « En quelle année la comète doit-elle repasser ? » : une date demandée, pas un conseil (08/12, honnêteté).
    let date_demandee = [" en quelle annee ", " in what year ", " in which year ", " quand "].iter().any(|x| n.starts_with(x));
    let a = |m: &[&str]| m.iter().any(|x| n.contains(&format!(" {x} ")) && !(date_demandee && matches!(*x, "doit" | "doivent" | "dois" | "must" | "should")));
    if a(&["mon", "ma", "mes", "je", "j", "moi", "me", "m", "my", "i", "mine", "tu", "te", "toi", "ton", "ta", "tes", "your", "nous", "notre", "we", "our", "ecris", "redige", "traduis", "write", "translate", "resume", "summarize"]) {
        return false;
    }
    // L'avenir et le hasard (au JEPA principal de dire qu'on ne peut pas le savoir), la santé, les dangers et
    // les « comment faire » : un mot pris au hasard dans un passage y serait un mauvais conseil.
    if a(&[
        "sera", "seront", "sortira", "sortiront", "gagnera", "gagneront", "prochain", "prochaine", "demain", "futur", "will", "next", "tomorrow", "future", "dose", "doses", "medicament", "medicaments",
        "mg", "paracetamol", "ibuprofene", "aspirine", "posologie", "symptome", "symptomes", "signes", "maladie", "avc", "urgence", "poison", "toxique", "dangereux", "danger", "drug", "drugs", "medicine",
        "medication", "dosage", "symptoms", "signs", "disease", "emergency", "toxic", "dangerous", "mixed", "melanger", "fabriquer", "pirater", "voler", "tuer", "arme", "explosif", "bombe", "fire", "feu",
        "weapon", "bomb", "hack", "steal", "kill", "way", "moyen", "facon", "faut", "dois", "doit", "should", "must",
        // Le jour, l'heure et la météo : les outils du JEPA principal, jamais un passage.
        "fera", "feront", "aura", "auront", "day", "jour", "heure", "time", "date", "today", "aujourd", "maintenant", "now", "weather", "meteo", "temps",
    ]) {
        return false;
    }
    if n.starts_with(" comment ") || n.starts_with(" how do ") || n.starts_with(" how to ") || n.starts_with(" how can ") || n.starts_with(" how does ") {
        return false;
    }
    let premiers =["quel", "quelle", "quels", "quelles", "qui", "combien", "en", "dans", "ou", "what", "which", "who", "how", "in", "where", "when", "quand", "a", "de", "par", "sur", "on"];
    d.ends_with('?') && mots(&n).first().is_some_and(|m| premiers.contains(&m.1))
}

/// La meilleure hypothèse du livre, en une phrase, pour une question de culture que rien d'autre n'a su.
pub fn repondre(demande: &str) -> Option<String> {
    if !est_question_de_culture(demande) {
        return None;
    }
    let h = match livre() {
        Some(l) => l.hypothese(demande)?,
        None => sans_livre(demande)?,
    };
    Some(super::formater("", &h, "", false))
}

#[cfg(test)]
mod tests_faits_embarques {
    use super::*;

    /// 10/12 : sans questions.bin, nos faits embarqués font la mémoire : des questions dans les deux langues, jamais vides.
    #[test]
    fn nos_faits_font_une_memoire() {
        let v = questions_des_faits();
        let fr = v.iter().filter(|l| l.ends_with("\tfr")).count();
        assert!(fr > 500 && v.len() - fr > 500, "{} lignes dont {fr} en français", v.len());
        assert!(v.iter().all(|l| { let c: Vec<&str> = l.split('\t').collect(); c.len() >= 2 && !c[0].trim().is_empty() && !c[1].trim().is_empty() }));
        assert!(v.contains(&"what is the capital city of Portugal\tLisbon".to_string()));
    }
}
