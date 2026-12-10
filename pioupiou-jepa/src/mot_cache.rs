// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! JEPA mot caché (01/12, accord de Tony : « oui on instal ») : un mot inconnu est-il une faute, et laquelle ?
//!
//! - Appris sans étiquettes, sur des textes justes : on cache un mot, un prédicteur lit les 6 mots d'avant et les 6
//!   d'après, dans l'ordre, et prédit le sens du mot caché, pris dans l'espace d'un encodeur de mots cible (moyenne
//!   glissante). Pas de transformeur, et l'encodeur de phrases installé n'est pas touché.
//! - Un détecteur (petit réseau) sépare un mot rare (retiré du vocabulaire exprès) d'un mot courant abîmé.
//! - Il n'AJOUTE que des corrections, sur les mots inconnus que le correcteur (`orthographe.rs`) a laissés ; il ne
//!   retire rien et ne touche à aucun mot connu. S'il n'est pas sûr, il se tait.
//! - Sans son fichier de poids, ou débranché (`brancher(false)`, `PIOUPIOU_SANS_MOT_CACHE`), tout est comme avant.
//!
//! Apprentissage, mesures, règles : outils/mot-cache, essais/mot-cache-neuf et la note « auto-supervise.md ».
//! Contrôle n° 2 (10 000 phrases par langue, jamais vues) : réparées fr 43,3 → 60,0 %, en 24,1 → 35,3 % ; mauvaises
//! 393 → 408 et 142 → 135 ; phrases justes touchées 143 → 148 et 76 → 77 (règle « aucun dégât de plus » non tenue :
//! accepté par Tony).

use crate::assistant::orthographe::{Correction, FIN, Jeton, Table, jetons, sans_accent};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) const H: usize = 1 << 17;
const D: usize = 96;
const C: usize = 384;
const PLACES: usize = 8;
const U: usize = PLACES * D;
const O_B1: usize = C * U;
const O_W2: usize = O_B1 + C;
const O_B2: usize = O_W2 + D * C;
const O_WT: usize = O_B2 + D;
const N_DENSE: usize = O_WT + D * D;
const TAU: f32 = 0.1;
/// Place de chaque voisin (−6 … −1, +1 … +6).
const PLACE: [usize; 12] = [6, 6, 6, 0, 1, 2, 3, 4, 5, 7, 7, 7];

// Le détecteur.
const N: usize = 30;
const CD: usize = 32;
const HL: usize = 1 << 15;
const O_B: usize = CD * N;
const O_V: usize = O_B + CD;
const O_L: usize = O_V + CD + 1;
const N_DET: usize = O_L + HL;

/// Seuils figés le 01/12 : probabilité que ce soit une faute (fr, en), écart avec le deuxième remplaçant.
const FAUTE: [f32; 2] = [0.8, 0.997];
const ECART: f32 = 1.0;
const COMPTE_MIN: u32 = 30;
/// Compte à partir duquel un mot est dans le vocabulaire appris.
const COMPTE_VOC: u32 = 5;

static DEBRANCHE: AtomicBool = AtomicBool::new(false);
pub fn brancher(oui: bool) {
    DEBRANCHE.store(!oui, Ordering::Relaxed);
}

