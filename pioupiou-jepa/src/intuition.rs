// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! JEPA intuition (10/12) : à partir de la demande, prédire d'un coup le sens de la bonne réponse, puis prendre le
//! candidat le plus proche, avec une confiance. Ni calcul, ni recherche, ni transformeur.
//!
//! - **Encodeur** : une table de traits hachés (mots, débuts de mots, paires de mots), partagée entre la demande et la
//!   réponse ; le poids de chaque trait est appris avec la table et corrigé de sa fréquence.
//! - **Prédicteur** : sens de la demande → sens de la réponse (résidu à une couche cachée), norme 1.
//! - **Mélange appris** : l'avis de l'intuition s'ajoute à ceux des JEPA déjà en place ; les poids du mélange sont
//!   appris (aucune règle), et la part du premier candidat est la confiance.
//!
//! Coupé par `PIOUPIOU_SANS_INTUITION`.
use crate::faits::culture::{mots, norm};
use std::sync::OnceLock;

/// Cases de la table, taille d'un sens, couche cachée du prédicteur.
pub const BITS: u32 = 19;
pub const CASES: usize = 1 << BITS;
pub const D: usize = 96;
pub const K: usize = 384;
/// Avis mêlés pour un choix : phrase suivante, sens, choix appris, intuition.
pub const AVIS: usize = 4;
/// Les deux suites proposées à une question fermée (en anglais ; le français passe par le traducteur).
pub const OUI_NON: [&str; 2] = ["Yes, that is true.", "No, that is not true."];

pub fn fnv(t: &str) -> u32 {
    let h = t.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    (h ^ (h >> 32)) as u32
}

/// Le haché d'un mot (normalisé) et celui de son début (six lettres), s'il est plus long.
pub fn haches(m: &str) -> (u32, u32) {
    let h = fnv(m);
    let d = match m.char_indices().nth(6) {
        Some((k, _)) => fnv(&format!("{}*", &m[..k])),
        None => fnv(&format!("{m}*")),
    };
    (h, d)
}

pub fn paire(a: u32, b: u32) -> u32 {
    let h = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    (h ^ (h >> 29)) as u32
}

/// Les traits d'une suite de mots : le mot, son début, la paire avec le suivant.
pub fn traits_haches(m: &[(u32, u32)], sortie: &mut Vec<u32>) {
    let masque = CASES as u32 - 1;
    sortie.clear();
    for (i, &(h, d)) in m.iter().enumerate() {
        sortie.push(h & masque);
        sortie.push(d & masque);
        if let Some(&(s, _)) = m.get(i + 1) {
            sortie.push(paire(h, s) & masque);
        }
    }
}

pub fn traits(texte: &str) -> Vec<u32> {
    let n = norm(texte);
    let m: Vec<(u32, u32)> = mots(&n).iter().map(|x| haches(x.1)).collect();
    let mut s = Vec::new();
    traits_haches(&m, &mut s);
    s
}

/// Les poids appris.
pub struct Intuition {
    /// Table des traits (CASES × D).
    pub e: Vec<f32>,
    /// Correction de fréquence de chaque case.
    pub w: Vec<f32>,
    /// Prédicteur : W1 (K × D), b1 (K), W2 (D × K), b2 (D), α.
    pub p: Vec<f32>,
    /// Mélange des avis (deux options ; trois ou plus ; oui ou non sur un texte).
    pub m: [[f32; AVIS]; 3],
    /// Mélange des avis pour une question ouverte : voix du livre, intuition.
    pub o: [f32; 2],
}

pub const B1: usize = K * D;
pub const W2: usize = B1 + K;
pub const B2: usize = W2 + D * K;
pub const ALPHA: usize = B2 + D;

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    crate::preentrainement::dot(a, b)
}

pub fn unite(v: &mut [f32]) -> f32 {
    let n = dot(v, v).sqrt().max(1e-6);
    v.iter_mut().for_each(|x| *x /= n);
    n
}

impl Intuition {
    /// Le sens d'un texte (norme 1), d'après ses traits ; rien si aucun mot.
    pub fn encoder_traits(&self, t: &[u32]) -> Vec<f32> {
        let mut h = vec![0.0f32; D];
        for &f in t {
            let f = f as usize;
            let w = self.w[f];
            for (x, y) in h.iter_mut().zip(&self.e[f * D..(f + 1) * D]) {
                *x += w * y;
            }
        }
        unite(&mut h);
        h
    }

