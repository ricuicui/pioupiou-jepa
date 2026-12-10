// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le prédicteur du JEPA maths : le sens de chaque valeur (encodeur appris), l'état, la note de chaque
//! étape « x op y » et de « fin », la recherche en faisceau, et les poids enregistrés.

use super::lecture::Val;
use super::reglage;

pub(super) const D: usize = 128;
pub(super) const BITS: u32 = 18;
/// 09/12 : ⌈ et ⌊ (division arrondie au-dessus, au-dessous), % (reste), C (combinaisons), P (arrangements ;
/// P n n = n!), G (PGCD), L (PPCM). Les poids d'avant n'ont que les cinq premières.
pub(super) const OPS: [char; 12] = ['+', '-', '*', '/', '^', '⌈', '⌊', '%', 'C', 'P', 'G', 'L'];
/// Les constantes ; π, 180 et 360 ajoutées le 04/12 (aires, angles, cercles). Un modèle plus ancien n'en a que 14 :
/// son nombre de constantes est celui de son fichier (voir nb_c).
pub(super) const CONSTANTES: [f64; 17] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 10.0, 12.0, 24.0, 52.0, 60.0, 100.0, 0.5, std::f64::consts::PI, 180.0, 360.0];
thread_local! { static NB_C: std::cell::Cell<usize> = const { std::cell::Cell::new(CONSTANTES.len()) }; }
/// Le nombre de constantes du modèle en cours (14 pour les modèles d'avant le 04/12).
pub(super) fn nb_c() -> usize { NB_C.with(|n| n.get()) }
/// Le nombre de constantes, recopié dans un autre fil (04/12, apprentissage sur plusieurs cœurs).
pub(super) fn fixer_nb_c(c: usize) { NB_C.with(|n| n.set(c)); }
/// Le modèle en cours : ses constantes.
pub(super) fn regler_modele(m: &Modele) { NB_C.with(|n| n.set(m.consts.len().min(CONSTANTES.len()))); }
pub(super) const PAS_MAX: usize = 8;
pub(super) const E: usize = 3 * D + PAS_MAX + 1 + 4;

pub(super) struct Probleme { pub(super) k: usize, pub(super) att: f64, pub(super) etat: Vec<u32>, pub(super) nq: Vec<(f64, Vec<u32>)>, pub(super) gold: Vec<(usize, Val, Val)>, pub(super) entre: std::sync::Arc<Vec<Vec<u32>>>, pub(super) cst: std::sync::Arc<Vec<Vec<u32>>>, pub(super) desc: std::sync::Arc<super::lecture::Description> }

