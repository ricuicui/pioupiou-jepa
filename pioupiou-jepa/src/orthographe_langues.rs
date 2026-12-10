// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le correcteur d'orthographe pour l'italien, l'espagnol et l'allemand (10/12).
//! - La table de comptes de la langue (`orthographe::Table`) donne les mots proches du mot écrit : un accent, une
//!   lettre, deux lettres, une apostrophe oubliée.
//! - Un JEPA mot caché commun aux trois langues (appris sans étiquettes, même noyau que `mot_cache`) lit la phrase sans
//!   le mot et note chaque candidat.
//! - Aucune liste de mots ni seuil écrits à la main pour corriger : les réglages sont cherchés par la boucle autonome
//!   (proposer, vérifier, réapprendre, mesurer, garder ou annuler) et livrés avec les poids.
//! Cap de Tony : 0 silence, la meilleure correction. Sans les poids du JEPA, la table seule décide.

use super::{FIN, Jeton, Table, jetons};
use crate::mot_cache::{H, Modele, fnv};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Langue {
    It,
    Es,
    De,
}

pub const LANGUES: [Langue; 3] = [Langue::It, Langue::Es, Langue::De];

impl Langue {
    pub fn depuis(code: &str) -> Option<Langue> {
        match code {
            "it" => Some(Langue::It),
            "es" => Some(Langue::Es),
            "de" => Some(Langue::De),
            _ => None,
        }
    }
    pub fn code(self) -> &'static str {
        ["it", "es", "de"][self as usize]
    }
    /// L'alphabet de la langue.
    fn lettres(self) -> &'static str {
        match self {
            Langue::It => "abcdefghijklmnopqrstuvwxyzàèéìíòóù",
            Langue::Es => "abcdefghijklmnopqrstuvwxyzáéíóúüñ",
            Langue::De => "abcdefghijklmnopqrstuvwxyzäöüß",
        }
    }
}

/// Le mot sans accents (et « ß » écrit « ss »).
pub fn nu(m: &str) -> String {
    let mut s = String::with_capacity(m.len());
    for c in m.chars() {
        match c {
            'à' | 'á' | 'â' | 'ä' => s.push('a'),
            'è' | 'é' | 'ê' | 'ë' => s.push('e'),
            'ì' | 'í' | 'î' | 'ï' => s.push('i'),
            'ò' | 'ó' | 'ô' | 'ö' => s.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => s.push('u'),
            'ñ' => s.push('n'),
            'ç' => s.push('c'),
            'ß' => s.push_str("ss"),
            x => s.push(x),
        }
    }
    s
}

/// Les jetons d'une langue : ceux du français, et chaque élision italienne (« dell'anno ») coupée après l'apostrophe.
pub fn jetons_de(texte: &str, l: Langue) -> Vec<Jeton> {
    let js = jetons(texte);
    if l != Langue::It {
        return js;
    }
    let mut r = Vec::with_capacity(js.len());
    for j in js {
        let mut debut = j.debut;
        let mut forme = j.forme.as_str();
        if j.mot {
            while let Some(p) = forme.find('\'').filter(|p| p + 1 < forme.len()) {
                let Some((k, a)) = texte[debut..j.fin].char_indices().find(|(_, c)| matches!(c, '\'' | '’')) else { break };
                let fin = debut + k + a.len_utf8();
                r.push(Jeton { debut, fin, forme: forme[..=p].to_string(), mot: true });
                debut = fin;
                forme = &forme[p + 1..];
            }
        }
        r.push(Jeton { debut, fin: j.fin, forme: forme.to_string(), mot: j.mot });
    }
    r
}

/// Les réglages appris d'une langue, dans l'ordre du fichier de poids.
/// Mot inconnu. 0 à 3 : coût d'un accent, d'une lettre, de deux lettres, d'une apostrophe ; 4 : poids du JEPA ;
/// 5 : poids de la fréquence ; 6 à 8 : gain demandé (sans majuscule, en tête de phrase, au milieu).
/// Mot connu. 9 et 10 : gain demandé, fixe et par unité de logarithme de sa fréquence ; 11 : rabais d'un mot rare ;
/// 12 et 13 : coût d'un accent, d'une lettre ; 14 : poids du JEPA ; 15 : poids de la fréquence ; 16 : coût quand seule
/// la dernière lettre change ; 17 : gain demandé en plus avec une majuscule.
pub const N_REGLAGES: usize = 18;
pub type Reglages = [f32; N_REGLAGES];
/// Départ de la boucle : coûts croissants avec la distance, JEPA muet.
pub const DEPART: Reglages = [0.3, 2.0, 8.0, 2.0, 0.0, 0.1, -30.0, -30.0, 0.0, 5.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.1, 0.0, 0.0];

