// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le vérificateur JEPA du JEPA maths (29/11) : il dit si un calcul proposé par le comité répond à l'énoncé.
//! Deux encodeurs : l'énoncé → s_x (somme des sens appris des traits de la question, ceux de l'encodeur
//! maths) ; le calcul → s_y (chaque étape : son opération, d'où viennent ses valeurs, les traits des nombres
//! de l'énoncé qu'elle prend, croisés avec l'opération ; la question croisée avec la dernière opération).
//! Un prédicteur P devine, depuis l'énoncé, le sens du bon calcul : note = (P s_x) · s_y, plus quelques
//! nombres (sûreté du comité, unités, nombre d'étapes…). Pour un énoncé, les notes de ses calculs et
//! d'« aucun n'est juste » passent par un softmax ; apprentissage contrastif.
//! Il apprend sur les propositions faites hors apprentissage (plis de l'apprentissage GSM8K), jamais sur
//! les bancs.

use super::lecture::{h, lire};
use super::Proposition;

const DV: usize = 32;
const BV: u32 = 18;
const ND: usize = 9;
const ENTETE: &[u8] = b"JEPAVERIF1\n";

/// Les poids du vérificateur.
pub struct Verificateur { emb_x: Vec<f32>, emb_y: Vec<f32>, p: Vec<f32>, w: Vec<f32>, aucune: f32 }

/// Un énoncé prêt pour le vérificateur : ses traits et, pour chaque calcul proposé, ses traits et ses nombres.
#[derive(Clone)]
pub struct Exemple { tx: Vec<u32>, cands: Vec<(Vec<u32>, [f32; ND])> }

fn melange(t: u32, code: u64) -> u32 {
    let mut x = (t as u64) ^ code.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    (x % (1u64 << BV)) as u32
}

/// Les étapes d'un calcul « +n0:c9 *r0:n1 » : (opération, (sorte, numéro), (sorte, numéro)).
fn etapes(calcul: &str) -> Vec<(char, (char, usize), (char, usize))> {
    calcul.split_whitespace().filter_map(|e| {
        let o = e.chars().next()?;
        let (a, b) = e[o.len_utf8()..].split_once(':')?;
        let v = |s: &str| Some((s.chars().next()?, s[1..].parse().ok()?));
        Some((o, v(a)?, v(b)?))
    }).collect()
}