/// `etat_v` : quatre vecteurs appris ajoutés au sens d'une valeur : déjà utilisée, dernier résultat,
/// un résultat, une constante (ce que la valeur est dans le calcul, pas dans le texte).
pub struct Modele { pub(super) w1: Vec<f32>, pub(super) emb: Vec<f32>, pub(super) lignes: Option<Lignes>, pub(super) a: Vec<Vec<f32>>, pub(super) b: Vec<Vec<f32>>, pub(super) fin: Vec<f32>, pub(super) consts: Vec<Vec<f32>>, pub(super) etat_v: Vec<Vec<f32>>, pub(super) c: Vec<Vec<f32>>, pub(super) wr: Vec<Vec<f32>>, pub(super) we: Vec<Vec<f32>>, pub(super) op_v: Vec<Vec<f32>> }
pub(super) const K: usize = 14;
/// Traits du résultat de « x op y » : ce qu'un calcul sensé donne rarement.
pub(super) fn traits_r(p: &Probleme, vals: &[(f64, Vec<f32>, Option<usize>)], o: usize, x: usize, y: usize) -> [f32; K] { traits_r_max(p, vals, o, x, y, plus_grand(p)) }
/// Le plus grand nombre de l'énoncé (au moins 1), calculé une fois pour toutes les paires.
fn plus_grand(p: &Probleme) -> f64 { p.nq.iter().map(|v| v.0).fold(1.0, f64::max) }
fn traits_r_max(p: &Probleme, vals: &[(f64, Vec<f32>, Option<usize>)], o: usize, x: usize, y: usize, mx: f64) -> [f32; K] {
    let mut f = [0f32; K];
    let Some(r) = appliquer(o, vals[x].0, vals[y].0) else { f[9] = 1.0; return f };
    f[0] = (r < 0.0) as u8 as f32;
    f[1] = ((r - r.round()).abs() > 1e-6) as u8 as f32;
    f[2] = (r == 0.0) as u8 as f32;
    f[3] = (x == y) as u8 as f32;
    f[4] = p.nq.iter().any(|v| (v.0 - r).abs() < 1e-9) as u8 as f32;
    f[5] = (r.abs() > 10.0 * mx) as u8 as f32;
    f[6] = ((r.abs() + 1.0).log10() / 4.0) as f32;
    f[7] = ((vals[x].0 - vals[y].0).abs() < 1e-9) as u8 as f32;
    f[8] = (r.abs() > 1e6) as u8 as f32;
    f[10] = ((r - r.round()).abs() < 1e-9 && (r.round() as i64) % 5 == 0) as u8 as f32;
    f[11] = CONSTANTES.iter().any(|c| (c - r).abs() < 1e-9) as u8 as f32;
    f[12] = (r > 0.0 && r < 1.0) as u8 as f32;
    f[13] = vals[p.nq.len() + nb_c()..].iter().any(|v| (v.0 - r).abs() < 1e-9) as u8 as f32;
    f
}
/// Les notes ajoutées par le lien entre x et y et par les traits du résultat, pour l'opération o.
/// Rend aussi C e_y et Cᵀ e_x (pour l'apprentissage).
/// Le poids de chaque trait du résultat : W_k · h (mode 2) ou la seule colonne du biais (mode 1).
pub(super) fn poids_r(m: &Modele, o: usize, s: &[f32]) -> Vec<f32> {
    (0..K).map(|k| { let l = &m.wr[o][k * (H + 1)..(k + 1) * (H + 1)]; if reglage().traits_r == 2 { l.iter().zip(s).map(|(a, b)| a * b).sum() } else { l[H] } }).collect()
}
pub(super) fn ajout(m: &Modele, p: &Probleme, vals: &[(f64, Vec<f32>, Option<usize>)], o: usize, s: &[f32], apprendre: bool) -> (Vec<f32>, Vec<Vec<f32>>, Vec<Vec<f32>>) {
    let n = vals.len();
    let mut t = vec![0f32; n * n];
    let (mut ce, mut cte) = (Vec::new(), Vec::new());
    if reglage().paire {
        let c = &m.c[o];
        // v18 : produits en 8 voies (vectorisés) ; Cᵀ e en parcourant C ligne par ligne, et seulement pour apprendre.
        // 30/11 : modèle figé (GEL) : C e ne dépend que de e, il est gardé d'une piste à l'autre (mêmes bits).
        let produit = |e: &[f32]| (0..D).map(|i| dot(&c[i * D..(i + 1) * D], e)).collect::<Vec<f32>>();
        if apprendre && cfg!(feature = "accelerer") {
            // 04/12 : produits de matrices (Accelerate) pour l'apprentissage : C E, Cᵀ E et les notes E (C E)ᵀ.
            let e: Vec<f32> = vals.iter().flat_map(|v| v.1.iter().copied()).collect();
            let (mut cef, mut ctef) = (vec![0f32; n * D], vec![0f32; n * D]);
            super::matrices::gemm(false, true, n, D, D, 1.0, &e, c, 0.0, &mut cef);
            super::matrices::gemm(false, false, n, D, D, 1.0, &e, c, 0.0, &mut ctef);
            super::matrices::gemm(false, true, n, n, D, 1.0, &e, &cef, 1.0, &mut t);
            ce = cef.chunks(D).map(|x| x.to_vec()).collect();
            cte = ctef.chunks(D).map(|x| x.to_vec()).collect();
        } else {
        ce = if !apprendre && GEL.with(|g| g.get()) { vals.iter().enumerate().map(|(i, v)| produit_garde(o, i, &v.1, &produit)).collect() } else { vals.iter().map(|v| produit(&v.1)).collect() };
        if apprendre { cte = vals.iter().map(|v| { let mut r = vec![0f32; D]; for i in 0..D { let e = v.1[i]; if e == 0.0 { continue; } for (a, b) in r.iter_mut().zip(&c[i * D..(i + 1) * D]) { *a += e * b; } } r }).collect(); }
        for x in 0..n { for y in 0..n { t[x * n + y] += dot(&vals[x].1, &ce[y]); } }
        }
    }
    if reglage().traits_r > 0 {
        let u = poids_r(m, o, s);
        let mx = plus_grand(p);
        for x in 0..n { for y in 0..n { t[x * n + y] += traits_r_max(p, vals, o, x, y, mx).iter().zip(&u).map(|(a, b)| a * b).sum::<f32>(); } }
    }
    if reglage().entre {
        let nq = p.nq.len();
        for x in 0..nq { for y in 0..nq {
            let f = &p.entre[x * nq + y];
            if f.is_empty() { continue; }
            let sc = 1.0 / (f.len() as f32).sqrt();
            t[x * n + y] += f.iter().map(|&i| m.we[o][i as usize]).sum::<f32>() * sc;
        } }
    }
    (t, ce, cte)
}

pub(super) fn somme(m: &Modele, f: &[u32]) -> Vec<f32> {
    let mut v = vec![0f32; D];
    let s = 1.0 / (f.len().max(1) as f32).sqrt();
    if let Some(l) = &m.lignes {
        // Un seul verrou de lecture par somme ; s'il manque une ligne, la somme est refaite avec le disque.
        if let Ok(c) = l.lues.read() && f.iter().all(|x| match c.get(x) { Some(e) => { for (a, b) in v.iter_mut().zip(e.iter()) { *a += s * b; } true } None => false }) { return v; }
        v.fill(0.0);
        for &x in f { let e = l.ligne(x); for (a, b) in v.iter_mut().zip(e.iter()) { *a += s * b; } }
        return v;
    }
    for &x in f { for (a, b) in v.iter_mut().zip(&m.emb[x as usize * D..(x as usize + 1) * D]) { *a += s * b; } }
    v
}

/// La table des traits lue sur le disque, une ligne à la fois (01/12) : sur 140 Mo par modèle, une question
/// n'en lit qu'une petite partie. Les lignes déjà lues sont gardées, jusqu'à [`LIGNES_GARDEES`] par modèle.
/// Fichier compact : `compact` = (lignes écrites, triées ; état du tirage au début de chaque ligne).
pub(super) struct Lignes { fichier: crate::coffre::Fichier, debut: u64, lues: std::sync::RwLock<std::collections::HashMap<u32, std::sync::Arc<[f32]>>>, compact: Option<(Vec<u32>, std::sync::Arc<Vec<u64>>)> }
/// 8 192 lignes de 512 octets : environ 4 Mo par modèle.
const LIGNES_GARDEES: usize = 8192;
pub(super) const ENTETE_COMPACT: &[u8] = b"JEPAMATHC1\n";