/// Un mot possible à une place.
#[derive(Clone, Debug)]
pub struct Candidat {
    pub mot: String,
    /// 0 accent, 1 une lettre, 2 deux lettres, 3 apostrophe oubliée.
    pub sorte: usize,
    /// Seule la dernière lettre change (une autre forme du même mot, souvent).
    pub fin: bool,
    pub paires: f32,
    pub jepa: f32,
    pub ln: f32,
}

/// Ce qui est lu à une place : le mot écrit et ses candidats.
#[derive(Clone, Debug)]
pub struct Lecture {
    pub i: usize,
    /// 0 sans majuscule, 1 en tête de phrase, 2 au milieu.
    pub majuscule: usize,
    pub inconnu: bool,
    pub ecrit: Candidat,
    pub candidats: Vec<Candidat>,
}

impl Lecture {
    /// Le candidat qui gagne assez, et de combien il dépasse le gain demandé.
    pub fn choix(&self, r: &Reglages) -> Option<(f32, &Candidat)> {
        let e = &self.ecrit;
        let note = |c: &Candidat| match self.inconnu {
            true => c.paires + r[4] * c.jepa + r[5] * c.ln - r[c.sorte],
            false => c.paires + r[14] * c.jepa + r[15] * c.ln - if c.sorte == 0 { r[12] } else { r[13] } - if c.fin { r[16] } else { 0.0 },
        };
        let (base, seuil) = match self.inconnu {
            true => (e.paires, r[6 + self.majuscule]),
            false => (e.paires + r[14] * e.jepa + r[15] * e.ln, r[9] + r[10] * e.ln - r[11] * (6.0 - e.ln).max(0.0) + if self.majuscule > 0 { r[17] } else { 0.0 }),
        };
        let (n, c) = self.candidats.iter().map(|c| (note(c), c)).max_by(|a, b| a.0.total_cmp(&b.0))?;
        (n - base >= seuil).then_some((n - base - seuil, c))
    }
}

/// Deux mots qui ne diffèrent que par leur dernière lettre, ajoutée, retirée ou changée.
fn meme_debut(a: &str, b: &str) -> bool {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let n = x.len().max(y.len()) - 1;
    n > 0 && x.len().min(y.len()) >= n && x[..n] == y[..n]
}

/// Les lignes d'un mot pour le JEPA : lui-même, ses fins (1 à 4 lettres), ses débuts (3 et 5), propres à la langue.
pub fn traits(m: &str, l: Langue) -> Vec<u32> {
    let c: Vec<char> = m.chars().collect();
    let k = l.code();
    let case = |s: String| {
        let h = fnv(s.as_bytes());
        ((h ^ (h >> 29)) & (H as u64 - 1)) as u32
    };
    let mut v = vec![case(format!("{k}:{m}"))];
    if c.first().is_some_and(|x| x.is_alphabetic()) {
        for n in 1..=4 {
            if c.len() > n {
                v.push(case(format!("{k}f:{}", c[c.len() - n..].iter().collect::<String>())));
            }
        }
        for n in [3, 5] {
            if c.len() > n {
                v.push(case(format!("{k}d:{}", c[..n].iter().collect::<String>())));
            }
        }
    }
    v
}

/// Compte à partir duquel un mot est connu, et à partir duquel le JEPA l'a appris.
pub const CONNU: u32 = 3;
pub const APPRIS: u32 = 5;
/// Un mot déjà connu n'est remplacé que par un mot vu au moins autant.
pub const COURANT: u32 = 30;
/// Candidats lus par le JEPA à chaque place, les meilleurs d'après la table.
const LUS: usize = 24;

pub struct Correcteur {
    pub langue: Langue,
    pub t: Table,
    /// Les mots connus rangés par leur forme sans accents.
    nus: HashMap<String, Vec<u32>>,
    /// Les débuts à apostrophe de la langue (« l' », « dell' »), lus dans la table.
    elisions: Vec<String>,
    /// Fréquence apprise par le JEPA de chaque mot appris.
    pub biais: HashMap<String, f32>,
    pub reglages: Reglages,
}

