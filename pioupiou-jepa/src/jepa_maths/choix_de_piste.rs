// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le choix de piste du JEPA maths (09/12, « vérificateur » demandé par pioupiou jepa). Le comité propose ses pistes (calculs « +n0:c1 *r0:n1 ») ; le
//! vérificateur les reclasse, sans toucher au comité. Score d'une piste :
//! - une part JEPA : l'empreinte de l'énoncé (mots hachés) contre l'empreinte du calcul (étapes hachées) ;
//! - une part linéaire sur des traits croisés : mots autour de chaque nombre × l'opération qui s'en sert,
//!   constantes, nombre d'étapes, rang et part du comité.
//! Appris sur GSM8K et MathQA d'entraînement, où le recalcul exact dit quelles pistes sont justes (jamais un banc).

/// Taille des tables hachées.
pub const BITS_L: u32 = 20;
pub const BITS_Q: u32 = 16;
pub const BITS_P: u32 = 14;
/// Taille des empreintes.
pub const D: usize = 32;
const ENTETE: &[u8; 8] = b"VERIF001";

/// Les poids du vérificateur.
pub struct Verificateur {
    pub lin: Vec<f32>,
    pub eq: Vec<f32>,
    pub ep: Vec<f32>,
}

/// Une piste vue par le vérificateur.
pub struct Traits {
    /// Traits linéaires : (indice, valeur).
    pub lin: Vec<(u32, f32)>,
    /// Mots de l'énoncé (indices dans `eq`).
    pub q: Vec<u32>,
    /// Morceaux du calcul (indices dans `ep`).
    pub p: Vec<u32>,
}

fn hache(s: &str, bits: u32) -> u32 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    (h ^ (h >> 29)) as u32 & ((1u32 << bits) - 1)
}

fn mots(q: &str) -> Vec<String> {
    q.split_whitespace().map(|w| w.trim_matches(|c: char| !(c.is_alphanumeric() || c == '.' || c == '/' || c == '%')).trim_end_matches('.').to_lowercase()).filter(|w| !w.is_empty()).collect()
}

fn valeur_mot(w: &str) -> Option<f64> {
    let w = w.trim_start_matches('$').trim_end_matches('%').replace(',', "");
    if let Some((a, b)) = w.split_once('/') { let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?); return (b != 0.0).then(|| a / b); }
    w.parse().ok()
}

/// Les traits de chaque piste d'un énoncé (anglais, tel que lu par le comité). `pistes` : (calcul, masse, tous), dans l'ordre du comité.
pub fn traits(q: &str, nq: &[f64], pistes: &[(String, f32, bool)]) -> Vec<Traits> {
    let m = mots(q);
    let forme = |w: &str| if valeur_mot(w).is_some() { "#".to_string() } else { w.to_string() };
    // Les mots de l'énoncé, et les paires voisines.
    let mut tq: Vec<u32> = m.iter().map(|w| hache(&format!("m {}", forme(w)), BITS_Q)).collect();
    tq.extend(m.windows(2).map(|p| hache(&format!("b {} {}", forme(&p[0]), forme(&p[1])), BITS_Q)));
    // Où est chaque nombre du comité dans l'énoncé : ses mots voisins.
    let mut pris = vec![false; m.len()];
    let contexte: Vec<Vec<String>> = nq.iter().map(|v| {
        let k = (0..m.len()).find(|&k| !pris[k] && valeur_mot(&m[k]).is_some_and(|x| (x - v).abs() < 1e-9));
        match k {
            Some(k) => { pris[k] = true; let g = |d: isize| m.get((k as isize + d) as usize).map(|w| forme(w)).unwrap_or_else(|| "^".into()); vec![format!("g {}", g(-1)), format!("d {}", g(1)), format!("dd {} {}", g(1), g(2)), format!("gg {} {}", g(-2), g(-1))] }
            None => vec!["absent".into()],
        }
    }).collect();
    pistes.iter().enumerate().map(|(rang, (calcul, masse, tous))| {
        let mut lin: Vec<(u32, f32)> = Vec::new();
        let mut p: Vec<u32> = Vec::new();
        let mut ajoute = |s: String, lin: &mut Vec<(u32, f32)>| lin.push((hache(&s, BITS_L), 1.0));
        let etapes: Vec<&str> = calcul.split_whitespace().collect();
        let n = etapes.len();
        ajoute(format!("rang {}", rang.min(10)), &mut lin);
        ajoute(format!("pas {n}"), &mut lin);
        ajoute(format!("tous {tous}"), &mut lin);
        lin.push((hache("masse", BITS_L), masse.max(1e-6).ln() / 10.0));
        lin.push((hache("masse brute", BITS_L), *masse));
        let mut emplois = vec![0usize; nq.len()];
        for (k, e) in etapes.iter().enumerate() {
            let Some(o) = e.chars().next() else { continue };
            let Some((a, b)) = e[o.len_utf8()..].split_once(':') else { continue };
            let sorte = |t: &str| t.chars().next().unwrap_or('?');
            ajoute(format!("op {o}"), &mut lin);
            ajoute(format!("op {o} {} {}", sorte(a), sorte(b)), &mut lin);
            p.push(hache(&format!("op {o}"), BITS_P));
            p.push(hache(&format!("op {o} {} {}", sorte(a), sorte(b)), BITS_P));
            if k + 1 == n { ajoute(format!("fin {o}"), &mut lin); p.push(hache(&format!("fin {o}"), BITS_P)); }
            for (cote, t) in [("a", a), ("b", b)] {
                match sorte(t) {
                    'c' => { ajoute(format!("c {t} {o} {cote}"), &mut lin); p.push(hache(&format!("c {t} {o}"), BITS_P)); }
                    'n' => if let Some(i) = t[1..].parse::<usize>().ok().filter(|i| *i < nq.len()) {
                        emplois[i] += 1;
                        for c in &contexte[i] { ajoute(format!("{c} {o} {cote}"), &mut lin); }
                    },
                    'r' => if let Ok(j) = t[1..].parse::<usize>() { ajoute(format!("r recul {} {o}", k.saturating_sub(j).min(4)), &mut lin); },
                    _ => {}
                }
            }
        }
        ajoute(format!("non servis {}", emplois.iter().filter(|x| **x == 0).count().min(4)), &mut lin);
        ajoute(format!("doubles {}", emplois.iter().filter(|x| **x > 1).count().min(3)), &mut lin);
        Traits { lin, q: tq.clone(), p }
    }).collect()
}