/// L'état du tirage au hasard de la table (celui d'`apprendre` : la table est tirée en premier) au début de
/// chaque ligne, pour une graine : 2 Mo, calculé une fois et partagé par les modèles de même graine.
pub(super) fn etats_de_depart(graine: u64) -> std::sync::Arc<Vec<u64>> {
    static FAITS: std::sync::Mutex<Vec<(u64, std::sync::Arc<Vec<u64>>)>> = std::sync::Mutex::new(Vec::new());
    if let Ok(f) = FAITS.lock() && let Some((_, e)) = f.iter().find(|x| x.0 == graine) { return e.clone(); }
    let mut hs = 0x9e3779b97f4a7c15u64 ^ graine.wrapping_mul(0x9E3779B97F4A7C15);
    let mut e = Vec::with_capacity(1 << BITS);
    for _ in 0..1usize << BITS {
        e.push(hs);
        for _ in 0..D { hs ^= hs << 13; hs ^= hs >> 7; hs ^= hs << 17; }
    }
    let e = std::sync::Arc::new(e);
    if let Ok(mut f) = FAITS.lock() { f.push((graine, e.clone())); }
    e
}
/// La ligne `x` telle que tirée au départ (même formule que `normal` dans `apprendre`).
pub(super) fn ligne_de_depart(etats: &[u64], x: u32) -> Vec<f32> {
    let mut hs = etats[x as usize];
    (0..D).map(|_| { hs ^= hs << 13; hs ^= hs >> 7; hs ^= hs << 17; ((hs >> 11) as f32 / (1u64 << 53) as f32 - 0.5) * 0.2 }).collect()
}
impl Lignes {
    fn ligne(&self, x: u32) -> std::sync::Arc<[f32]> {
        if let Some(l) = self.lues.read().ok().and_then(|c| c.get(&x).cloned()) { return l; }
        let mut o = vec![0u8; D * 4];
        let place = match &self.compact {
            None => Some(x as u64),
            Some((ix, etats)) => match ix.binary_search(&x) { Ok(j) => Some(j as u64), Err(_) => { if (x as usize) >= etats.len() { return vec![f32::NAN; D].into(); } let l: std::sync::Arc<[f32]> = ligne_de_depart(etats, x).into(); if let Ok(mut c) = self.lues.write() { if c.len() >= LIGNES_GARDEES { c.clear(); } c.insert(x, l.clone()); } return l; } },
        };
        let lu = place.is_some_and(|p| self.fichier.lire(self.debut + p * (D * 4) as u64, &mut o));
        // Disque illisible : « pas un nombre » partout, donc aucune réponse n'est assez sûre (jamais une fausse).
        if !lu { return vec![f32::NAN; D].into(); }
        let l: std::sync::Arc<[f32]> = o.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if let Ok(mut c) = self.lues.write() { if c.len() >= LIGNES_GARDEES { c.clear(); } c.insert(x, l.clone()); }
        l
    }
}
pub(super) fn norme(v: &mut [f32]) { let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9); for x in v.iter_mut() { *x /= n; } }
/// Chaque ligne de `w` par `s`. 10/12 (vitesse) : quatre lignes à la fois, chacune avec les mêmes additions que [`dot`]
/// (mêmes bits) ; seules, elles attendaient la fin de chaque addition.
pub(super) fn mat_vec(w: &[f32], s: &[f32]) -> Vec<f32> { let l: Vec<&[f32]> = w.chunks_exact(s.len()).collect(); dots(&l, s) }
/// `dot(l, s)` pour chaque ligne l, au bit près.
pub(super) fn dots(lignes: &[&[f32]], s: &[f32]) -> Vec<f32> {
    let mut r = Vec::with_capacity(lignes.len());
    let mut quatre = lignes.chunks_exact(4);
    let (pleins, n) = (s.len() / 8, s.len());
    for l in &mut quatre {
        let (a, b, c, d) = (&l[0][..n], &l[1][..n], &l[2][..n], &l[3][..n]);
        let mut acc = [[0f32; 8]; 4];
        for j in 0..pleins {
            let y = &s[j * 8..j * 8 + 8];
            for (t, x) in acc.iter_mut().zip([&a[j * 8..j * 8 + 8], &b[j * 8..j * 8 + 8], &c[j * 8..j * 8 + 8], &d[j * 8..j * 8 + 8]]) {
                for k in 0..8 { t[k] += x[k] * y[k]; }
            }
        }
        for (t, x) in acc.iter().zip([a, b, c, d]) {
            let mut v: f32 = t.iter().sum();
            for (p, q) in x[pleins * 8..].iter().zip(&s[pleins * 8..]) { v += p * q; }
            r.push(v);
        }
    }
    r.extend(quatre.remainder().iter().map(|l| dot(l, s)));
    r
}
/// Produit scalaire en 8 voies (le compilateur le vectorise).
pub(super) fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (x, y) in ca.zip(cb) { for k in 0..8 { acc[k] += x[k] * y[k]; } }
    let mut s: f32 = acc.iter().sum();
    for (x, y) in ra.iter().zip(rb) { s += x * y; }
    s
}
/// La couche cachée du prédicteur : h = relu(W1 s), plus un 1 pour le biais.
pub(super) const H: usize = 512;
pub(super) fn couche(m: &Modele, s: &[f32]) -> Vec<f32> {
    let mut h: Vec<f32> = mat_vec(&m.w1, s).into_iter().map(|x| x.max(0.0)).collect();
    h.push(1.0);
    h
}
pub(super) fn appliquer(o: usize, x: f64, y: f64) -> Option<f64> {
    let r = match o {
        0 => x + y,
        1 => x - y,
        2 => x * y,
        3 => { if y == 0.0 { return None } x / y }
        // La puissance (04/12) : un exposant raisonnable (au plus 12, entier si la base est négative), jamais d'énormité.
        4 => { if y.abs() > 12.0 || (x < 0.0 && (y - y.round()).abs() > 1e-9) { return None } let r = x.powf(y); if r.abs() > 1e12 { return None } r }
        // 09/12 (objectif maths 80) : les opérations courantes des problèmes d'école, apprises comme les autres.
        // Un modèle n'essaie que les opérations de ses poids (`m.a.len()`) : ceux d'avant n'en voient que cinq.
        5 | 6 => { if y <= 0.0 || x < 0.0 { return None } let q = x / y; if (q - q.round()).abs() < 1e-9 { q.round() } else if o == 5 { q.ceil() } else { q.floor() } }
        _ => {
            let (a, b) = (entier(x)?, entier(y)?);
            match o {
                7 => { if b == 0 { return None } (a % b) as f64 }
                8 | 9 => { if b > a || a > 1000 { return None } let mut r = 1f64; for i in 0..b { r = if o == 8 { r * (a - i) as f64 / (i + 1) as f64 } else { r * (a - i) as f64 }; if r > 1e12 { return None } } r.round() }
                10 | 11 => { if a == 0 || b == 0 { return None } let g = pgcd(a, b); if o == 10 { g as f64 } else { let l = (a / g) as f64 * b as f64; if l > 1e12 { return None } l } }
                _ => return None,
            }
        }
    };
    r.is_finite().then_some(r)
}