impl Correcteur {
    pub fn nouveau(langue: Langue, t: Table) -> Correcteur {
        let mut nus: HashMap<String, Vec<u32>> = HashMap::new();
        let mut elisions = Vec::new();
        for i in 0..t.nombre() {
            let (m, c) = t.mot(i);
            if c >= CONNU {
                nus.entry(nu(m)).or_default().push(i as u32);
            }
            if c >= 1000 && m.ends_with('\'') {
                elisions.push(m.to_string());
            }
        }
        Correcteur { langue, t, nus, elisions, biais: HashMap::new(), reglages: DEPART }
    }

    /// Les mots que le JEPA a appris, dans l'ordre de la table (celui des fréquences du fichier de poids).
    pub fn appris(&self) -> impl Iterator<Item = &str> {
        (0..self.t.nombre()).map(|i| self.t.mot(i)).filter(|x| x.1 >= APPRIS).map(|x| x.0)
    }

    /// Les mots à une modification près (ajout, retrait, remplacement, inversion).
    fn a_une(&self, c: &[char], mut f: impl FnMut(&[char])) {
        let l: Vec<char> = self.langue.lettres().chars().collect();
        let mut s: Vec<char> = Vec::with_capacity(c.len() + 1);
        for i in 0..=c.len() {
            s.clear();
            s.extend(&c[..i]);
            s.push(' ');
            s.extend(&c[i..]);
            for &x in &l {
                s[i] = x;
                f(&s);
            }
            if i < c.len() {
                s.clear();
                s.extend(c);
                for &x in &l {
                    if x != c[i] {
                        s[i] = x;
                        f(&s);
                    }
                }
                s[i] = c[i];
                if i + 1 < c.len() && c[i] != c[i + 1] {
                    s.swap(i, i + 1);
                    f(&s);
                    s.swap(i, i + 1);
                }
                s.remove(i);
                f(&s);
            }
        }
    }

    /// Les mots proches d'un mot, vus au moins `min` fois, avec leur sorte ; deux lettres seulement si `deux`.
    pub fn proches(&self, m: &str, min: u32, deux: bool) -> Vec<(String, usize)> {
        let c: Vec<char> = m.chars().collect();
        let n = nu(m);
        let mut v: HashMap<String, usize> = HashMap::new();
        let mut tampon = String::new();
        let mut essayer = |s: &[char], sorte: usize, min: u32| {
            tampon.clear();
            tampon.extend(s);
            if tampon != m && self.t.compte(&tampon) >= min {
                let sorte = if nu(&tampon) == n { 0 } else { sorte };
                v.entry(tampon.clone()).and_modify(|x| *x = sorte.min(*x)).or_insert(sorte);
            }
        };
        self.a_une(&c, |s| essayer(s, 1, min));
        if deux && (4..=14).contains(&c.len()) {
            self.a_une(&c, |s| {
                let s = s.to_vec();
                self.a_une(&s, |s| essayer(s, 2, min.max(20)));
            });
        }
        for &i in self.nus.get(&n).into_iter().flatten() {
            let (x, k) = self.t.mot(i as usize);
            if x != m && k >= min {
                v.insert(x.to_string(), 0);
            }
        }
        // Une apostrophe oubliée : un début à apostrophe de la langue, puis un mot connu, accent compris.
        for e in &self.elisions {
            if let Some(r) = m.strip_prefix(&e[..e.len() - 1]).filter(|r| !r.is_empty()) {
                for &i in self.nus.get(&nu(r)).into_iter().flatten() {
                    let (x, k) = self.t.mot(i as usize);
                    if k >= COURANT && !x.contains('\'') && x.starts_with(char::is_alphabetic) {
                        v.insert(format!("{e}{x}"), 3);
                    }
                }
            }
        }
        let mut v: Vec<(String, usize)> = v.into_iter().collect();
        v.sort();
        v
    }

    fn suite(&self, avant: &str, m: &str, apres: &str) -> f32 {
        // « l'amico » se lit en deux mots.
        if let Some(p) = m.find('\'').filter(|p| p + 1 < m.len()) {
            let (a, b) = m.split_at(p + 1);
            return (self.t.log_suite(avant, a) + self.t.log_suite(a, b) + self.t.log_suite(b, apres)) as f32;
        }
        (self.t.log_suite(avant, m) + self.t.log_suite(m, apres)) as f32
    }