/// Prépare un énoncé (anglais) et ses propositions, triées de la plus sûre à la moins sûre.
pub fn exemple(q: &str, props: &[Proposition]) -> Exemple {
    super::regler();
    let (nq, etat) = lire(q);
    let der = super::unites::question(q);
    let qmots: Vec<String> = der.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2 && !w.chars().all(|c| c.is_ascii_digit())).map(String::from).collect();
    let mut tx = etat.clone();
    tx.push(h(&format!("V:n:{}", nq.len().min(9))));
    let mx = nq.iter().map(|x| x.0).fold(1.0, f64::max);
    let cands = props.iter().enumerate().map(|(rang, p)| {
        let et = etapes(&p.calcul);
        let mut f: Vec<u32> = Vec::new();
        let mut vus: Vec<usize> = Vec::new();
        let mut reemploi = false;
        for (j, (o, a, b)) in et.iter().enumerate() {
            f.push(h(&format!("V:o{}:{o}", j.min(3))));
            f.push(h(&format!("V:k:{o}{}{}", a.0, b.0)));
            for (cote, (s, i)) in [('g', a), ('d', b)] {
                match s {
                    'n' => {
                        if vus.contains(i) { reemploi = true; }
                        vus.push(*i);
                        if let Some((_, tr)) = nq.get(*i) {
                            let code = (*o as u64) << 8 | cote as u64;
                            f.extend(tr.iter().map(|&t| melange(t, code)));
                        }
                    }
                    'c' => f.push(h(&format!("V:c{i}:{o}{cote}"))),
                    _ => f.push(h(&format!("V:r:{o}{cote}{}", *i + 1 == j))),
                }
            }
        }
        if let Some((o, _, _)) = et.last() {
            f.push(h(&format!("V:fin:{o}")));
            for w in &qmots { f.push(h(&format!("V:q:{w}|{o}"))); }
        }
        if let Some((o, _, _)) = et.first() { for w in &qmots { f.push(h(&format!("V:q1:{w}|{o}"))); } }
        f.push(h(&format!("V:re:{reemploi}")));
        f.push(h(&format!("V:pas:{}", et.len().min(6))));
        let v = p.valeur;
        let taille = if v < 1.0 { "<1" } else if v < 10.0 { "<10" } else if v < 100.0 { "<100" } else if v < 1000.0 { "<1k" } else { ">1k" };
        f.push(h(&format!("V:taille:{taille}")));
        f.push(h(&format!("V:place:{}", if v > mx { "sup" } else if nq.iter().any(|x| x.0 == v) { "egal" } else { "dedans" })));
        f.sort();
        f.dedup();
        let entier = v > 0.0 && (v - v.round()).abs() < 1e-6;
        let d = [p.masse, (p.masse + 1e-4).ln() / 10.0, p.tous as u8 as f32, (rang == 0) as u8 as f32, super::unites_coherentes(q, &p.calcul) as u8 as f32,
                 super::unites::reemploi_justifie(q, &p.calcul) as u8 as f32, et.len() as f32 / 8.0, entier as u8 as f32, 1.0];
        (f, d)
    }).collect();
    Exemple { tx, cands }
}

fn somme(t: &[f32], f: &[u32]) -> Vec<f32> {
    let mut v = vec![0f32; DV];
    let s = 1.0 / (f.len().max(1) as f32).sqrt();
    for &x in f { for (a, b) in v.iter_mut().zip(&t[x as usize * DV..(x as usize + 1) * DV]) { *a += s * b; } }
    v
}

impl Verificateur {
    fn nouveau(graine: u64) -> Self {
        let mut hs = 0x2545_F491_4F6C_DD1Du64 ^ graine.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut alea = move || { hs ^= hs << 13; hs ^= hs >> 7; hs ^= hs << 17; ((hs >> 11) as f32 / (1u64 << 53) as f32 - 0.5) * 0.2 };
        let n = (1usize << BV) * DV;
        let emb_x = (0..n).map(|_| alea()).collect();
        let emb_y = (0..n).map(|_| alea()).collect();
        let mut p = vec![0f32; DV * DV];
        for i in 0..DV { p[i * DV + i] = 1.0; }
        Verificateur { emb_x, emb_y, p, w: vec![0f32; ND], aucune: 0.0 }
    }

    /// Les notes : une par calcul, puis « aucun n'est juste ».
    fn notes(&self, e: &Exemple) -> (Vec<f32>, Vec<f32>, Vec<Vec<f32>>, Vec<f32>) {
        let sx = somme(&self.emb_x, &e.tx);
        let u: Vec<f32> = (0..DV).map(|i| (0..DV).map(|j| self.p[i * DV + j] * sx[j]).sum()).collect();
        let sys: Vec<Vec<f32>> = e.cands.iter().map(|(f, _)| somme(&self.emb_y, f)).collect();
        let mut z: Vec<f32> = e.cands.iter().zip(&sys).map(|((_, d), sy)| u.iter().zip(sy).map(|(a, b)| a * b).sum::<f32>() + d.iter().zip(&self.w).map(|(a, b)| a * b).sum::<f32>()).collect();
        z.push(self.aucune);
        (z, sx, sys, u)
    }

    /// Probabilités : une par calcul (dans l'ordre donné), puis « aucun n'est juste ».
    pub fn probabilites(&self, e: &Exemple) -> Vec<f32> {
        let (z, ..) = self.notes(e);
        let mx = z.iter().cloned().fold(f32::MIN, f32::max);
        let s: f32 = z.iter().map(|x| (x - mx).exp()).sum();
        z.iter().map(|x| (x - mx).exp() / s).collect()
    }

