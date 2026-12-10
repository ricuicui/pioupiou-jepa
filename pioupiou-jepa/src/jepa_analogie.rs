// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le JEPA analogie (08/12, Tony) : « A est à B ce que C est à ? », « A is to B as C is to? », « A:B::C:? ».
//!
//! Un JEPA ne fabrique pas de mot : il **prédit un sens** puis choisit le mot connu le plus proche.
//! - L'encodeur de sens (`modele::sens_installe`) donne z(A), z(B), z(C) ; il reste gelé.
//! - Le prédicteur de relation (`poids/analogie.bin`) prédit z(D) = z(C) + z(B) − z(A) + correction apprise
//!   (une couche cachée tanh sur [z(A), z(B), z(C)]). Sans correction, c'est le simple décalage de vecteurs.
//! - Le mot rendu : parmi les choix de la question s'il y en a, sinon parmi le lexique des relations
//!   (`modeles/analogie-relations.tsv`, chiffré) et les mots de la demande ; A, B et C exclus. 0 silence :
//!   le plus proche est toujours rendu. Depuis le 09/12, l'étape 3 est B + C aiguillé (voir plus bas).
//!
//! Appris par `cargo run --release --bin apprendre_analogie` sur des relations écrites à la main (capitale,
//! langue, contraire, petit de l'animal, formes, traduction, métier → outil, partie → tout), jamais sur les bancs.
//! Interrupteur : la liaison `raisonnement.analogie` (`PIOUPIOU_COUPER_LIAISONS=raisonnement.analogie`).
//! Mesure : l'onglet « Analogies » de jojo (`examples/analogies.rs`).

use std::sync::OnceLock;

static RELATIONS: crate::coffre::Texte = crate::chiffre_texte!("modeles/analogie-relations.tsv");

/// Les relations : (groupe, langue, x, y).
pub fn relations() -> Vec<(String, String, String, String)> {
    relations_de(&RELATIONS)
}

pub fn relations_de(texte: &str) -> Vec<(String, String, String, String)> {
    texte
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() == 4).then(|| (c[0].to_string(), c[1].to_string(), c[2].to_string(), c[3].to_string()))
        })
        .collect()
}

/// Les mots du lexique (minuscules, sans doublon).
pub fn lexique() -> &'static [String] {
    static L: OnceLock<Vec<String>> = OnceLock::new();
    L.get_or_init(|| {
        // Les mots de la mémoire entière (relations et capitales de l'appli) : sinon la réponse de la mémoire
        // (« Italie ») n'est pas parmi les candidats et un voisin la remplace (« kigali », vu par jojo le 08/12).
        let mut v: Vec<String> = paires_memoire().into_iter().flat_map(|r| [r.1, r.2]).map(|m| m.to_lowercase()).collect();
        v.sort();
        v.dedup();
        v
    })
}

pub fn norme(mut z: Vec<f32>) -> Vec<f32> {
    let n = z.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    z.iter_mut().for_each(|x| *x /= n);
    z
}