/// Un entier positif ou nul (à l'arrondi près), pour les opérations sur les entiers.
fn entier(x: f64) -> Option<u64> { (x >= 0.0 && x < 1e12 && (x - x.round()).abs() < 1e-9).then(|| x.round() as u64) }
fn pgcd(a: u64, b: u64) -> u64 { if b == 0 { a } else { pgcd(b, a % b) } }

#[cfg(test)]
mod tests_operations {
    use super::{appliquer, OPS};
    #[test]
    fn les_operations_d_ecole() {
        let f = |c: char, x: f64, y: f64| appliquer(OPS.iter().position(|o| *o == c).unwrap(), x, y);
        assert_eq!(f('⌈', 300.0, 24.0), Some(13.0));
        assert_eq!(f('⌈', 48.0, 12.0), Some(4.0));
        assert_eq!(f('⌊', 150.0, 25.0), Some(6.0));
        assert_eq!(f('⌊', 1000.0, 3.0), Some(333.0));
        assert_eq!(f('%', 17.0, 5.0), Some(2.0));
        assert_eq!(f('C', 10.0, 3.0), Some(120.0));
        assert_eq!(f('P', 7.0, 7.0), Some(5040.0));
        assert_eq!(f('P', 5.0, 2.0), Some(20.0));
        assert_eq!(f('G', 12.0, 18.0), Some(6.0));
        assert_eq!(f('L', 12.0, 18.0), Some(36.0));
        assert_eq!(f('C', 3.0, 5.0), None);
        assert_eq!(f('%', 2.5, 2.0), None);
    }
}

// Les valeurs disponibles : (valeur, sens, traits d'où vient le sens si c'est un nombre de l'énoncé).
thread_local! { pub(super) static UTILISEES: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) }; }
/// Les drapeaux de chaque valeur : (déjà utilisée, dernier résultat, résultat, constante).
pub(super) fn drapeaux(p: &Probleme, n: usize, nres: usize) -> Vec<[bool; 4]> {
    let u = UTILISEES.with(|x| x.borrow().clone());
    (0..n).map(|i| {
        let res = i >= p.nq.len() + nb_c();
        [u.contains(&i), res && i + 1 == n && nres > 0, res, i >= p.nq.len() && !res]
    }).collect()
}
pub(super) fn valeurs(m: &Modele, p: &Probleme, res: &[(f64, Vec<f32>)]) -> Vec<(f64, Vec<f32>, Option<usize>)> {
    let mut v: Vec<(f64, Vec<f32>, Option<usize>)> = p.nq.iter().enumerate().map(|(i, (x, f))| (*x, somme_c(m, f), Some(i))).collect();
    v.extend(CONSTANTES.iter().zip(&m.consts).enumerate().map(|(i, (c, e))| {
        let mut e = e.clone();
        if !p.cst[i].is_empty() { for (a, b) in e.iter_mut().zip(somme_c(m, &p.cst[i])) { *a += b; } }
        (*c, e, None)
    }));
    v.extend(res.iter().map(|(x, e)| (*x, e.clone(), None)));
    if super::enc('u') {
        let debut = p.nq.len() + nb_c();
        for (j, f) in descriptions_faites(p).iter().enumerate().take(res.len()) { if !f.is_empty() { for (a, b) in v[debut + j].1.iter_mut().zip(somme(m, f)) { *a += b; } } }
    }
    if reglage().structure {
        let n = v.len();
        for (i, d) in drapeaux(p, n, res.len()).iter().enumerate() {
            for (k, &on) in d.iter().enumerate() { if on { for (a, b) in v[i].1.iter_mut().zip(&m.etat_v[k]) { *a += b; } } }
        }
    }
    v
}
/// v20 (`u`) : les traits qui décrivent chaque résultat de la piste en cours, et celle du dernier.
pub(super) fn descriptions_faites(p: &Probleme) -> Vec<Vec<u32>> {
    if !super::enc('u') { return Vec::new(); }
    UTILISEES.with(|u| RES_OPS.with(|r| super::lecture::decrire(&p.desc, &u.borrow(), &r.borrow())))
}
pub(super) fn derniere_description(p: &Probleme) -> Option<Vec<u32>> { descriptions_faites(p).pop().filter(|f| !f.is_empty()) }
pub(super) fn indice(v: &Val, p: &Probleme) -> usize { match v { Val::N(i) => *i, Val::C(i) => p.nq.len() + i, Val::R(i) => p.nq.len() + nb_c() + i } }
pub(super) fn etat(m: &Modele, p: &Probleme, res: &[(f64, Vec<f32>)], pas: usize) -> Vec<f32> {
    let mut s = somme_c(m, &p.etat);
    if let Some(f) = derniere_description(p) { for (a, b) in s.iter_mut().zip(somme(m, &f)) { *a += b; } }
    let mut r = vec![0f32; D];
    for (_, e) in res { for (a, b) in r.iter_mut().zip(e) { *a += b; } }
    if !res.is_empty() { norme(&mut r); }
    s.extend(r);
    // Les nombres de l'énoncé qui n'ont pas encore servi (leur sens moyen).
    let u = UTILISEES.with(|x| x.borrow().clone());
    let mut reste = vec![0f32; D];
    let mut nr = 0;
    for (i, (_, f)) in p.nq.iter().enumerate() {
        if !u.contains(&i) { nr += 1; for (a, b) in reste.iter_mut().zip(somme_c(m, f)) { *a += b; } }
    }
    if nr > 0 { norme(&mut reste); }
    s.extend(reste);
    let mut nb = [0f32; 4];
    nb[nr.min(3)] = 1.0;
    s.extend(nb);
    let mut un = vec![0f32; PAS_MAX];
    un[pas.min(PAS_MAX - 1)] = 1.0;
    s.extend(un);
    s.push(1.0);
    s
}
pub(super) fn resultat(m: &Modele, vals: &[(f64, Vec<f32>, Option<usize>)], o: usize, x: usize, y: usize) -> Option<(f64, Vec<f32>)> {
    let v = appliquer(o, vals[x].0, vals[y].0)?;
    let mut e: Vec<f32> = vals[x].1.iter().zip(&vals[y].1).map(|(a, b)| a + b).collect();
    norme(&mut e);
    // v17 : `RES_OP=1` : le sens du résultat porte une marque apprise de son opération.
    if reglage().res_op { for (a, b) in e.iter_mut().zip(&m.op_v[o]) { *a += b; } }
    Some((v, e))
}
thread_local! { pub(super) static RES_OPS: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) }; }