    /// Le sens prédit de la réponse (norme 1).
    pub fn predire(&self, x: &[f32]) -> Vec<f32> {
        let mut h = [0.0f32; K];
        for (j, hj) in h.iter_mut().enumerate() {
            *hj = (self.p[B1 + j] + dot(&self.p[j * D..(j + 1) * D], x)).max(0.0);
        }
        let mut y: Vec<f32> = (0..D).map(|i| x[i] + self.p[B2 + i] + dot(&self.p[W2 + i * K..W2 + (i + 1) * K], &h)).collect();
        unite(&mut y);
        y
    }

    /// L'accord de chaque candidat avec la réponse prédite (déjà multiplié par α).
    pub fn accords(&self, demande: &str, candidats: &[&str]) -> Vec<f32> {
        let z = self.predire(&self.encoder_traits(&traits(demande)));
        let a = self.p[ALPHA];
        candidats.iter().map(|c| a * dot(&z, &self.encoder_traits(&traits(c)))).collect()
    }

    /// Les poids, en octets : table sur 8 bits par case (échelle par ligne), le reste en f32.
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PINT2".to_vec();
        for v in [CASES, D, K] {
            o.extend((v as u32).to_le_bytes());
        }
        for f in 0..CASES {
            let l = &self.e[f * D..(f + 1) * D];
            let m = l.iter().fold(0.0f32, |m, x| m.max((x * self.w[f]).abs()));
            o.extend(m.to_le_bytes());
            o.extend(l.iter().map(|x| if m > 0.0 { (x * self.w[f] / m * 127.0).round() as i8 as u8 } else { 0 }));
        }
        for x in self.p.iter().chain(self.m.iter().flatten()).chain(&self.o) {
            o.extend(x.to_le_bytes());
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Option<Self> {
        let o = o.strip_prefix(b"PINT2")?;
        let f = |i: usize| f32::from_le_bytes(o[i..i + 4].try_into().unwrap());
        let n = |i: usize| u32::from_le_bytes(o[i..i + 4].try_into().unwrap()) as usize;
        let np = ALPHA + 1;
        if o.len() != 12 + CASES * (4 + D) + 4 * (np + 3 * AVIS + 2) || (n(0), n(4), n(8)) != (CASES, D, K) {
            return None;
        }
        let mut e = vec![0.0f32; CASES * D];
        for c in 0..CASES {
            let b = 12 + c * (4 + D);
            let m = f(b) / 127.0;
            for k in 0..D {
                e[c * D + k] = o[b + 4 + k] as i8 as f32 * m;
            }
        }
        let b = 12 + CASES * (4 + D);
        let r: Vec<f32> = (0..np + 3 * AVIS + 2).map(|k| f(b + 4 * k)).collect();
        let mut m = [[0.0; AVIS]; 3];
        for (k, x) in r[np..np + 3 * AVIS].iter().enumerate() {
            m[k / AVIS][k % AVIS] = *x;
        }
        Some(Intuition { e, w: vec![1.0; CASES], p: r[..np].to_vec(), m, o: [r[np + 3 * AVIS], r[np + 3 * AVIS + 1]] })
    }
}

/// softmax(x).
pub fn parts(x: &[f32]) -> Vec<f32> {
    let m = x.iter().copied().fold(f32::MIN, f32::max);
    let e: Vec<f32> = x.iter().map(|v| (v - m).exp()).collect();
    let s: f32 = e.iter().sum();
    e.iter().map(|v| v / s.max(1e-9)).collect()
}

/// Les avis mêlés : somme pondérée (poids appris) des logarithmes des parts. La part du premier est la confiance.
pub fn meler(poids: &[f32], avis: &[Vec<f32>]) -> Vec<f32> {
    let n = avis.first().map_or(0, Vec::len);
    let s: Vec<f32> = (0..n).map(|i| poids.iter().zip(avis).map(|(w, a)| w * a[i].max(1e-6).ln()).sum()).collect();
    parts(&s)
}

/// L'intuition installée (`poids-preentraines/intuition.bin`, ou `PIOUPIOU_INTUITION`).
pub fn installee() -> Option<&'static Intuition> {
    static I: OnceLock<Option<Intuition>> = OnceLock::new();
    if std::env::var_os("PIOUPIOU_SANS_INTUITION").is_some() {
        return None;
    }
    I.get_or_init(|| {
        let c = std::env::var_os("PIOUPIOU_INTUITION").map_or_else(|| crate::dossier_poids().join("poids-preentraines/intuition.bin"), Into::into);
        Intuition::depuis_octets(&crate::coffre::ouvrir(&std::fs::read(c).ok()?).ok()?)
    })
    .as_ref()
}