pub(crate) fn fnv(s: &[u8]) -> u64 {
    s.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Les lignes d'un mot : lui-même, ses fins (1 à 4 lettres), ses débuts (3 et 5).
fn traits_mot(m: &str, en: bool) -> Vec<u32> {
    let c: Vec<char> = m.chars().collect();
    let case = |s: String| {
        let h = fnv(s.as_bytes());
        ((h ^ (h >> 29)) & (H as u64 - 1)) as u32
    };
    let mut v = vec![case(format!("{}{m}", if en { "E:" } else { "F:" }))];
    if c.first().is_some_and(|x| x.is_alphabetic()) {
        for n in 1..=4 {
            if c.len() > n {
                v.push(case(format!("f:{}", c[c.len() - n..].iter().collect::<String>())));
            }
        }
        for n in [3, 5] {
            if c.len() > n {
                v.push(case(format!("d:{}", c[..n].iter().collect::<String>())));
            }
        }
    }
    v
}

/// Une table réduite : une échelle et 96 octets signés par ligne.
pub(crate) struct Reduite {
    echelles: Vec<f32>,
    lignes: Vec<i8>,
}
impl Reduite {
    fn lire(o: &[u8]) -> Self {
        let mut r = Reduite { echelles: Vec::with_capacity(H), lignes: Vec::with_capacity(H * D) };
        for l in o.chunks_exact(4 + D) {
            r.echelles.push(f32::from_le_bytes([l[0], l[1], l[2], l[3]]));
            r.lignes.extend(l[4..].iter().map(|&x| x as i8));
        }
        r
    }
    fn ajouter(&self, lignes: &[u32], poids: f32, y: &mut [f32]) {
        let s = poids / (lignes.len().max(1) as f32).sqrt();
        for &r in lignes {
            let r = r as usize;
            let a = s * self.echelles[r];
            for (y, x) in y.iter_mut().zip(&self.lignes[r * D..(r + 1) * D]) {
                *y += a * *x as f32;
            }
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0f32; 8];
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let r: f32 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum();
    for (x, y) in ca.zip(cb) {
        for k in 0..8 {
            s[k] += x[k] * y[k];
        }
    }
    r + s.iter().sum::<f32>()
}

pub(crate) struct Modele {
    mots: Reduite,
    cible: Reduite,
    dense: Vec<f32>,
    /// Fréquence apprise des mots du vocabulaire, français puis anglais.
    biais: [Vec<f32>; 2],
    detecteurs: [Vec<f32>; 2],
}

impl Modele {
    /// Le cœur seul (deux tables de lignes, la partie dense), sans fréquences ni détecteurs : le JEPA mot caché de
    /// `orthographe_langues`. Rend aussi ce qui suit dans le fichier.
    pub(crate) fn coeur(o: &[u8]) -> Option<(Modele, &[u8])> {
        let t = H * (4 + D);
        let (tables, reste) = (o.get(..2 * t)?, o.get(2 * t..)?);
        let dense = reste.get(..4 * N_DENSE)?.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let m = Modele { mots: Reduite::lire(&tables[..t]), cible: Reduite::lire(&tables[t..]), dense, biais: Default::default(), detecteurs: Default::default() };
        Some((m, &reste[4 * N_DENSE..]))
    }

    fn depuis_octets(o: &[u8]) -> Option<Modele> {
        let clair = crate::coffre::ouvrir(o).ok()?;
        let o: &[u8] = &clair;
        if o.get(..5)? != b"PMOT1" {
            return None;
        }
        let u = |p: usize| Some(u32::from_le_bytes(o.get(p..p + 4)?.try_into().ok()?) as usize);
        let (n_fr, n_en) = (u(5)?, u(9)?);
        let t = H * (4 + D);
        let n_f32 = N_DENSE + 2 + n_fr + n_en + 2 * N_DET;
        if o.len() != 13 + 2 * t + 4 * n_f32 {
            return None;
        }
        let f: Vec<f32> = o[13 + 2 * t..].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let b = N_DENSE + 2;
        let d = b + n_fr + n_en;
        Some(Modele {
            mots: Reduite::lire(&o[13..13 + t]),
            cible: Reduite::lire(&o[13 + t..13 + 2 * t]),
            dense: f[..N_DENSE].to_vec(),
            biais: [f[b..b + n_fr].to_vec(), f[b + n_fr..d].to_vec()],
            detecteurs: [f[d..d + N_DET].to_vec(), f[d + N_DET..].to_vec()],
        })
    }

    /// Le sens prédit du mot caché (longueur 1). `ctx` : les lignes de chaque voisin (vide : rien).
    pub(crate) fn predire(&self, ctx: &[Vec<u32>; 12]) -> Vec<f32> {
        let mut u = vec![0f32; U];
        for (k, l) in ctx.iter().enumerate() {
            if !l.is_empty() {
                let pl = PLACE[k];
                self.mots.ajouter(l, if pl >= 6 { 0.577 } else { 1.0 }, &mut u[pl * D..(pl + 1) * D]);
            }
        }
        let h: Vec<f32> = (0..C).map(|i| (dot(&self.dense[i * U..(i + 1) * U], &u) + self.dense[O_B1 + i]).tanh()).collect();
        let mut p: Vec<f32> = (0..D).map(|i| dot(&self.dense[O_W2 + i * C..O_W2 + (i + 1) * C], &h) + self.dense[O_B2 + i]).collect();
        let n = dot(&p, &p).sqrt().max(1e-6);
        p.iter_mut().for_each(|x| *x /= n);
        p
    }

    /// Accord entre le sens prédit et un mot (par ses lignes), sans sa fréquence.
    pub(crate) fn accord(&self, p: &[f32], lignes: &[u32]) -> f32 {
        let mut brut = vec![0f32; D];
        self.cible.ajouter(lignes, 1.0, &mut brut);
        let t: Vec<f32> = (0..D).map(|i| dot(&self.dense[O_WT + i * D..O_WT + (i + 1) * D], &brut)).collect();
        dot(p, &t) / dot(&t, &t).sqrt().max(1e-6) / TAU
    }

    /// Probabilité que le mot inconnu soit une faute.
    fn faute(&self, en: bool, x: &[f32; N], lettres: &[u32]) -> f32 {
        let w = &self.detecteurs[en as usize];
        let mut s = w[O_V + CD];
        for i in 0..CD {
            s += w[O_V + i] * (w[O_B + i] + (0..N).map(|j| w[i * N + j] * x[j]).sum::<f32>()).tanh();
        }
        s += lettres.iter().map(|&k| w[O_L + k as usize]).sum::<f32>() / (lettres.len().max(1) as f32).sqrt();
        1.0 / (1.0 + (-s).exp())
    }
}

fn borde(m: &str) -> Vec<char> {
    "^^".chars().chain(m.chars()).chain("$".chars()).collect()
}

/// Ce qui se calcule une fois depuis la table d'une langue.
struct Langue {
    /// Fréquence apprise de chaque mot de la table (0 hors vocabulaire).
    biais: Vec<f32>,
    /// (empreinte du mot ou du mot moins une lettre, mot) : pour trouver les mots proches.
    efface: Vec<(u64, u32)>,
    tri: HashMap<[char; 3], f32>,
    deux: HashMap<[char; 2], f32>,
}

impl Langue {
    fn de(t: &Table, biais_appris: &[f32]) -> Option<Langue> {
        let mut l = Langue { biais: vec![0.0; t.nombre()], efface: Vec::new(), tri: HashMap::new(), deux: HashMap::new() };
        let mut rang = 0;
        for i in 0..t.nombre() {
            let (m, c) = t.mot(i);
            if c < COMPTE_VOC {
                continue;
            }
            // Les fréquences ont été apprises avec cette table : une autre table, et tout se tait.
            l.biais[i] = *biais_appris.get(rang)?;
            rang += 1;
            if c < COMPTE_MIN {
                continue;
            }
            if m.chars().all(char::is_alphabetic) {
                for w in borde(m).windows(3) {
                    *l.tri.entry([w[0], w[1], w[2]]).or_default() += 1.0;
                    *l.deux.entry([w[0], w[1]]).or_default() += 1.0;
                }
            }
            if m.chars().next().is_some_and(char::is_alphabetic) && m != FIN {
                let c: Vec<char> = m.chars().collect();
                l.efface.push((fnv(m.as_bytes()), i as u32));
                if c.len() >= 3 {
                    for k in 0..c.len() {
                        let s: String = c.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, x)| *x).collect();
                        l.efface.push((fnv(s.as_bytes()), i as u32));
                    }
                }
            }
        }
        if rang != biais_appris.len() {
            return None;
        }
        l.efface.sort_unstable();
        l.efface.dedup();
        l.efface.shrink_to_fit();
        Some(l)
    }

    /// Les mots connus à une lettre près d'un mot inconnu, 12 au plus, les plus courants d'abord.
    fn proches(&self, m: &str, t: &Table) -> Vec<u32> {
        let c: Vec<char> = m.chars().collect();
        let mut cles = vec![fnv(m.as_bytes())];
        cles.extend((0..c.len()).map(|k| fnv(c.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, x)| *x).collect::<String>().as_bytes())));
        let mut v: Vec<u32> = Vec::new();
        for k in cles {
            let d = self.efface.partition_point(|x| x.0 < k);
            v.extend(self.efface[d..].iter().take_while(|x| x.0 == k).map(|x| x.1));
        }
        v.sort_unstable();
        v.dedup();
        v.retain(|&j| t.mot(j as usize).0 != m);
        v.sort_by_key(|&j| std::cmp::Reverse(t.mot(j as usize).1));
        v.truncate(12);
        v
    }

    /// (moyenne, pire) des suites de 3 lettres du mot.
    fn lettres(&self, m: &str) -> (f32, f32) {
        let b = borde(m);
        let (mut s, mut p) = (0f32, 0f32);
        for w in b.windows(3) {
            let x = ((self.tri.get(&[w[0], w[1], w[2]]).unwrap_or(&0.0) + 0.05) / (self.deux.get(&[w[0], w[1]]).unwrap_or(&0.0) + 2.0)).ln();
            s += x;
            p = p.min(x);
        }
        (s / (b.len() - 2) as f32, p)
    }
}