/// 10/12 (vitesse) : pendant une recherche, les nombres de l'énoncé et les constantes ne changent pas d'une piste à l'autre,
/// sauf la marque « déjà utilisée ». Les notes de leurs paires sont donc gardées ; seules les paires avec un résultat sont
/// recalculées. Mêmes opérations dans le même ordre : mêmes bits. Ouverte par `d_un_modele` seulement (poids figés).
pub(super) struct Base {
    nb: usize,
    /// Par opération : e_x · C e_y, pour chaque valeur non utilisée puis utilisée (« pas un nombre » : pas encore calculé).
    paires: Vec<Vec<f32>>,
    /// Par opération : le résultat de « x op y » et la note de ses traits, sans le dernier (« déjà un résultat de la piste »).
    traits: Vec<Vec<(Option<f64>, f32)>>,
    /// Par opération : la note des mots entre les deux nombres.
    entre: Vec<Vec<Option<f32>>>,
}
thread_local! { static BASE: std::cell::RefCell<Option<Base>> = const { std::cell::RefCell::new(None) }; }
/// La base se remplit à la première note.
pub(super) fn ouvrir_base() { BASE.with(|b| *b.borrow_mut() = Some(Base { nb: usize::MAX, paires: Vec::new(), traits: Vec::new(), entre: Vec::new() })); }
pub(super) fn fermer_base() { BASE.with(|b| *b.borrow_mut() = None); }

/// Les notes d'[`ajout`] avec la base gardée ; `None` si elle n'est pas ouverte ou si les poids des traits suivent la question.
fn ajout_garde(m: &Modele, p: &Probleme, vals: &[(f64, Vec<f32>, Option<usize>)], o: usize, s: &[f32]) -> Option<Vec<f32>> {
    let r = reglage();
    if r.traits_r == 2 { return None; }
    BASE.with(|b| {
        let mut b = b.borrow_mut();
        let b = b.as_mut()?;
        let (n, nq, nb) = (vals.len(), p.nq.len(), p.nq.len() + nb_c());
        if b.nb != nb { *b = Base { nb, paires: vec![Vec::new(); m.a.len()], traits: vec![Vec::new(); m.a.len()], entre: vec![Vec::new(); m.a.len()] }; }
        let mut t = vec![0f32; n * n];
        if r.paire {
            let c = &m.c[o];
            let garde = &mut b.paires[o];
            if garde.is_empty() { *garde = vec![f32::NAN; 4 * nb * nb]; }
            // Le rang de chaque valeur dans la base, selon sa marque « déjà utilisée ».
            let rang: Vec<usize> = UTILISEES.with(|u| { let u = u.borrow(); (0..nb).map(|i| if u.contains(&i) { nb + i } else { i }).collect() });
            for y in 0..n {
                let mut ce: Option<Vec<f32>> = None;
                for x in 0..n {
                    let k = if x < nb && y < nb { Some(rang[x] * 2 * nb + rang[y]) } else { None };
                    if let Some(k) = k && !garde[k].is_nan() { t[x * n + y] += garde[k]; continue; }
                    let ce = ce.get_or_insert_with(|| produit_garde(o, y, &vals[y].1, &|e: &[f32]| mat_vec(c, e)));
                    let v = dot(&vals[x].1, ce);
                    if let Some(k) = k { garde[k] = v; }
                    t[x * n + y] += v;
                }
            }
        }
        if r.traits_r > 0 {
            let u = poids_r(m, o, s);
            let mx = plus_grand(p);
            let garde = &mut b.traits[o];
            if garde.is_empty() {
                // Aucun résultat ici : le dernier trait est compté ensuite, piste par piste.
                let seuls = &vals[..nb];
                for x in 0..nb { for y in 0..nb {
                    let f = traits_r_max(p, seuls, o, x, y, mx);
                    garde.push((appliquer(o, vals[x].0, vals[y].0), f[..K - 1].iter().zip(&u).map(|(a, b)| a * b).sum::<f32>()));
                } }
            }
            for x in 0..n { for y in 0..n {
                t[x * n + y] += if x < nb && y < nb {
                    let (v, note) = garde[x * nb + y];
                    let deja = v.is_some_and(|v| vals[nb..].iter().any(|w| (w.0 - v).abs() < 1e-9)) as u8 as f32;
                    note + deja * u[K - 1]
                } else {
                    traits_r_max(p, vals, o, x, y, mx).iter().zip(&u).map(|(a, b)| a * b).sum::<f32>()
                };
            } }
        }
        if r.entre {
            let garde = &mut b.entre[o];
            if garde.is_empty() { *garde = p.entre.iter().map(|f| (!f.is_empty()).then(|| f.iter().map(|&i| m.we[o][i as usize]).sum::<f32>() * (1.0 / (f.len() as f32).sqrt()))).collect(); }
            for x in 0..nq { for y in 0..nq { if let Some(v) = garde[x * nq + y] { t[x * n + y] += v; } } }
        }
        Some(t)
    })
}