impl Verificateur {
    pub fn nouveau(graine: u64) -> Self {
        let mut s = graine | 1;
        let mut alea = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 40) as f32 / (1u64 << 24) as f32 - 0.5 };
        let eq = (0..(1usize << BITS_Q) * D).map(|_| alea() * 0.1).collect();
        let ep = (0..(1usize << BITS_P) * D).map(|_| alea() * 0.1).collect();
        Verificateur { lin: vec![0.0; 1 << BITS_L], eq, ep }
    }

    fn empreinte(table: &[f32], idx: &[u32]) -> [f32; D] {
        let mut e = [0f32; D];
        if idx.is_empty() { return e; }
        for &i in idx { for (d, x) in e.iter_mut().enumerate() { *x += table[i as usize * D + d]; } }
        let k = 1.0 / (idx.len() as f32).sqrt();
        e.iter_mut().for_each(|x| *x *= k);
        e
    }

    /// Le score d'une piste.
    pub fn score(&self, t: &Traits) -> f32 {
        let l: f32 = t.lin.iter().map(|(i, v)| self.lin[*i as usize] * v).sum();
        let (eq, ep) = (Self::empreinte(&self.eq, &t.q), Self::empreinte(&self.ep, &t.p));
        l + eq.iter().zip(&ep).map(|(a, b)| a * b).sum::<f32>()
    }

    /// Un pas d'apprentissage sur un énoncé : `justes[i]` dit si la piste i redonne la bonne réponse.
    /// Renvoie la perte (−log de la part donnée aux pistes justes).
    pub fn apprendre(&mut self, traits: &[Traits], justes: &[bool], pas: f32, l2: f32) -> f32 {
        let s: Vec<f32> = traits.iter().map(|t| self.score(t)).collect();
        let mx = s.iter().cloned().fold(f32::MIN, f32::max);
        let e: Vec<f32> = s.iter().map(|x| (x - mx).exp()).collect();
        let z: f32 = e.iter().sum();
        let zj: f32 = e.iter().zip(justes).filter(|x| *x.1).map(|x| x.0).sum();
        if zj <= 0.0 { return 0.0; }
        for (k, t) in traits.iter().enumerate() {
            // d(−log zj/z)/ds_k = p_k − p_k|juste
            let g = e[k] / z - if justes[k] { e[k] / zj } else { 0.0 };
            if g.abs() < 1e-7 { continue; }
            for (i, v) in &t.lin { let w = &mut self.lin[*i as usize]; *w -= pas * (g * v + l2 * *w); }
            let (eq, ep) = (Self::empreinte(&self.eq, &t.q), Self::empreinte(&self.ep, &t.p));
            let (kq, kp) = (1.0 / (t.q.len().max(1) as f32).sqrt(), 1.0 / (t.p.len().max(1) as f32).sqrt());
            for &i in &t.q { for d in 0..D { self.eq[i as usize * D + d] -= pas * g * ep[d] * kq; } }
            for &i in &t.p { for d in 0..D { self.ep[i as usize * D + d] -= pas * g * eq[d] * kp; } }
        }
        -(zj / z).ln()
    }

    pub fn ecrire(&self, f: &std::path::Path) -> std::io::Result<()> {
        let mut o = ENTETE.to_vec();
        for t in [&self.lin, &self.eq, &self.ep] { for x in t.iter() { o.extend_from_slice(&x.to_le_bytes()); } }
        std::fs::write(f, o)
    }

    pub fn lire(f: &std::path::Path) -> Option<Self> {
        let mut o = std::fs::read(f).ok()?;
        if crate::coffre::est_chiffre_par_blocs(&o) { o = crate::coffre::dechiffrer_par_blocs(&o).ok()?; }
        let o = o.strip_prefix(ENTETE.as_slice())?;
        let (nl, nq, np) = (1usize << BITS_L, (1usize << BITS_Q) * D, (1usize << BITS_P) * D);
        if o.len() != (nl + nq + np) * 4 { return None; }
        let v: Vec<f32> = o.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        Some(Verificateur { lin: v[..nl].to_vec(), eq: v[nl..nl + nq].to_vec(), ep: v[nl + nq..].to_vec() })
    }
}