    /// Les 6 mots d'avant et les 6 d'après, jusqu'aux fins de phrase.
    fn contexte(&self, f: &[String], i: usize) -> [Vec<u32>; 12] {
        let mut c: [Vec<u32>; 12] = Default::default();
        let lignes = |m: &str| if self.t.compte(m) >= APPRIS { traits(m, self.langue) } else { traits("<?>", self.langue) };
        for k in 1..=6 {
            let m = if i >= k { f[i - k].as_str() } else { FIN };
            c[6 - k] = lignes(m);
            if m == FIN {
                break;
            }
        }
        for k in 1..=6 {
            let m = f.get(i + k).map_or(FIN, |x| x.as_str());
            c[5 + k] = lignes(m);
            if m == FIN {
                break;
            }
        }
        c
    }

    /// Les places que le correcteur peut toucher : pas les sigles, les liens, ni les noms propres (hors allemand, où
    /// tous les noms prennent une majuscule).
    pub fn touchables(&self, texte: &str, js: &[Jeton]) -> Vec<Option<usize>> {
        (0..js.len())
            .map(|i| {
                let j = &js[i];
                let ecrit = &texte[j.debut..j.fin];
                let majuscule = ecrit.starts_with(char::is_uppercase);
                let m = if !majuscule { 0 } else if i == 0 || js[i - 1].forme == FIN { 1 } else { 2 };
                let sigle = ecrit.chars().skip(1).any(char::is_uppercase);
                let lien = texte[..j.debut].ends_with(['@', '/', '.', '_']) || texte[j.fin..].starts_with(['@', '/', '_']);
                (j.mot && !sigle && !lien && (m != 2 || self.langue == Langue::De)).then_some(m)
            })
            .collect()
    }

    /// Toutes les places lues d'une phrase.
    pub fn lire(&self, formes: &[String], touchables: &[Option<usize>], jepa: Option<&Modele>, memoire: &mut HashMap<String, Vec<(String, usize)>>) -> Vec<Lecture> {
        let mut r = Vec::new();
        for i in 0..formes.len() {
            let Some(majuscule) = touchables[i] else { continue };
            let m = formes[i].as_str();
            let n = self.t.compte(m);
            let inconnu = n < CONNU;
            if inconnu && m.chars().count() < 2 {
                continue;
            }
            let proches = memoire.entry(m.to_string()).or_insert_with(|| self.proches(m, if inconnu { APPRIS } else { COURANT }, inconnu));
            if proches.is_empty() {
                continue;
            }
            let avant = if i == 0 { FIN } else { formes[i - 1].as_str() };
            let apres = formes.get(i + 1).map_or(FIN, |x| x.as_str());
            let frequence = |m: &str| (self.t.compte(m.rsplit('\'').next().filter(|x| !x.is_empty()).unwrap_or(m)).max(1) as f32).ln();
            let mut candidats: Vec<Candidat> = proches.iter().map(|(c, s)| Candidat { paires: self.suite(avant, c, apres), jepa: 0.0, ln: frequence(c), fin: meme_debut(m, c), mot: c.clone(), sorte: *s }).collect();
            candidats.sort_by(|a, b| (b.paires - DEPART[b.sorte]).total_cmp(&(a.paires - DEPART[a.sorte])).then_with(|| a.mot.cmp(&b.mot)));
            candidats.truncate(LUS);
            let mut ecrit = Candidat { mot: m.to_string(), sorte: 0, fin: false, paires: self.suite(avant, if inconnu { "\u{1}" } else { m }, apres), jepa: 0.0, ln: frequence(m) };
            if let Some(j) = jepa {
                let p = j.predire(&self.contexte(formes, i));
                // Un mot à apostrophe est noté par le mot qui la suit.
                let note = |m: &str| {
                    let m = m.rsplit('\'').next().filter(|x| !x.is_empty()).unwrap_or(m);
                    j.accord(&p, &traits(m, self.langue)) + self.biais.get(m).copied().unwrap_or(0.0)
                };
                candidats.iter_mut().for_each(|c| c.jepa = note(&c.mot));
                if !inconnu {
                    ecrit.jepa = note(m);
                }
            }
            r.push(Lecture { i, majuscule, inconnu, ecrit, candidats });
        }
        r
    }