fn produit(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Le prédicteur de relation.
#[derive(Clone)]
pub struct Predicteur {
    pub z: usize,
    pub h: usize,
    /// h × 3z, puis h, puis z × h, puis z.
    pub w1: Vec<f32>,
    pub b1: Vec<f32>,
    pub w2: Vec<f32>,
    pub b2: Vec<f32>,
    /// Empreinte de l'encodeur de sens avec lequel il a appris.
    pub empreinte: u64,
}

/// Ce que garde la passe avant pour la rétropropagation.
pub struct Passe {
    pub x: Vec<f32>,
    pub a: Vec<f32>,
    pub pred: Vec<f32>,
}

impl Predicteur {
    pub fn nouveau(z: usize, h: usize, empreinte: u64, graine: u64) -> Predicteur {
        let mut g = Hasard(graine | 1);
        let e1 = (1.0 / (3 * z) as f32).sqrt();
        let w1 = (0..h * 3 * z).map(|_| g.normal() * e1).collect();
        // La sortie part de zéro : au départ, le prédicteur est exactement le décalage de vecteurs.
        Predicteur { z, h, w1, b1: vec![0.0; h], w2: vec![0.0; z * h], b2: vec![0.0; z], empreinte }
    }

    /// z(A), z(B), z(C) déjà normés → z(D) prédit (non normé).
    pub fn avant(&self, za: &[f32], zb: &[f32], zc: &[f32]) -> Passe {
        let (z, h) = (self.z, self.h);
        let mut x = Vec::with_capacity(3 * z);
        x.extend_from_slice(za);
        x.extend_from_slice(zb);
        x.extend_from_slice(zc);
        let a: Vec<f32> = (0..h).map(|i| (self.b1[i] + produit(&self.w1[i * 3 * z..(i + 1) * 3 * z], &x)).tanh()).collect();
        let pred = (0..z).map(|k| zc[k] + zb[k] - za[k] + self.b2[k] + produit(&self.w2[k * h..(k + 1) * h], &a)).collect();
        Passe { x, a, pred }
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PANAL1".to_vec();
        o.extend((self.z as u32).to_le_bytes());
        o.extend((self.h as u32).to_le_bytes());
        o.extend(self.empreinte.to_le_bytes());
        for v in [&self.w1, &self.b1, &self.w2, &self.b2] {
            for x in v.iter() {
                o.extend(x.to_le_bytes());
            }
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Predicteur, String> {
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..6) != Some(b"PANAL1".as_slice()) || o.len() < 22 {
            return Err("analogie.bin : format inconnu".into());
        }
        let z = u32::from_le_bytes(o[6..10].try_into().unwrap()) as usize;
        let h = u32::from_le_bytes(o[10..14].try_into().unwrap()) as usize;
        let empreinte = u64::from_le_bytes(o[14..22].try_into().unwrap());
        let n = h * 3 * z + h + z * h + z;
        if o.len() != 22 + 4 * n {
            return Err("analogie.bin : taille inattendue".into());
        }
        let f: Vec<f32> = o[22..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let (w1, r) = f.split_at(h * 3 * z);
        let (b1, r) = r.split_at(h);
        let (w2, b2) = r.split_at(z * h);
        Ok(Predicteur { z, h, w1: w1.to_vec(), b1: b1.to_vec(), w2: w2.to_vec(), b2: b2.to_vec(), empreinte })
    }

    /// Le mot le plus proche du sens prédit, parmi `candidats` (A, B et C exclus), avec le classement complet.
    pub fn classer(&self, enc: &dyn Fn(&str) -> Vec<f32>, a: &str, b: &str, c: &str, candidats: &[String]) -> Vec<(f32, String)> {
        let (za, zb, zc) = (norme(enc(a)), norme(enc(b)), norme(enc(c)));
        let p = norme(self.avant(&za, &zb, &zc).pred);
        let exclus = [a.to_lowercase(), b.to_lowercase(), c.to_lowercase()];
        let mut s: Vec<(f32, String)> = candidats.iter().filter(|m| !exclus.contains(&m.to_lowercase())).map(|m| (produit(&p, &norme(enc(m))), m.clone())).collect();
        s.sort_by(|x, y| y.0.total_cmp(&x.0));
        s
    }
}

/// Petit générateur pseudo-aléatoire (xorshift), pour l'apprentissage.
pub struct Hasard(pub u64);
impl Hasard {
    pub fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn sous(&mut self, n: usize) -> usize {
        (self.suivant() % n.max(1) as u64) as usize
    }
    pub fn unif(&mut self) -> f32 {
        (self.suivant() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn normal(&mut self) -> f32 {
        let (u, v) = (self.unif().max(1e-7), self.unif());
        (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
    }
}

// ——— La mémoire des relations (08/12, après l'essai du prédicteur appris) ———
//
// Essai du 08/12 : le prédicteur appris (`poids/analogie.bin`) fait 6,9 % sur les paires mises de côté, contre
// 16,7 % au simple décalage. L'encodeur de sens lit les lettres, pas les faits : rien dans « Rome » ne mène à
// « Italie », le prédicteur n'apprend que ses paires. Il n'est donc plus utilisé. À la place :
// 1. la relation A→B est reconnue par l'encodeur JEPA, en cherchant les paires de la mémoire les plus proches
//    de (A, B) (dans les deux sens) ;
// 2. si C est dans la mémoire pour cette relation, D est sa paire ;
// 3. sinon, B + C aiguillé (09/12, plus bas) ; s'il n'est pas livré, le décalage de vecteurs z(B) − z(A) + z(C),
//    puis le mot le plus proche.

static CAPITALES: crate::coffre::Texte = crate::chiffre_texte!("modeles/faits-capitales.tsv");

/// Une paire de la mémoire : (groupe, x, y).
pub type PaireMemoire = (String, String, String);

/// Les paires de la mémoire : les relations écrites à la main et les capitales de l'appli (fr et en).
pub fn paires_memoire() -> Vec<PaireMemoire> {
    let mut v: Vec<PaireMemoire> = relations().into_iter().map(|r| (r.0, r.2, r.3)).collect();
    for l in CAPITALES.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() == 4 {
            let p = |s: &str| s.split('/').next().unwrap_or("").trim().to_string();
            v.push(("capitale".into(), p(c[2]), p(c[0])));
            v.push(("capitale".into(), p(c[3]), p(c[1])));
        }
    }
    v.sort();
    v.dedup();
    v
}

/// La mémoire et les sens de ses mots.
pub struct Memoire {
    pub paires: Vec<PaireMemoire>,
    zx: Vec<Vec<f32>>,
    zy: Vec<Vec<f32>>,
}

/// D'où vient la réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Memoire,
    Decalage,
}

impl Memoire {
    pub fn nouvelle(paires: Vec<PaireMemoire>, enc: &dyn Fn(&str) -> Vec<f32>) -> Memoire {
        let zx = paires.iter().map(|p| norme(enc(&p.1))).collect();
        let zy = paires.iter().map(|p| norme(enc(&p.2))).collect();
        Memoire { paires, zx, zy }
    }

    /// D pour A:B::C:?, parmi `candidats` s'il y en a (sinon le mot de la mémoire ou du lexique).
    pub fn resoudre(&self, enc: &dyn Fn(&str) -> Vec<f32>, a: &str, b: &str, c: &str, candidats: &[String]) -> Option<(String, Source)> {
        let (za, zb, zc) = (norme(enc(a)), norme(enc(b)), norme(enc(c)));
        let exclus = [a.to_lowercase(), b.to_lowercase(), c.to_lowercase()];
        let proche = |cible: &[f32]| -> Option<String> {
            candidats.iter().filter(|m| !exclus.contains(&m.to_lowercase())).max_by(|x, y| produit(cible, &norme(enc(x))).total_cmp(&produit(cible, &norme(enc(y))))).cloned()
        };
        // 1. La relation : la paire de la mémoire la plus proche de (A, B), dans un sens ou dans l'autre.
        let mut meilleure: Option<(f32, &str, bool)> = None;
        for (i, p) in self.paires.iter().enumerate() {
            for inverse in [false, true] {
                let (zx, zy) = if inverse { (&self.zy[i], &self.zx[i]) } else { (&self.zx[i], &self.zy[i]) };
                let s = produit(&za, zx) + produit(&zb, zy);
                if meilleure.is_none_or(|m| s > m.0) {
                    meilleure = Some((s, p.0.as_str(), inverse));
                }
            }
        }
        // 2. C dans la mémoire pour cette relation.
        if let Some((s, groupe, inverse)) = meilleure.filter(|m| m.0 >= 1.6) {
            let _ = s;
            let mut trouve: Option<(f32, &str)> = None;
            for (i, p) in self.paires.iter().enumerate().filter(|(_, p)| p.0 == groupe) {
                let (x, zx, y) = if inverse { (&p.2, &self.zy[i], &p.1) } else { (&p.1, &self.zx[i], &p.2) };
                let sc = if x.to_lowercase() == c.to_lowercase() { 2.0 } else { produit(&zc, zx) };
                if sc >= 0.93 && !exclus.contains(&y.to_lowercase()) && trouve.is_none_or(|t| sc > t.0) {
                    trouve = Some((sc, y));
                }
            }
            if let Some((_, y)) = trouve {
                if candidats.is_empty() || candidats.iter().any(|m| m.to_lowercase() == y.to_lowercase()) {
                    return Some((y.to_string(), Source::Memoire));
                }
                return proche(&norme(enc(y))).map(|m| (m, Source::Memoire));
            }
        }
        // 3. B + C aiguillé (09/12), s'il est livré ; sinon le décalage de vecteurs.
        if let Some(mot) = combine(enc).and_then(|bc| bc.resoudre(enc, a, b, c, candidats)) {
            return Some((mot, Source::Decalage)); // B + C : compté avec le décalage (jojo fait un match complet)
        }
        let cible: Vec<f32> = (0..zc.len()).map(|k| zb[k] - za[k] + zc[k]).collect();
        proche(&norme(cible)).map(|m| (m, Source::Decalage))
    }
}

/// La mémoire de l'appli, lue avec l'encodeur de sens installé.
fn memoire() -> Option<&'static Memoire> {
    static M: OnceLock<Option<Memoire>> = OnceLock::new();
    M.get_or_init(|| {
        let enc = crate::modele::sens_installe()?;
        Some(Memoire::nouvelle(paires_memoire(), &|t: &str| enc.encoder(t)))
    })
    .as_ref()
}

// ——— B + C aiguillé (09/12, Tony : « Oui, branche ») ———
//
// Deux JEPA se partagent l'étape 3 :
// - B, la forme : le prédicteur de relation appris sur 30 584 relations générées (formes des mots, traductions par
//   la forme…, jamais les bancs ni les paires de jojo), mélangé au décalage, dans l'espace de l'encodeur de sens ;
// - C, le sens : le JEPA des mots appris seul sur le corpus (chaque mot prédit le sens de ses voisins), sans
//   aucune paire donnée ; les 40 000 mots les plus fréquents, en nombres courts (un octet, une échelle par mot).
// Les deux notes sont toujours additionnées (centrées réduites) ; l'aiguillage écrit à la main (B + C ou C seul
// selon les rangs) est retiré le 09/12. Essai (src/bin/essayer_combine.rs) sur les analogies de jojo jamais apprises : décalage + B 15,2 %,
// C 39,1 %, B + C 40,8 %, aiguillé 47,3 %.
// Poids : poids-preentraines/analogie/predicteur.bin et mots.bin (chiffrés), fabriqués par
// `cargo run --release --bin reduire_mots_c`. Absents ou `PIOUPIOU_SANS_ANALOGIE_BC=1` : le décalage d'avant.

/// Les vecteurs des mots de C, en nombres courts.
pub struct MotsC {
    pub mots: Vec<String>,
    idx: std::collections::HashMap<String, usize>,
    pub d: usize,
    ech: Vec<f32>,
    q: Vec<i8>,
}

impl MotsC {
    /// `PMOTSC2` : v, d, les mots, puis une échelle par mot et d octets signés par mot. `z` : v × d, normés.
    pub fn en_octets(mots: &[String], z: &[f32], d: usize) -> Vec<u8> {
        let mut o = b"PMOTSC2\n".to_vec();
        o.extend((mots.len() as u32).to_le_bytes());
        o.extend((d as u32).to_le_bytes());
        for m in mots {
            o.extend((m.len() as u16).to_le_bytes());
            o.extend(m.as_bytes());
        }
        let mut q = Vec::with_capacity(mots.len() * d);
        for r in z.chunks_exact(d) {
            let e = r.iter().fold(0f32, |m, x| m.max(x.abs())).max(1e-9) / 127.0;
            o.extend(e.to_le_bytes());
            q.extend(r.iter().map(|x| (x / e).round().clamp(-127.0, 127.0) as i8 as u8));
        }
        o.extend(q);
        o
    }

    pub fn depuis_octets(octets: &[u8]) -> Result<MotsC, String> {
        let clair = crate::coffre::ouvrir(octets)?;
        let b: &[u8] = &clair;
        if b.get(..8) != Some(b"PMOTSC2\n".as_slice()) || b.len() < 16 {
            return Err("mots.bin : format inconnu".into());
        }
        let v = u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize;
        let d = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        let mut o = 16;
        let mut mots = Vec::with_capacity(v);
        for _ in 0..v {
            let n = u16::from_le_bytes(b.get(o..o + 2).ok_or("mots.bin : tronqué")?.try_into().unwrap()) as usize;
            mots.push(String::from_utf8_lossy(b.get(o + 2..o + 2 + n).ok_or("mots.bin : tronqué")?).into_owned());
            o += 2 + n;
        }
        if b.len() != o + v * 4 + v * d {
            return Err("mots.bin : taille inattendue".into());
        }
        let ech = b[o..o + v * 4].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let q = b[o + v * 4..].iter().map(|&x| x as i8).collect();
        let idx = mots.iter().enumerate().map(|(i, m)| (m.clone(), i)).collect();
        Ok(MotsC { mots, idx, d, ech, q })
    }

    /// L'indice d'un mot (minuscules, espaces et apostrophes en « _ »).
    pub fn de(&self, m: &str) -> Option<usize> {
        let m = m.split('/').next()?.trim().to_lowercase().replace(' ', "_").replace('\'', "_");
        self.idx.get(&m).copied()
    }

    pub fn vecteur(&self, i: usize) -> Vec<f32> {
        self.q[i * self.d..(i + 1) * self.d].iter().map(|&x| x as f32 * self.ech[i]).collect()
    }

    /// Produit du mot i avec un vecteur.
    pub fn produit(&self, i: usize, v: &[f32]) -> f32 {
        self.q[i * self.d..(i + 1) * self.d].iter().zip(v).map(|(&x, y)| x as f32 * y).sum::<f32>() * self.ech[i]
    }
}

/// B, C et le sens (forme) de chaque mot de C.
pub struct Combine {
    pub c: MotsC,
    b: Predicteur,
    ds: usize,
    sens: Vec<f32>,
}

/// Notes ramenées à moyenne 0, écart type 1 (les exclus, à f32::MIN, ne comptent pas et le restent).
fn reduire(s: &mut [f32]) {
    let v: Vec<f32> = s.iter().copied().filter(|&x| x > f32::MIN).collect();
    let n = v.len().max(1) as f32;
    let m = v.iter().sum::<f32>() / n;
    let e = (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / n).sqrt().max(1e-9);
    s.iter_mut().filter(|x| **x > f32::MIN).for_each(|x| *x = (*x - m) / e);
}

fn meilleur(s: &[f32]) -> Option<usize> {
    (0..s.len()).filter(|&i| s[i] > f32::MIN).max_by(|&x, &y| s[x].total_cmp(&s[y]))
}

impl Combine {
    pub fn nouveau(c: MotsC, b: Predicteur, enc: &dyn Fn(&str) -> Vec<f32>) -> Combine {
        let mut sens = Vec::new();
        for m in &c.mots {
            sens.extend(norme(enc(&m.replace('_', " "))));
        }
        let ds = sens.len() / c.mots.len().max(1);
        Combine { c, b, ds, sens }
    }

    fn s(&self, i: usize) -> &[f32] {
        &self.sens[i * self.ds..(i + 1) * self.ds]
    }

    /// Rang de y parmi les voisins de x (0 = le plus proche), chez l'encodeur de sens puis chez C.
    pub fn rangs(&self, x: usize, y: usize) -> (usize, usize) {
        let n = self.c.mots.len();
        let (sx, vx) = (self.s(x), self.c.vecteur(x));
        let (se, sc) = (produit(sx, self.s(y)), self.c.produit(y, &vx));
        let re = (0..n).filter(|&i| i != x && i != y && produit(sx, self.s(i)) > se).count();
        let rc = (0..n).filter(|&i| i != x && i != y && self.c.produit(i, &vx) > sc).count();
        (re, rc)
    }

    /// D pour A:B::C:?, parmi `candidats` s'il y en a, sinon parmi les mots de C. Rien si A, B ou C est inconnu de C.
    pub fn resoudre(&self, enc: &dyn Fn(&str) -> Vec<f32>, a: &str, b: &str, c: &str, candidats: &[String]) -> Option<String> {
        let (ia, ib, ic) = (self.c.de(a)?, self.c.de(b)?, self.c.de(c)?);
        let (sa, sb, sc) = (self.s(ia), self.s(ib), self.s(ic));
        let qb = norme(self.b.avant(sa, sb, sc).pred);
        let dec = norme((0..self.ds).map(|k| sc[k] + sb[k] - sa[k]).collect());
        let q: Vec<f32> = (0..self.ds).map(|k| qb[k] + dec[k]).collect();
        let (va, vb, vc) = (self.c.vecteur(ia), self.c.vecteur(ib), self.c.vecteur(ic));
        let mul = |i: usize| ((self.c.produit(i, &vb) + 1.0) / 2.0) * ((self.c.produit(i, &vc) + 1.0) / 2.0) / ((self.c.produit(i, &va) + 1.0) / 2.0 + 1e-3);
        // Les candidats : (mot rendu, sens, indice dans C).
        let exclus = [ia, ib, ic];
        let exclus_mots = [a.to_lowercase(), b.to_lowercase(), c.to_lowercase()];
        let (mut nb, mut nc, noms): (Vec<f32>, Vec<f32>, Vec<String>);
        if candidats.is_empty() {
            let n = self.c.mots.len();
            nb = (0..n).map(|i| if exclus.contains(&i) { f32::MIN } else { produit(&q, self.s(i)) }).collect();
            nc = (0..n).map(|i| if exclus.contains(&i) { f32::MIN } else { mul(i) }).collect();
            noms = Vec::new();
        } else {
            let garde: Vec<&String> = candidats.iter().filter(|m| !exclus_mots.contains(&m.to_lowercase()) && self.c.de(m).is_none_or(|i| !exclus.contains(&i))).collect();
            nb = garde.iter().map(|m| produit(&q, &norme(enc(m)))).collect();
            let connus: Vec<Option<f32>> = garde.iter().map(|m| self.c.de(m).map(mul)).collect();
            let plancher = connus.iter().flatten().copied().fold(f32::INFINITY, f32::min);
            if !plancher.is_finite() {
                return None;
            }
            nc = connus.iter().map(|x| x.unwrap_or(plancher)).collect();
            noms = garde.into_iter().cloned().collect();
        }
        // 09/12 (Tony : « retire les règles ») : plus d'aiguillage écrit à la main, les deux notes toujours additionnées.
        reduire(&mut nb);
        reduire(&mut nc);
        let t: Vec<f32> = nb.iter().zip(&nc).map(|(x, y)| if *x > f32::MIN { x + y } else { f32::MIN }).collect();
        let i = meilleur(&t)?;
        Some(if noms.is_empty() { self.c.mots[i].replace('_', " ") } else { noms[i].clone() })
    }
}

/// B + C de l'appli, lus une fois (environ 1 s et 70 Mo, à la première analogie). Rien s'ils ne sont pas livrés.
fn combine(enc: &dyn Fn(&str) -> Vec<f32>) -> Option<&'static Combine> {
    if std::env::var_os("PIOUPIOU_SANS_ANALOGIE_BC").is_some() {
        return None;
    }
    // B a appris sur l'encodeur de sens : un autre encodeur (jepa.bin, dans jojo) n'a pas sa taille, B + C se tait
    // alors, sans rien garder en mémoire.
    static BC: OnceLock<Option<Combine>> = OnceLock::new();
    let taille = enc("a").len();
    if let Some(x) = BC.get() {
        return x.as_ref().filter(|c| c.ds == taille);
    }
    let d = crate::dossier_poids().join("poids-preentraines/analogie");
    let b = Predicteur::depuis_octets(&std::fs::read(d.join("predicteur.bin")).ok()?).ok()?;
    if b.z != taille {
        return None;
    }
    BC.get_or_init(|| {
        let c = MotsC::depuis_octets(&std::fs::read(d.join("mots.bin")).ok()?).ok()?;
        Some(Combine::nouveau(c, b, enc))
    })
    .as_ref()
    .filter(|c| c.ds == taille)
}

// ——— Lire la forme ———

const ARTICLES: &[&str] = &["le", "la", "les", "l'", "un", "une", "des", "du", "the", "a", "an", "to"];

/// Le terme utile d'un morceau : sans ponctuation, sans article, au plus 2 mots (les derniers).
fn terme(s: &str) -> Option<String> {
    let s = s.replace(['«', '»', '"', '“', '”', '*'], " ");
    let s = s.replace("l'", "l' ").replace("L'", "l' ").replace('’', "'");
    let mots: Vec<&str> = s.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '[' | ']')).map(|m| m.trim_matches(|c: char| matches!(c, '.' | '?' | '!' | ':'))).filter(|m| !m.is_empty()).collect();
    let mut fin: Vec<&str> = Vec::new();
    for m in mots.iter().rev() {
        if ARTICLES.contains(&m.to_lowercase().as_str()) || fin.len() == 2 {
            break;
        }
        if m.chars().all(|c| c.is_alphabetic() || c == '-' || c == '\'') {
            fin.insert(0, m);
        } else {
            break;
        }
    }
    // Deux mots seulement s'ils commencent tous deux par une majuscule (« New York »), sinon le dernier.
    if fin.len() == 2 && !fin.iter().all(|m| m.chars().next().is_some_and(char::is_uppercase)) {
        fin.remove(0);
    }
    (!fin.is_empty()).then(|| fin.join(" "))
}