/// La sorte de différence entre le mot écrit et le remplaçant, sa place, et si c'est la première lettre.
fn difference(a: &str, b: &str) -> (usize, f32, bool) {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let p = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
    let place = p as f32 / y.len().max(1) as f32;
    let genre = if sans_accent(a) == sans_accent(b) {
        0
    } else if x.len() == y.len() {
        if p + 1 < x.len() && x[p] == y[p + 1] && x[p + 1] == y[p] && x[p + 2..] == y[p + 2..] { 1 } else { 2 }
    } else if x.len() > y.len() {
        if p > 0 && x[p] == x[p - 1] { 3 } else { 4 }
    } else if p > 0 && y[p] == y[p - 1] {
        5
    } else {
        6
    };
    (genre, place, p == 0)
}

const FINS_FR: &[&str] = &["s", "e", "es", "x", "nt", "ment", "r", "z", "é", "és", "ée", "ées", "ais", "ait", "ant", "ons", "era"];
const FINS_EN: &[&str] = &["s", "es", "ed", "d", "ing", "ly", "er", "ness", "'s"];
const DEBUTS_FR: &[&str] = &["dé", "re", "ré", "in", "im", "non", "anti", "pré", "sur", "sous", "inter", "auto", "co"];
const DEBUTS_EN: &[&str] = &["un", "re", "non", "over", "pre", "dis", "mis", "anti", "sub", "inter"];