/// Les notes (log-probabilités) de toutes les étapes possibles et de « fin », sans apprendre.
pub(super) fn log_probs(m: &Modele, p: &Probleme, res: &[(f64, Vec<f32>)], pas: usize) -> (Vec<f32>, Vec<(f64, Vec<f32>, Option<usize>)>) {
    let s = couche(m, &etat(m, p, res, pas));
    let vals = valeurs(m, p, res);
    let n = vals.len();
    let sens: Vec<&[f32]> = vals.iter().map(|v| v.1.as_slice()).collect();
    // La note de « x op y » est au rang op·n² + x·n + y ; « fin » est la dernière.
    let mut t: Vec<f32> = Vec::with_capacity(m.a.len() * n * n + 1);
    for o in 0..m.a.len() {
        let (a, b) = (mat_vec(&m.a[o], &s), mat_vec(&m.b[o], &s));
        let sa = dots(&sens, &a);
        let sb = dots(&sens, &b);
        let aj = ajout_garde(m, p, &vals, o, &s).unwrap_or_else(|| ajout(m, p, &vals, o, &s, false).0);
        for (x, l) in aj.chunks_exact(n).enumerate() { t.extend(sb.iter().zip(l).map(|(b, j)| sa[x] + b + j)); }
    }
    t.push(m.fin.iter().zip(&s).map(|(a, b)| a * b).sum());
    let mx = t.iter().copied().fold(f32::MIN, f32::max);
    let z = t.iter().map(|x| (x - mx).exp()).sum::<f32>().ln();
    for x in t.iter_mut() { *x = *x - mx - z; }
    (t, vals)
}


/// Recherche en faisceau : les pistes terminées, avec leur log-probabilité et si tous les nombres ont servi.
pub(super) fn faisceau(m: &Modele, p: &Probleme, largeur: usize) -> Vec<(f32, f64, bool, String, Vec<usize>)> {
    regler_modele(m);
    let mut pistes: Vec<(f32, Vec<(f64, Vec<f32>)>, Vec<usize>, String)> = vec![(0.0, Vec::new(), Vec::new(), String::new())];
    let mut finies: Vec<(f32, f64, bool, String, Vec<usize>)> = Vec::new();
    // (L'étape la plus douteuse de chaque piste est écrite dans ses opérations : « ~lp ».)
    for pas in 0..PAS_MAX {
        let mut suivantes: Vec<(f32, Vec<(f64, Vec<f32>)>, Vec<usize>, String)> = Vec::new();
        for (lp, res, u, ops) in &pistes {
            UTILISEES.with(|x| *x.borrow_mut() = u.clone());
            if super::enc('u') { RES_OPS.with(|r| *r.borrow_mut() = ops.split('~').next().unwrap_or("").chars().filter_map(|c| OPS.iter().position(|o| *o == c)).collect()); }
            let (t, vals) = log_probs(m, p, res, pas);
            // Les `largeur` meilleures, dans l'ordre d'un tri stable, sans trier le reste.
            let ordre = |a: &u32, b: &u32| t[*b as usize].total_cmp(&t[*a as usize]).then(a.cmp(b));
            let mut rang: Vec<u32> = (0..t.len() as u32).collect();
            if largeur > 0 && largeur < rang.len() { rang.select_nth_unstable_by(largeur - 1, ordre); }
            rang.truncate(largeur);
            rang.sort_unstable_by(ordre);
            let n = vals.len();
            for (l, choix) in rang.iter().map(|&i| i as usize).map(|i| (t[i], (i + 1 < t.len()).then(|| (i / (n * n), i / n % n, i % n)))) {
                match choix {
                    None => { if let Some(r) = res.last() { finies.push((lp + l, r.0, (0..p.nq.len()).all(|i| u.contains(&i)), format!("{ops}~{}", l.min(ops.rsplit('~').next().and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0))), u.clone())); } }
                    Some((o, x, y)) => if let Some(v) = resultat(&m, &vals, o, x, y) {
                        let mut r2 = res.clone();
                        r2.push(v);
                        let mut u2 = u.clone();
                        u2.extend([x, y]);
                        // Les opérations, et d'où viennent les valeurs : n (énoncé), c (constante), r (résultat).
                        let sorte = |i: usize| if i < p.nq.len() { 'n' } else if i < p.nq.len() + nb_c() { 'c' } else { 'r' };
                        // Les opérations, puis « ~ » et la plus petite log-probabilité d'étape de la piste.
                        let (base, mini) = match ops.split_once('~') { Some((b, x)) => (b.to_string(), x.parse::<f32>().unwrap_or(0.0)), None => (ops.clone(), 0.0) };
                        suivantes.push((lp + l, r2, u2, format!("{base}{}{}{}~{}", OPS[o], sorte(x), sorte(y), mini.min(l))));
                    },
                }
            }
        }
        suivantes.sort_by(|a, b| b.0.total_cmp(&a.0));
        suivantes.truncate(largeur);
        if suivantes.is_empty() { break; }
        pistes = suivantes;
    }
    finies
}

// Cache des sens (v17) : pendant une mesure, le modèle est figé, donc la somme des vecteurs d'une liste
// de traits ne change pas ; on la garde, repérée par l'adresse et la longueur de la liste.
thread_local! {
    pub(super) static GEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(super) static CACHE: std::cell::RefCell<std::collections::HashMap<(usize, usize), Vec<f32>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}