/// Le premier terme : le dernier groupe de mots avant « est à / is to / : ».
fn terme_debut(s: &str) -> Option<String> {
    let s = s.rsplit_once(':').map_or(s, |x| x.1);
    let s = s.rsplit_once('\n').map_or(s, |x| x.1);
    terme(s)
}

/// Les choix proposés : « (a) x (b) y », « a) x b) y », ou une liste après « parmi / among / options / choices ».
fn choix(apres: &str) -> Vec<String> {
    let b = apres.replace('\n', " ");
    let bas = b.to_lowercase();
    let mut v = Vec::new();
    // Choix marqués d'une lettre.
    let octets: Vec<char> = b.chars().collect();
    let mut i = 0;
    let mut debuts: Vec<(usize, usize)> = Vec::new();
    while i + 1 < octets.len() {
        let c = octets[i];
        let avant_ok = i == 0 || !octets[i - 1].is_alphanumeric();
        if avant_ok && c.is_ascii_alphabetic() && "abcdeABCDE".contains(c) && octets[i + 1] == ')' {
            debuts.push((i, i + 2));
        }
        i += 1;
    }
    if debuts.len() >= 2 {
        for (k, &(_, d)) in debuts.iter().enumerate() {
            let f = debuts.get(k + 1).map_or(octets.len(), |x| if x.0 > 0 && octets[x.0 - 1] == '(' { x.0 - 1 } else { x.0 });
            let t: String = octets[d..f].iter().collect();
            if let Some(t) = terme(t.trim().trim_end_matches([',', ';', '.', '?'])) {
                v.push(t);
            }
        }
        return v;
    }
    for cle in ["parmi", "among", "options", "choices", "choix", "choose from", "choisis entre", "choose between"] {
        if let Some(p) = bas.find(cle) {
            let reste = &b[p + cle.len()..];
            for morceau in reste.replace(" ou ", ",").replace(" or ", ",").replace(" et ", ",").replace(" and ", ",").split([',', '/', ';']) {
                if let Some(t) = terme(morceau) {
                    v.push(t);
                }
            }
            return v;
        }
    }
    v
}

