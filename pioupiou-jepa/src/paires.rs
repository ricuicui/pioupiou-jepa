// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Classer une paire de phrases (« la première entraîne-t-elle la seconde ? », « disent-elles la
//! même chose ? ») : régression logistique sur ce que les deux phrases partagent (mots, paires de
//! mots dans le même ordre, nombres, négations), ce que l'une a en plus, et la proximité de leur
//! sens (encodeur pré-entraîné). Appris sur des paires annotées (XNLI, PAWS-X).

use crate::preentrainement::{EncodeurSens, Sens};
use std::collections::HashSet;

const BITS: u32 = 18;
const H: usize = 1 << BITS;

pub struct ClasseurPaires {
    pub etiquettes: Vec<String>,
    pub w: Vec<f32>,
}

fn mots(t: &str) -> Vec<String> {
    t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect()
}

fn hacher(s: &str) -> usize {
    (s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) as usize) & (H - 1)
}

fn lcs(a: &[String], b: &[String]) -> usize {
    let mut d = vec![0usize; b.len() + 1];
    for x in a {
        let mut prec = 0;
        for (j, y) in b.iter().enumerate() {
            let t = d[j + 1];
            d[j + 1] = if x == y { prec + 1 } else { d[j + 1].max(d[j]) };
            prec = t;
        }
    }
    d[b.len()]
}

const NEGATIONS: &[&str] = &["ne", "pas", "jamais", "aucun", "aucune", "rien", "non", "personne", "not", "no", "never", "nothing", "nobody", "none", "n"];

fn traits(a: &str, b: &str, sens: Option<&EncodeurSens>) -> Vec<(usize, f32)> {
    let (ma, mb) = (mots(a), mots(b));
    let (sa, sb): (HashSet<&String>, HashSet<&String>) = (ma.iter().collect(), mb.iter().collect());
    let commun = sa.intersection(&sb).count() as f32;
    let seau = |x: f32| (x * 10.0).round() as i32;
    let rb = commun / sb.len().max(1) as f32;
    let ra = commun / sa.len().max(1) as f32;
    let ordre = lcs(&ma, &mb) as f32 / ma.len().min(mb.len()).max(1) as f32;
    let bigrammes = |m: &[String]| -> HashSet<String> { m.windows(2).map(|w| format!("{} {}", w[0], w[1])).collect() };
    let (ba, bb) = (bigrammes(&ma), bigrammes(&mb));
    let rbig = ba.intersection(&bb).count() as f32 / bb.len().max(1) as f32;
    let neg = |s: &HashSet<&String>| s.iter().any(|m| NEGATIONS.contains(&m.as_str()));
    let nombres = |m: &[String]| -> HashSet<String> { m.iter().filter(|x| x.chars().all(|c| c.is_ascii_digit())).cloned().collect() };
    let mut f: Vec<String> = vec![
        "biais".into(),
        format!("rb{}", seau(rb)),
        format!("ra{}", seau(ra)),
        format!("ordre{}", seau(ordre)),
        format!("big{}", seau(rbig)),
        format!("ecart_ordre{}", seau(rb - ordre)),
        format!("ecart_big{}", seau(rb - rbig)),
        format!("long{}", ((mb.len() as f32 / ma.len().max(1) as f32) * 4.0).round() as i32),
        format!("neg{}{}", u8::from(neg(&sa)), u8::from(neg(&sb))),
        format!("nombres_egaux{}", u8::from(nombres(&ma) == nombres(&mb))),
        format!("identiques{}", u8::from(ma == mb)),
    ];
    // Les mots en plus de chaque côté (l'hypothèse ajoute « jamais », « tous »…).
    for m in sb.difference(&sa).take(20) {
        f.push(format!("+b{m}"));
    }
    for m in sa.difference(&sb).take(20) {
        f.push(format!("+a{m}"));
    }
    let mut t: Vec<(usize, f32)> = f.iter().map(|s| (hacher(s), 1.0)).collect();
    if let Some(e) = sens {
        let (va, vb) = (e.sens(a), e.sens(b));
        let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let cos = va.iter().zip(&vb).map(|(x, y)| x * y).sum::<f32>() / (n(&va) * n(&vb));
        t.push((hacher(&format!("cos{}", seau(cos))), 1.0));
        t.push((hacher("cos_brut"), cos));
    }
    t
}