/// Les produits C e gardés : pour chaque rang de valeur, (opération, e, C e). Vidés à chaque modèle.
type Produits = Vec<Vec<(usize, Vec<f32>, Vec<f32>)>>;
thread_local! { pub(super) static PRODUITS: std::cell::RefCell<Produits> = const { std::cell::RefCell::new(Vec::new()) }; }
fn produit_garde(o: usize, i: usize, e: &[f32], produit: &impl Fn(&[f32]) -> Vec<f32>) -> Vec<f32> {
    PRODUITS.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() <= i { p.resize_with(i + 1, Vec::new); }
        let l = &mut p[i];
        // Les mêmes bits, pas seulement des valeurs égales.
        if let Some((_, _, r)) = l.iter().rev().find(|(k, v, _)| *k == o && v.iter().zip(e).all(|(a, b)| a.to_bits() == b.to_bits())) { return r.clone(); }
        let r = produit(e);
        if l.len() >= 256 { l.clear(); }
        l.push((o, e.to_vec(), r.clone()));
        r
    })
}
pub(super) fn somme_c(m: &Modele, f: &[u32]) -> Vec<f32> {
    if !GEL.with(|g| g.get()) { return somme(m, f); }
    let cle = (f.as_ptr() as usize, f.len());
    if let Some(v) = CACHE.with(|c| c.borrow().get(&cle).cloned()) { return v; }
    let v = somme(m, f);
    CACHE.with(|c| c.borrow_mut().insert(cle, v.clone()));
    v
}

// ——— Pioupiou : poids enregistrés, réglage retenu, comité, vérificateur d'unités, réponse ———

pub(super) const ENTETE: &[u8] = b"JEPAMATHS18\n";

impl Modele {
    /// Les poids, en f32 petit-boutiste, dans l'ordre des champs.
    pub fn en_octets(&self) -> Vec<u8> {
        fn un(o: &mut Vec<u8>, v: &[f32]) {
            o.extend((v.len() as u64).to_le_bytes());
            for x in v { o.extend(x.to_le_bytes()); }
        }
        fn plusieurs(o: &mut Vec<u8>, v: &[Vec<f32>]) {
            o.extend((v.len() as u64).to_le_bytes());
            for x in v { un(o, x); }
        }
        self.ecrire(&self.emb, un, plusieurs)
    }

    fn ecrire(&self, emb: &[f32], un: fn(&mut Vec<u8>, &[f32]), plusieurs: fn(&mut Vec<u8>, &[Vec<f32>])) -> Vec<u8> {
        let mut o = ENTETE.to_vec();
        un(&mut o, &self.w1);
        un(&mut o, emb);
        plusieurs(&mut o, &self.a);
        plusieurs(&mut o, &self.b);
        un(&mut o, &self.fin);
        plusieurs(&mut o, &self.consts);
        plusieurs(&mut o, &self.etat_v);
        plusieurs(&mut o, &self.c);
        plusieurs(&mut o, &self.wr);
        plusieurs(&mut o, &self.we);
        plusieurs(&mut o, &self.op_v);
        o
    }

    /// La forme compacte (02/12) : seules les lignes de la table qui ont bougé depuis leur tirage de départ
    /// (graine `graine`, même suite que l'apprentissage) sont écrites ; les autres se recalculent, à l'identique.
    /// `None` si moins de la moitié des lignes sont encore celles du tirage (mauvaise graine) ou sans table.
    pub fn en_compact(&self, graine: u64) -> Option<Vec<u8>> {
        let n = 1usize << BITS;
        if self.emb.len() != n * D { return None; }
        let etats = etats_de_depart(graine);
        let bouge: Vec<u32> = (0..n as u32).filter(|&x| { let l = ligne_de_depart(&etats, x); self.emb[x as usize * D..(x as usize + 1) * D].iter().zip(l.iter()).any(|(a, b)| a.to_bits() != b.to_bits()) }).collect();
        if bouge.len() * 2 > n { return None; }
        let mut o = ENTETE_COMPACT.to_vec();
        o.extend(graine.to_le_bytes());
        o.extend((bouge.len() as u64).to_le_bytes());
        for x in &bouge { o.extend(x.to_le_bytes()); }
        for &x in &bouge { for v in &self.emb[x as usize * D..(x as usize + 1) * D] { o.extend(v.to_le_bytes()); } }
        fn un(o: &mut Vec<u8>, v: &[f32]) { o.extend((v.len() as u64).to_le_bytes()); for x in v { o.extend(x.to_le_bytes()); } }
        fn plusieurs(o: &mut Vec<u8>, v: &[Vec<f32>]) { o.extend((v.len() as u64).to_le_bytes()); for x in v { un(o, x); } }
        o.extend(self.ecrire(&[], un, plusieurs));
        Some(o)
    }

    /// Le modèle pour répondre, depuis son fichier : la table des traits (l'essentiel des 140 Mo) reste sur le disque.
    /// Fichier complet ou compact ([`Modele::en_compact`]), chiffré par blocs (coffre) ou en clair.
    pub fn depuis_fichier(f: &std::path::Path) -> Option<Self> {
        // Chiffré par blocs (coffre) ou ancien, en clair.
        let fichier = crate::coffre::Fichier::ouvrir(f)?;
        let mut e = vec![0u8; ENTETE_COMPACT.len() + 16];
        if fichier.taille() >= e.len() as u64 && fichier.lire(0, &mut e) && e.starts_with(ENTETE_COMPACT) {
            let k = ENTETE_COMPACT.len();
            let graine = u64::from_le_bytes(e[k..k + 8].try_into().ok()?);
            let nb = u64::from_le_bytes(e[k + 8..k + 16].try_into().ok()?) as usize;
            if nb > 1usize << BITS { return None; }
            let mut ix = vec![0u8; nb * 4];
            if !fichier.lire(e.len() as u64, &mut ix) { return None; }
            let indices: Vec<u32> = ix.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
            if indices.windows(2).any(|w| w[0] >= w[1]) || indices.last().is_some_and(|&x| x as usize >= 1 << BITS) { return None; }
            let debut = (e.len() + nb * 4) as u64;
            let suite = debut + (nb * D * 4) as u64;
            let mut o = vec![0u8; fichier.taille().checked_sub(suite)? as usize];
            if !fichier.lire(suite, &mut o) { return None; }
            let mut m = Self::lire(&o)?;
            if m.w1.len() != H * E || !m.emb.is_empty() { return None; }
            m.lignes = Some(Lignes { fichier, debut, lues: Default::default(), compact: Some((indices, etats_de_depart(graine))) });
            return Some(m);
        }
        // Entête, taille et valeurs de w1, taille de la table.
        let avant = ENTETE.len() + 8 + 4 * H * E + 8;
        let table = (1usize << BITS) * D * 4;
        let mut o = vec![0u8; avant];
        if !fichier.lire(0, &mut o) { return None; }
        if u64::from_le_bytes(o[avant - 8..].try_into().ok()?) != ((1usize << BITS) * D) as u64 { return None; }
        // Le reste est lu sans la table : une table vide à sa place.
        o[avant - 8..].copy_from_slice(&0u64.to_le_bytes());
        let reste = fichier.taille().checked_sub((avant + table) as u64)? as usize;
        o.resize(avant + reste, 0);
        if !fichier.lire((avant + table) as u64, &mut o[avant..]) { return None; }
        let mut m = Self::lire(&o)?;
        if m.w1.len() != H * E || !m.emb.is_empty() { return None; }
        m.lignes = Some(Lignes { fichier, debut: avant as u64, lues: Default::default(), compact: None });
        Some(m)
    }