/// La demande a la forme d'une analogie : (A, B, C, choix, anglais).
pub fn lire(demande: &str) -> Option<(String, String, String, Vec<String>, bool)> {
    let d = demande.trim();
    let bas = d.to_lowercase();
    // « A is to B as C is to ? »
    if let Some(p) = bas.find(" is to ") {
        let reste = &bas[p + 7..];
        let q = reste.find(" as ")?;
        let r = reste[q + 4..].find(" is to")?;
        let (a, b, c) = (&d[..p], &d[p + 7..p + 7 + q], &d[p + 7 + q + 4..p + 7 + q + 4 + r]);
        let apres = &d[p + 7 + q + 4 + r + 6..];
        return Some((terme_debut(a)?, terme(b)?, terme(c)?, choix(apres), true));
    }
    // « A est à B ce que C est à ? », « A est pour B ce que C est pour ? »
    for (lien, fin) in [(" est à ", " est à"), (" est au ", " est à"), (" est aux ", " est à"), (" est pour ", " est pour")] {
        if let Some(p) = bas.find(lien) {
            let reste = &bas[p + lien.len()..];
            let Some(q) = reste.find(" ce que ").or_else(|| reste.find(" ce qu'")) else { continue };
            let saut = if reste[q..].starts_with(" ce que ") { 8 } else { 7 };
            let c0 = p + lien.len() + q + saut;
            let Some(r) = bas[c0..].find(fin) else { continue };
            let (a, b, c) = (&d[..p], &d[p + lien.len()..p + lien.len() + q], &d[c0..c0 + r]);
            let b = if lien == " est au " { format!("le {b}") } else { b.to_string() };
            let apres = &d[c0 + r + fin.len()..];
            return Some((terme_debut(a)?, terme(&b)?, terme(c)?, choix(apres), false));
        }
    }
    // « A : B :: C : ? »
    if let Some(p) = d.find("::") {
        let (g, dr) = (&d[..p], &d[p + 2..]);
        let (a, b) = g.rsplit_once(':')?;
        let (c, apres) = dr.split_once(':')?;
        let en = !["complète", "trouve", "quel ", "quelle ", " est "].iter().any(|k| bas.contains(k));
        return Some((terme_debut(a)?, terme(b)?, terme(c)?, choix(apres), en));
    }
    None
}