impl ClasseurPaires {
    fn scores(&self, t: &[(usize, f32)]) -> Vec<f32> {
        let k = self.etiquettes.len();
        let mut s: Vec<f32> = (0..k).map(|c| t.iter().map(|&(i, v)| self.w[c * H + i] * v).sum()).collect();
        let max = s.iter().cloned().fold(f32::MIN, f32::max);
        let mut z = 0.0;
        for x in s.iter_mut() {
            *x = (*x - max).exp();
            z += *x;
        }
        s.iter_mut().for_each(|x| *x /= z);
        s
    }

    pub fn predire(&self, a: &str, b: &str, sens: Option<&EncodeurSens>) -> String {
        let p = self.scores(&traits(a, b, sens));
        let i = (0..p.len()).max_by(|&x, &y| p[x].total_cmp(&p[y])).unwrap();
        self.etiquettes[i].clone()
    }

    pub fn apprendre(exemples: &[(String, String, String)], sens: Option<&EncodeurSens>, epoques: usize) -> ClasseurPaires {
        let mut etiquettes: Vec<String> = exemples.iter().map(|e| e.2.clone()).collect();
        etiquettes.sort();
        etiquettes.dedup();
        let mut c = ClasseurPaires { w: vec![0.0; etiquettes.len() * H], etiquettes };
        let donnees: Vec<(Vec<(usize, f32)>, usize)> = crate::parallele::en_parallele(exemples, |(a, b, _)| (traits(a, b, sens), 0)).into_iter().zip(exemples).map(|((t, _), e)| (t, c.etiquettes.binary_search(&e.2).unwrap())).collect();
        let mut ordre: Vec<usize> = (0..donnees.len()).collect();
        let mut hasard = 0x9e37_79b9_7f4a_7c15u64;
        for ep in 0..epoques {
            for i in (1..ordre.len()).rev() {
                hasard ^= hasard << 13;
                hasard ^= hasard >> 7;
                hasard ^= hasard << 17;
                ordre.swap(i, (hasard % (i as u64 + 1)) as usize);
            }
            let pas = 0.3 / (1.0 + ep as f32 * 0.3);
            for &k in &ordre {
                let (t, y) = &donnees[k];
                let p = c.scores(t);
                for (cl, &q) in p.iter().enumerate() {
                    let g = q - f32::from(u8::from(cl == *y));
                    for &(i, v) in t {
                        c.w[cl * H + i] -= pas * (g * v + 1e-5 * c.w[cl * H + i]);
                    }
                }
            }
        }
        c
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PPAI1".to_vec();
        o.extend((self.etiquettes.len() as u32).to_le_bytes());
        for e in &self.etiquettes {
            o.extend((e.len() as u32).to_le_bytes());
            o.extend(e.as_bytes());
        }
        for &x in &self.w {
            o.extend(crate::preentrainement::vers_f16(x).to_le_bytes());
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<ClasseurPaires, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..5) != Some(b"PPAI1".as_slice()) {
            return Err("fichier de classeur de paires inconnu".into());
        }
        let lire = |i: usize| -> Result<usize, String> { Ok(u32::from_le_bytes(o.get(i..i + 4).ok_or("tronqué")?.try_into().unwrap()) as usize) };
        let n = lire(5)?;
        let mut i = 9;
        let mut etiquettes = Vec::new();
        for _ in 0..n {
            let l = lire(i)?;
            etiquettes.push(String::from_utf8_lossy(o.get(i + 4..i + 4 + l).ok_or("tronqué")?).into_owned());
            i += 4 + l;
        }
        let w: Vec<f32> = o[i..].chunks_exact(2).map(|c| crate::preentrainement::depuis_f16(u16::from_le_bytes([c[0], c[1]]))).collect();
        if w.len() != n * H {
            return Err("tronqué".into());
        }
        Ok(ClasseurPaires { etiquettes, w })
    }
}