    pub fn depuis_octets(o: &[u8]) -> Option<Self> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o).ok()?;
        let o: &[u8] = &clair;
        Self::lire(o).filter(|m| m.w1.len() == H * E && m.emb.len() == (1usize << BITS) * D)
    }

    fn lire(o: &[u8]) -> Option<Self> {
        let mut i = ENTETE.len();
        if o.get(..i)? != ENTETE { return None; }
        fn long(o: &[u8], i: &mut usize) -> Option<usize> {
            let n = u64::from_le_bytes(o.get(*i..*i + 8)?.try_into().ok()?) as usize;
            *i += 8;
            Some(n)
        }
        fn un(o: &[u8], i: &mut usize) -> Option<Vec<f32>> {
            let n = long(o, i)?;
            let b = o.get(*i..*i + 4 * n)?;
            *i += 4 * n;
            Some(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
        }
        fn plusieurs(o: &[u8], i: &mut usize) -> Option<Vec<Vec<f32>>> {
            let n = long(o, i)?;
            (0..n).map(|_| un(o, i)).collect()
        }
        let w1 = un(o, &mut i)?;
        let emb = un(o, &mut i)?;
        let a = plusieurs(o, &mut i)?;
        let b = plusieurs(o, &mut i)?;
        let fin = un(o, &mut i)?;
        let consts = plusieurs(o, &mut i)?;
        let etat_v = plusieurs(o, &mut i)?;
        let c = plusieurs(o, &mut i)?;
        let wr = plusieurs(o, &mut i)?;
        let we = plusieurs(o, &mut i)?;
        let op_v = plusieurs(o, &mut i)?;
        Some(Modele { w1, emb, lignes: None, a, b, fin, consts, etat_v, c, wr, we, op_v })
    }
}

/// Les deux modèles ont la même table, ligne par ligne, au bit près (vérification des poids compacts).
pub fn memes_tables(a: &Modele, b: &Modele) -> bool {
    (0..1u32 << BITS).all(|x| {
        let la: Vec<f32> = match &a.lignes { Some(l) => l.ligne(x).to_vec(), None => a.emb[x as usize * D..(x as usize + 1) * D].to_vec() };
        let lb: Vec<f32> = match &b.lignes { Some(l) => l.ligne(x).to_vec(), None => b.emb[x as usize * D..(x as usize + 1) * D].to_vec() };
        la.iter().zip(&lb).all(|(p, q)| p.to_bits() == q.to_bits())
    }) && a.w1 == b.w1 && a.fin == b.fin && a.a == b.a && a.b == b.b && a.consts == b.consts && a.etat_v == b.etat_v && a.c == b.c && a.wr == b.wr && a.we == b.we && a.op_v == b.op_v
}

#[cfg(test)]
mod tests_compact {
    use super::*;
    /// Le tirage de départ recalculé ligne par ligne est celui d'`apprendre` (suite complète, au bit près).
    #[test]
    fn ligne_de_depart_comme_apprendre() {
        let graine = 7u64;
        let mut hs = 0x9e3779b97f4a7c15u64 ^ graine.wrapping_mul(0x9E3779B97F4A7C15);
        let mut alea = move || { hs ^= hs << 13; hs ^= hs >> 7; hs ^= hs << 17; hs };
        let mut normal = || ((alea() >> 11) as f32 / (1u64 << 53) as f32 - 0.5) * 0.2;
        let suite: Vec<f32> = (0..3 * D).map(|_| normal()).collect();
        let e = etats_de_depart(graine);
        for x in 0..3u32 { assert!(ligne_de_depart(&e, x).iter().zip(&suite[x as usize * D..]).all(|(a, b)| a.to_bits() == b.to_bits())); }
    }
}

#[cfg(test)]
mod tests_vitesse {
    /// 10/12 : quatre lignes à la fois ou une seule, les mêmes bits (tailles avec et sans reste).
    #[test]
    fn dots_comme_dot() {
        let mut h = 7u64;
        let mut x = || { h ^= h << 13; h ^= h >> 7; h ^= h << 17; (h >> 40) as f32 / 1e5 - 80.0 };
        for (lignes, n) in [(1, 3), (4, 8), (7, 128), (9, 513), (6, 397)] {
            let (w, s): (Vec<f32>, Vec<f32>) = ((0..lignes * n).map(|_| x()).collect(), (0..n).map(|_| x()).collect());
            let attendu: Vec<u32> = w.chunks(n).map(|l| super::dot(l, &s).to_bits()).collect();
            assert_eq!(super::mat_vec(&w, &s).iter().map(|v| v.to_bits()).collect::<Vec<_>>(), attendu);
        }
    }
}