/// (remplaçant, probabilité que ce soit une faute, écart avec le deuxième).
fn lire(mot: &str, ctx: &[Vec<u32>; 12], avant: &str, apres: &str, en: bool, t: &Table, m: &Modele, l: &Langue) -> Option<(u32, f32, f32)> {
    let v = l.proches(mot, t);
    if v.is_empty() {
        return None;
    }
    let paires = |w: &str| (t.log_suite(avant, w) + t.log_suite(w, apres)) as f32;
    let p = m.predire(ctx);
    let n: Vec<f32> = v.iter().map(|&w| m.accord(&p, &traits_mot(t.mot(w as usize).0, en)) + l.biais[w as usize]).collect();
    let mut e: Vec<(f32, usize)> = (0..v.len()).map(|k| (n[k] + 0.5 * paires(t.mot(v[k] as usize).0), k)).collect();
    e.sort_by(|a, b| b.0.total_cmp(&a.0));
    let k = e[0].1;
    let ecart = if e.len() > 1 { e[0].0 - e[1].0 } else { 5.0 };
    let (f, compte) = t.mot(v[k] as usize);
    // Le mot écrit, vu par ses fins et ses débuts seulement.
    let traits = traits_mot(mot, en);
    let sous = if traits.len() > 1 { m.accord(&p, &traits[1..]) } else { 0.0 };
    let (a1, a2) = l.lettres(mot);
    let (b1, b2) = l.lettres(f);
    let (g, place, premiere) = difference(mot, f);
    let nc = mot.chars().count() as f32;
    let connu = |s: &str| (t.compte(s) >= 3) as u32 as f32;
    let c: Vec<char> = mot.chars().collect();
    let (mut retire, mut ajoute) = (0f32, 0f32);
    for x in if en { FINS_EN } else { FINS_FR } {
        if let Some(r) = mot.strip_suffix(x)
            && r.chars().count() >= 3
        {
            retire += connu(r) + connu(&format!("{r}e"));
        }
        ajoute += connu(&format!("{mot}{x}"));
    }
    let prefixe: f32 = (if en { DEBUTS_EN } else { DEBUTS_FR }).iter().filter_map(|x| mot.strip_prefix(x)).filter(|r| r.chars().count() >= 4).map(connu).sum();
    let compose: f32 = (3..c.len().saturating_sub(2)).map(|i| connu(&c[..i].iter().collect::<String>()) * connu(&c[i..].iter().collect::<String>())).fold(0.0, f32::max);
    let mut x = [0f32; N];
    x[g] = 1.0;
    let reste = [
        n[k] / 5.0,
        e[0].0 / 10.0,
        ecart.min(15.0) / 5.0,
        (n[k] - sous) / 5.0,
        sous / 5.0,
        paires(f) / 10.0,
        (paires(f) - paires("\u{1}")) / 10.0,
        (compte as f32).ln() / 10.0,
        place,
        premiere as u32 as f32,
        nc / 10.0,
        (nc <= 5.0) as u32 as f32,
        a1,
        a2 / 4.0,
        a1 - b1,
        (a2 - b2) / 4.0,
        retire.min(3.0),
        ajoute.min(3.0),
        prefixe.min(2.0),
        compose,
        v.len() as f32 / 10.0,
        (v.len() == 1) as u32 as f32,
        1.0,
    ];
    x[7..7 + reste.len()].copy_from_slice(&reste);
    let lettres: Vec<u32> = borde(mot).windows(3).map(|w| (fnv(format!("{}{}{}{}", en as u8, w[0], w[1], w[2]).as_bytes()) as usize & (HL - 1)) as u32).collect();
    Some((v[k], m.faute(en, &x, &lettres), ecart))
}