    /// Les corrections du texte : (début, fin, mot juste). À chaque tour la plus sûre, les mots inconnus d'abord.
    pub fn corrections(&self, texte: &str, jepa: Option<&Modele>) -> Vec<(usize, usize, String)> {
        let js = jetons_de(texte, self.langue);
        let mut formes: Vec<String> = js.iter().map(|j| j.forme.clone()).collect();
        let mut touchables = self.touchables(texte, &js);
        let mut memoire = HashMap::new();
        let mut r: Vec<(usize, usize, String)> = Vec::new();
        // Un texte long reste rapide : au plus 40 corrections, relues à chaque fois seulement autour du mot changé.
        let mut lectures = self.lire(&formes, &touchables, jepa, &mut memoire);
        for _ in 0..40 {
            let Some((_, _, i, mot)) = lectures.iter().filter_map(|l| l.choix(&self.reglages).map(|(g, c)| (l.inconnu, g, l.i, c.mot.clone()))).max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))) else { break };
            r.push((js[i].debut, js[i].fin, mot.clone()));
            formes[i] = mot;
            touchables[i] = None;
            let pres: Vec<Option<usize>> = touchables.iter().enumerate().map(|(k, t)| t.filter(|_| k.abs_diff(i) <= 6)).collect();
            lectures.retain(|l| l.i.abs_diff(i) > 6);
            lectures.extend(self.lire(&formes, &pres, jepa, &mut memoire));
        }
        r.sort();
        r
    }

    /// Le texte au mieux corrigé (jamais de silence : tel quel s'il n'y voit pas de faute).
    pub fn corriger_au_mieux(&self, texte: &str, jepa: Option<&Modele>) -> String {
        let mut r = String::with_capacity(texte.len() + 8);
        let mut p = 0;
        for (d, f, juste) in self.corrections(texte, jepa) {
            r.push_str(&texte[p..d]);
            if texte[d..f].starts_with(char::is_uppercase) {
                let mut c = juste.chars();
                if let Some(x) = c.next() {
                    r.extend(x.to_uppercase());
                    r.push_str(c.as_str());
                }
            } else {
                r.push_str(&juste);
            }
            p = f;
        }
        r.push_str(&texte[p..]);
        r
    }
}

/// Le JEPA mot caché des trois langues, avec les réglages et les fréquences apprises de chacune.
pub struct Poids {
    pub(crate) jepa: Modele,
    langues: [(Reglages, Vec<f32>); 3],
}

impl Poids {
    /// `POLG1`, les deux tables et la partie dense du JEPA, puis par langue : réglages, nombre de mots, fréquences.
    pub fn depuis_octets(o: &[u8]) -> Option<Poids> {
        let clair = crate::coffre::ouvrir(o).ok()?;
        let (jepa, mut o) = Modele::coeur(clair.strip_prefix(b"POLG1")?)?;
        let mut lire = |n: usize| -> Option<Vec<f32>> {
            let (a, b) = (o.get(..4 * n)?, o.get(4 * n..)?);
            o = b;
            Some(a.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
        };
        let mut une = || {
            let r: Reglages = lire(N_REGLAGES)?.try_into().ok()?;
            let n = lire(1)?[0].to_bits() as usize;
            Some((r, lire(n)?))
        };
        Some(Poids { langues: [une()?, une()?, une()?], jepa })
    }

    /// Donne à un correcteur ses réglages et ses fréquences ; faux si la table n'est pas celle de l'apprentissage.
    pub fn regler(&self, c: &mut Correcteur) -> bool {
        let (r, b) = &self.langues[c.langue as usize];
        let mots: Vec<String> = c.appris().map(str::to_string).collect();
        if mots.len() != b.len() {
            return false;
        }
        c.biais = mots.into_iter().zip(b.iter().copied()).collect();
        c.reglages = *r;
        true
    }
}

fn dossier() -> std::path::PathBuf {
    crate::dossier_poids().join("poids-preentraines/orthographe")
}

pub fn poids() -> Option<&'static Poids> {
    static P: OnceLock<Option<Poids>> = OnceLock::new();
    P.get_or_init(|| Poids::depuis_octets(&std::fs::read(dossier().join("langues.bin")).ok()?)).as_ref()
}