    fn pas(&mut self, e: &Exemple, bon: Option<usize>, taux: f32) {
        let (z, sx, sys, u) = self.notes(e);
        let mx = z.iter().cloned().fold(f32::MIN, f32::max);
        let s: f32 = z.iter().map(|x| (x - mx).exp()).sum();
        let n = e.cands.len();
        let cible = bon.unwrap_or(n);
        let g: Vec<f32> = z.iter().enumerate().map(|(i, x)| (x - mx).exp() / s - (i == cible) as u8 as f32).collect();
        // v = Σ g_i s_y,i (vers P et l'énoncé) ; chaque calcul reçoit g_i u.
        let mut v = vec![0f32; DV];
        for i in 0..n { for k in 0..DV { v[k] += g[i] * sys[i][k]; } }
        for i in 0..n {
            let (f, d) = &e.cands[i];
            let sc = taux * g[i] / (f.len().max(1) as f32).sqrt();
            for &x in f { for (w, a) in self.emb_y[x as usize * DV..(x as usize + 1) * DV].iter_mut().zip(&u) { *w -= sc * a; } }
            for (w, a) in self.w.iter_mut().zip(d) { *w -= taux * g[i] * a; }
        }
        let mut gx = vec![0f32; DV];
        for i in 0..DV { for j in 0..DV { gx[j] += self.p[i * DV + j] * v[i]; self.p[i * DV + j] -= taux * v[i] * sx[j]; } }
        let sc = taux / (e.tx.len().max(1) as f32).sqrt();
        for &x in &e.tx { for (w, a) in self.emb_x[x as usize * DV..(x as usize + 1) * DV].iter_mut().zip(&gx) { *w -= sc * a; } }
        self.aucune -= taux * g[n];
    }

    /// Apprend sur des énoncés préparés, avec l'indice du bon calcul (ou `None` s'il n'y en a pas).
    pub fn apprendre(ex: &[(Exemple, Option<usize>)], epoques: usize, taux: f32, graine: u64) -> Self {
        let mut m = Verificateur::nouveau(graine);
        let mut ordre: Vec<usize> = (0..ex.len()).collect();
        let mut hs = 0x9E37_79B9_7F4A_7C15u64 ^ graine;
        for _ in 0..epoques {
            for i in (1..ordre.len()).rev() { hs ^= hs << 13; hs ^= hs >> 7; hs ^= hs << 17; ordre.swap(i, (hs % (i as u64 + 1)) as usize); }
            for &i in &ordre { m.pas(&ex[i].0, ex[i].1, taux); }
        }
        m
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = ENTETE.to_vec();
        for v in [&self.emb_x, &self.emb_y, &self.p, &self.w] {
            o.extend((v.len() as u64).to_le_bytes());
            for x in v.iter() { o.extend(x.to_le_bytes()); }
        }
        o.extend(self.aucune.to_le_bytes());
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Option<Self> {
        let mut i = ENTETE.len();
        if o.get(..i)? != ENTETE { return None; }
        let mut un = || -> Option<Vec<f32>> {
            let n = u64::from_le_bytes(o.get(i..i + 8)?.try_into().ok()?) as usize;
            i += 8;
            let b = o.get(i..i + 4 * n)?;
            i += 4 * n;
            Some(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
        };
        let (emb_x, emb_y, p, w) = (un()?, un()?, un()?, un()?);
        let aucune = f32::from_le_bytes(o.get(i..i + 4)?.try_into().ok()?);
        (emb_x.len() == (1usize << BV) * DV && emb_y.len() == emb_x.len() && p.len() == DV * DV && w.len() == ND).then_some(Verificateur { emb_x, emb_y, p, w, aucune })
    }
}