/// La réponse du JEPA analogie, ou rien si la demande n'en a pas la forme ou si le prédicteur manque.
pub fn repondre(demande: &str) -> Option<String> {
    let (a, b, c, choix, _) = lire(demande)?;
    let m = memoire()?;
    let enc = crate::modele::sens_installe()?;
    let encoder = |t: &str| enc.encoder(t);
    // Sans choix dans la question : d'abord sans candidats (la mémoire, puis B + C parmi ses 40 000 mots) ; si rien,
    // le lexique et les mots de la demande, comme avant le 09/12.
    let (mot, _) = if choix.len() >= 2 {
        m.resoudre(&encoder, &a, &b, &c, &choix)?
    } else {
        m.resoudre(&encoder, &a, &b, &c, &[]).or_else(|| {
            let mut v = lexique().to_vec();
            for w in demande.split(|c: char| !c.is_alphabetic() && c != '-' && c != '\'') {
                let w = w.to_lowercase();
                if w.chars().count() > 2 && !v.contains(&w) {
                    v.push(w);
                }
            }
            m.resoudre(&encoder, &a, &b, &c, &v)
        })?
    };
    let mut ch = mot.chars();
    Some(ch.next()?.to_uppercase().chain(ch).collect::<String>() + ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_formes() {
        let (a, b, c, ch, en) = lire("Paris est à la France ce que Rome est à ?").unwrap();
        assert_eq!((a.as_str(), b.as_str(), c.as_str(), ch.len(), en), ("Paris", "France", "Rome", 0, false));
        let (a, b, c, _, en) = lire("Hot is to cold as up is to what?").unwrap();
        assert_eq!((a.as_str(), b.as_str(), c.as_str(), en), ("Hot", "cold", "up", true));
        let (a, b, c, _, _) = lire("Complète : chat : chaton :: vache : ?").unwrap();
        assert_eq!((a.as_str(), b.as_str(), c.as_str()), ("chat", "chaton", "vache"));
        let (_, _, _, ch, _) = lire("Cat is to kitten as dog is to: (a) puppy (b) calf (c) foal").unwrap();
        assert_eq!(ch, vec!["puppy", "calf", "foal"]);
        assert!(lire("Quelle est la capitale de la France ?").is_none());
    }

    #[test]
    fn le_lexique_se_lit() {
        assert!(lexique().len() > 300);
    }

    #[test]
    fn les_mots_c_relisent_leurs_octets() {
        let mots: Vec<String> = ["paris", "france", "new_york"].iter().map(|s| s.to_string()).collect();
        let z = vec![0.6, 0.8, 0.0, 1.0, -1.0, 0.0];
        let o = crate::coffre::chiffrer(&MotsC::en_octets(&mots, &z, 2)).unwrap();
        let c = MotsC::depuis_octets(&o).unwrap();
        assert_eq!((c.mots.len(), c.d, c.de("New York"), c.de("Paris")), (3, 2, Some(2), Some(0)));
        assert!((c.produit(0, &[0.6, 0.8]) - 1.0).abs() < 0.01);
        assert!((c.vecteur(2)[0] + 1.0).abs() < 0.01);
    }

    #[test]
    fn le_predicteur_relit_ses_octets() {
        let p = Predicteur::nouveau(8, 4, 7, 1);
        let o = crate::coffre::chiffrer(&p.en_octets()).unwrap();
        let q = Predicteur::depuis_octets(&o).unwrap();
        assert_eq!((q.z, q.h, q.empreinte, q.w1.len()), (8, 4, 7, p.w1.len()));
    }
}