fn modele() -> Option<&'static Modele> {
    static M: OnceLock<Option<Modele>> = OnceLock::new();
    M.get_or_init(|| Modele::depuis_octets(&crate::poids_livre("mot-cache.bin")?)).as_ref()
}

fn langue(en: bool, t: &'static Table, m: &Modele) -> Option<&'static Langue> {
    static FR: OnceLock<Option<Langue>> = OnceLock::new();
    static EN: OnceLock<Option<Langue>> = OnceLock::new();
    (if en { &EN } else { &FR }).get_or_init(|| Langue::de(t, &m.biais[en as usize])).as_ref()
}

/// Le mot (ou sa place) que le correcteur ne peut pas toucher : nom propre, sigle, morceau de lien.
fn intouchable(texte: &str, js: &[Jeton], i: usize) -> bool {
    let j = &js[i];
    let ecrit = &texte[j.debut..j.fin];
    let colle = texte[..j.debut].ends_with(['@', '/', '.', '_', '-'])
        || texte[j.fin..].starts_with(['@', '/', '_', '-'])
        || (texte[j.fin..].starts_with('.') && texte[j.fin + 1..].starts_with(|c: char| c.is_alphabetic()));
    colle || ecrit.chars().any(char::is_uppercase)
}

/// Les corrections en plus, sur les mots inconnus que `deja` laisse. `None` pour tout ce dont il n'est pas sûr.
pub fn ajouts(texte: &str, en: bool, t: &'static Table, deja: &[Correction]) -> Vec<Correction> {
    if DEBRANCHE.load(Ordering::Relaxed) || std::env::var_os("PIOUPIOU_SANS_MOT_CACHE").is_some() {
        return Vec::new();
    }
    let js = jetons(texte);
    let min = if en { 5 } else { 4 };
    let a_lire: Vec<usize> = (0..js.len())
        .filter(|&i| js[i].mot && t.compte(&js[i].forme) == 0 && js[i].forme.chars().count() >= min && !intouchable(texte, &js, i) && !deja.iter().any(|c| c.debut == js[i].debut))
        .collect();
    // Le plus souvent, aucun mot inconnu : rien n'est même chargé.
    if a_lire.is_empty() {
        return Vec::new();
    }
    let Some(m) = modele() else { return Vec::new() };
    let Some(l) = langue(en, t, m) else { return Vec::new() };
    // La phrase telle que le correcteur la laisse, avec une fin de phrase de chaque côté.
    let mut s: Vec<String> = vec![FIN.into()];
    s.extend((0..js.len()).map(|i| {
        let f = deja.iter().find(|c| c.debut == js[i].debut).map_or(js[i].forme.clone(), |c| c.juste.clone());
        // Un mot hors du vocabulaire appris se lit « <?> ».
        if t.compte(&f) >= COMPTE_VOC { f } else { "<?>".into() }
    }));
    s.push(FIN.into());
    let mut r = Vec::new();
    for i in a_lire {
        let k = i + 1;
        let mut ctx: [Vec<u32>; 12] = Default::default();
        let lignes = |f: &str| traits_mot(f, en && f != "<?>");
        for q in 1..=6 {
            let Some(z) = k.checked_sub(q) else { break };
            ctx[6 - q] = lignes(&s[z]);
            if s[z] == FIN {
                break;
            }
        }
        for q in 1..=6 {
            let Some(f) = s.get(k + q) else { break };
            ctx[5 + q] = lignes(f);
            if f == FIN {
                break;
            }
        }
        if let Some((w, p, e)) = lire(&js[i].forme, &ctx, &s[k - 1], &s[k + 1], en, t, m, l)
            && p >= FAUTE[en as usize]
            && e >= ECART
        {
            r.push(Correction { debut: js[i].debut, fin: js[i].fin, ecrit: texte[js[i].debut..js[i].fin].to_string(), juste: t.mot(w as usize).0.to_string() });
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::orthographe;

    #[test]
    fn corrige_un_mot_inconnu_et_se_tait_sur_le_reste() {
        let (Some(t), Some(_)) = (orthographe::table(false), modele()) else { return };
        let c = ajouts("Je vous remercie par avance pour votre réponnse à ce courrier.", false, t, &[]);
        assert!(c.iter().any(|c| c.juste == "réponse"), "{c:?}");
        for p in ["Je vous remercie par avance pour votre réponse.", "Il habite à Plougastel chez Mme Kerguelen.", "Écris à paul@exemple.fr ou sur www.exemple.fr/pagge."] {
            assert!(ajouts(p, false, t, &[]).is_empty(), "{p}");
        }
    }

    #[test]
    fn autre_table_ou_poids_abimes_rien() {
        assert!(Modele::depuis_octets(b"PMOT1abc").is_none());
        let t = Table::nouvelle(vec!["bonjour".into()], vec![100], Vec::new(), Vec::new());
        assert!(Langue::de(&t, &[]).is_none());
        assert!(Langue::de(&t, &[0.1, 0.2]).is_none());
        assert!(Langue::de(&t, &[0.1]).is_some());
    }
}