/// Le correcteur d'une langue, ses comptes lus une fois dans `poids-preentraines/orthographe/{it,es,de}.bin`
/// (chiffrés) ; `None` si un fichier manque ou ne va pas avec les autres.
pub fn correcteur(l: Langue) -> Option<&'static Correcteur> {
    static C: [OnceLock<Option<Correcteur>>; 3] = [const { OnceLock::new() }; 3];
    C[l as usize]
        .get_or_init(|| {
            let mut c = Correcteur::nouveau(l, Table::depuis_octets(&std::fs::read(dossier().join(format!("{}.bin", l.code()))).ok()?)?);
            poids()?.regler(&mut c).then_some(c)
        })
        .as_ref()
}

/// Le texte au mieux corrigé dans cette langue (« it », « es », « de ») ; `None` si ses poids ne sont pas là.
pub fn corriger_en(code: &str, texte: &str) -> Option<String> {
    Some(correcteur(Langue::depuis(code)?)?.corriger_au_mieux(texte, Some(&poids()?.jepa)))
}

/// La langue d'un texte quand c'est l'italien, l'espagnol ou l'allemand ; `None` pour le français, l'anglais ou un texte
/// trop court pour le dire. Aucune liste de mots : la langue dont la table rend les mots du texte les plus probables.
pub fn langue_du_texte(texte: &str) -> Option<Langue> {
    let mots: Vec<String> = jetons_de(texte, Langue::It).into_iter().filter(|j| j.mot).map(|j| j.forme).collect();
    if mots.len() < 3 {
        return None;
    }
    // Presque tous les mots sont français, ou anglais : pas besoin de lire les trois autres tables.
    let tables = [super::table(false)?, super::table(true)?];
    if tables.iter().any(|t| mots.iter().filter(|m| t.compte(m) >= 50).count() * 10 >= mots.len() * 9) {
        return None;
    }
    let proba = |t: &Table| mots.iter().map(|m| ((t.compte(m) as f64 + 0.1) / t.total).ln()).sum::<f64>();
    let (p, l) = LANGUES.into_iter().filter_map(|l| Some((proba(&correcteur(l)?.t), l))).max_by(|a, b| a.0.total_cmp(&b.0))?;
    tables.iter().all(|t| p > proba(t) + 2.0).then_some(l)
}

/// Le texte au mieux corrigé s'il est en italien, espagnol ou allemand (et la table livrée) ;
/// `None` sinon : le correcteur français ou anglais s'en charge.
pub fn corriger_si_autre_langue(texte: &str) -> Option<String> {
    let l = langue_du_texte(texte)?;
    Some(correcteur(l)?.corriger_au_mieux(texte, Some(&poids()?.jepa)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnait_la_langue() {
        assert_eq!(langue_du_texte("Questa è la casa di mio fratello e della sua famiglia."), Some(Langue::It));
        assert_eq!(langue_du_texte("El perro de mi vecino está en el jardín con los niños."), Some(Langue::Es));
        assert_eq!(langue_du_texte("Ich habe heute keine Zeit, weil ich mit der Arbeit nicht fertig bin."), Some(Langue::De));
        assert_eq!(langue_du_texte("Je suis allé à la plage avec mes amis et nous avons mangé des glaces."), None);
        assert_eq!(langue_du_texte("The children were playing in the garden when it started to rain."), None);
        assert_eq!(langue_du_texte("Ma sœur à mangé une pomme."), None);
        assert_eq!(langue_du_texte("We was late."), None);
    }

    /// Mes propres phrases (aucun banc) : faute de frappe, mot mal écrit, et rien à changer.
    #[test]
    fn corrige_les_trois_langues() {
        if poids().is_none() {
            return;
        }
        for (l, faux, juste) in [
            ("it", "Domani andiamo al mare con i nostri amicci.", "Domani andiamo al mare con i nostri amici."),
            ("es", "Mi hermana trabaja en un ospital muy grande.", "Mi hermana trabaja en un hospital muy grande."),
            ("de", "Meine Mutter kocht heute Abend eine Supe mit Kartofeln.", "Meine Mutter kocht heute Abend eine Suppe mit Kartoffeln."),
            ("it", "Domani andiamo al mare con i nostri amici.", "Domani andiamo al mare con i nostri amici."),
        ] {
            assert_eq!(corriger_en(l, faux).as_deref(), Some(juste));
            assert_eq!(corriger_si_autre_langue(faux).as_deref(), Some(juste));
        }
    }

    #[test]
    fn sans_accent_ni_eszett() {
        assert_eq!(nu("perché"), "perche");
        assert_eq!(nu("straße"), "strasse");
        assert_eq!(nu("niño"), "nino");
    }
}
