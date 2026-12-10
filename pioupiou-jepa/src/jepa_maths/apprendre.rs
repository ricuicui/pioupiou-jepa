// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! L'apprentissage du JEPA maths (sur le Mac, processeur) et sa mesure à chaque époque.
//! Apprentissage : rangs non multiples de 5 ; mesure : rangs multiples de 5 ; le contrôle (≥ 6700) n'est jamais lu.

use super::lecture::*;
use super::predicteur::*;
use super::{reglage, Reglage};

const FILTRE_TOUS: bool = true;

/// Une partie des traits, cachée au hasard (apprentissage seulement).
fn cacher(f: &[u32], part: f32, h: &mut u64) -> Vec<u32> {
    let mut r: Vec<u32> = f.iter().copied().filter(|_| { *h ^= *h << 13; *h ^= *h >> 7; *h ^= *h << 17; ((*h >> 40) as f32 / (1u64 << 24) as f32) >= part }).collect();
    if r.is_empty() && !f.is_empty() { r.push(f[0]); }
    r
}
/// Deux étapes équivalentes : les mêmes, ou + et × avec les nombres inversés.
fn equiv(a: Option<(usize, usize, usize)>, b: Option<(usize, usize, usize)>) -> bool {
    a == b || matches!((a, b), (Some((o, x, y)), Some((bo, bx, by))) if o == bo && (o == 0 || o == 2) && x == by && y == bx)
}
thread_local! { static AUTRES: std::cell::RefCell<Vec<(usize, usize, usize)>> = const { std::cell::RefCell::new(Vec::new()) }; }
/// Les étapes plus loin dans la solution déjà faisables au pas `pas` (leurs résultats utilisés sont faits).
fn pretes(p: &Probleme, pas: usize) -> Vec<(usize, usize, usize)> {
    if !reglage().ordre_libre { return Vec::new(); }
    let ok = |v: &Val| match v { Val::R(i) => *i < pas, _ => true };
    p.gold.iter().enumerate().skip(pas + 1).filter(|(_, (_, x, y))| ok(x) && ok(y)).map(|(_, (o, x, y))| (*o, indice(x, p), indice(y, p))).collect()
}
fn juste(c: Option<(usize, usize, usize)>, bonne: Option<(usize, usize, usize)>) -> bool {
    equiv(c, bonne) || (bonne.is_some() && AUTRES.with(|a| a.borrow().iter().any(|x| equiv(c, Some(*x)))))
}

/// Un pas : les notes, la meilleure étape et sa sûreté ; et, si `bonne` est donnée, l'apprentissage.
fn pas_(m: &mut Modele, p: &Probleme, res: &[(f64, Vec<f32>)], pas: usize, bonne: Option<Option<(usize, usize, usize)>>, taux: f32) -> (Option<(usize, usize, usize)>, f32, f64, Vec<(f64, Vec<f32>, Option<usize>)>) {
    let s0 = etat(m, p, res, pas);
    let s = couche(m, &s0);
    let vals = valeurs(m, p, res);
    let n = vals.len();
    let mut t = vec![vec![vec![0f32; n]; n]; m.a.len()];
    let mut ua = Vec::new();
    let mut ub = Vec::new();
    let mut ces = Vec::new();
    for o in 0..m.a.len() {
        let a = mat_vec(&m.a[o], &s);
        let b = mat_vec(&m.b[o], &s);
        let sa: Vec<f32> = vals.iter().map(|v| dot(&v.1, &a)).collect();
        let sb: Vec<f32> = vals.iter().map(|v| dot(&v.1, &b)).collect();
        let (aj, ce, cte) = ajout(m, p, &vals, o, &s, bonne.is_some());
        for x in 0..n { for y in 0..n { t[o][x][y] = sa[x] + sb[y] + aj[x * n + y]; } }
        ces.push((ce, cte));
        ua.push(a);
        ub.push(b);
    }
    let fin: f32 = m.fin.iter().zip(&s).map(|(a, b)| a * b).sum();
    let mut mx = fin;
    let mut meilleure: (f32, Option<(usize, usize, usize)>) = (fin, None);
    for o in 0..m.a.len() { for x in 0..n { for y in 0..n { let v = t[o][x][y]; if v > mx { mx = v; } if v > meilleure.0 { meilleure = (v, Some((o, x, y))); } } } }
    let mut z = (fin - mx).exp();
    // Chaque exp une seule fois (04/12, accélération) : t devient exp(t - mx).
    for o in 0..m.a.len() { for x in 0..n { for y in 0..n { let e = (t[o][x][y] - mx).exp(); t[o][x][y] = e; z += e; } } }
    let surete = (meilleure.0 - mx).exp() / z;
    let mut perte = 0.0;
    if let Some(bonne) = bonne {
        // La part de probabilité des bonnes étapes (deux si + ou × avec deux nombres différents).
        let cible = |c: Option<(usize, usize, usize)>| juste(c, bonne);
        // La cible de chaque étape, lue une seule fois.
        let cm: Vec<Vec<Vec<bool>>> = (0..m.a.len()).map(|o| (0..n).map(|x| (0..n).map(|y| cible(Some((o, x, y)))).collect()).collect()).collect();
        let pt: f32 = match bonne {
            None => (fin - mx).exp() / z,
            Some(_) => { let mut q = 0.0; for o in 0..m.a.len() { for x in 0..n { for y in 0..n { if cm[o][x][y] { q += t[o][x][y] / z; } } } } q }
        }.max(1e-30);
        perte = -(pt.ln()) as f64;
        let mut ds = vec![0f32; H + 1];
        let mut dval = vec![vec![0f32; D]; n];
        for o in 0..m.a.len() {
            let mut gx = vec![0f32; n];
            let mut gy = vec![0f32; n];
            let mut gm = vec![0f32; n * n];
            for x in 0..n { for y in 0..n { let pr = t[o][x][y] / z; let g = pr - if cm[o][x][y] { pr / pt } else { 0.0 }; gx[x] += g; gy[y] += g; gm[x * n + y] = g; } }
            if reglage().paire {
                let (ce, cte) = &ces[o];
                // Vers les sens : Σ_y g C e_y pour x, Σ_x g Cᵀ e_x pour y ; puis vers C : Σ e_x ⊗ (Σ_y g e_y).
                // 04/12 (accélération, mêmes résultats au bit près) : boucles sur des tranches (vectorisées), et C mis à jour
                // ligne par ligne, chaque ligne recevant ses termes dans le même ordre (x croissant) qu'avant.
                for x in 0..n { for y in 0..n {
                    let g = gm[x * n + y];
                    if g.abs() < 1e-7 { continue; }
                    if x == y {
                        for k in 0..D { dval[x][k] += g * ce[y][k]; dval[y][k] += g * cte[x][k]; }
                    } else {
                        let (dx, dy) = if x < y { let (a, b) = dval.split_at_mut(y); (&mut a[x], &mut b[0]) } else { let (a, b) = dval.split_at_mut(x); (&mut b[0], &mut a[y]) };
                        for ((a, b), (c1, c2)) in dx.iter_mut().zip(dy.iter_mut()).zip(ce[y].iter().zip(&cte[x])) { *a += g * c1; *b += g * c2; }
                    }
                } }
                let c = &mut m.c[o];
                let mut ges: Vec<Vec<f32>> = Vec::with_capacity(n);
                for x in 0..n {
                    let mut ge = vec![0f32; D];
                    for y in 0..n { let g = gm[x * n + y]; if g.abs() < 1e-7 { continue; } for (a, v) in ge.iter_mut().zip(&vals[y].1) { *a += g * v; } }
                    ges.push(ge);
                }
                for i in 0..D {
                    let ligne = &mut c[i * D..(i + 1) * D];
                    for x in 0..n {
                        let ex = vals[x].1[i];
                        if ex == 0.0 { continue; }
                        for (w, g) in ligne.iter_mut().zip(&ges[x]) { *w -= taux * ex * g; }
                    }
                }
            }
            if reglage().entre {
                let nq = p.nq.len();
                for x in 0..nq { for y in 0..nq {
                    let g = gm[x * n + y];
                    if g.abs() < 1e-7 { continue; }
                    let f = &p.entre[x * nq + y];
                    if f.is_empty() { continue; }
                    let sc = 1.0 / (f.len() as f32).sqrt();
                    for &i in f { m.we[o][i as usize] -= taux * 4.0 * g * sc; }
                } }
            }
            if reglage().traits_r > 0 {
                let mut fs = [0f32; K];
                for x in 0..n { for y in 0..n { let g = gm[x * n + y]; if g.abs() < 1e-7 { continue; } let f = traits_r(p, &vals, o, x, y); for k in 0..K { fs[k] += g * f[k]; } } }
                for k in 0..K {
                    let l = &mut m.wr[o][k * (H + 1)..(k + 1) * (H + 1)];
                    if reglage().traits_r == 2 { for j in 0..=H { ds[j] += fs[k] * l[j]; l[j] -= taux * 4.0 * fs[k] * s[j]; } } else { l[H] -= taux * 4.0 * fs[k]; }
                }
            }
            // Vers les sens des valeurs : g · (A s).
            for x in 0..n { let (a, b) = (gx[x], gy[x]); for ((d, u), w) in dval[x].iter_mut().zip(&ua[o]).zip(&ub[o]) { *d += a * u + b * w; } }
            // Vers A, B et l'état.
            let mut vx = vec![0f32; D];
            let mut vy = vec![0f32; D];
            for x in 0..n { let (a, b) = (gx[x], gy[x]); for ((p, q), v) in vx.iter_mut().zip(vy.iter_mut()).zip(&vals[x].1) { *p += a * v; *q += b * v; } }
            if cfg!(feature = "accelerer") {
                // ds += Aᵀ vx + Bᵀ vy (poids d'avant), puis A -= taux · vx ⊗ s, B -= taux · vy ⊗ s (Accelerate).
                super::matrices::gemm(true, false, 1, H + 1, D, 1.0, &vx, &m.a[o], 1.0, &mut ds);
                super::matrices::gemm(true, false, 1, H + 1, D, 1.0, &vy, &m.b[o], 1.0, &mut ds);
                super::matrices::gemm(false, false, D, H + 1, 1, -taux, &vx, &s, 1.0, &mut m.a[o]);
                super::matrices::gemm(false, false, D, H + 1, 1, -taux, &vy, &s, 1.0, &mut m.b[o]);
            } else {
            for i in 0..D {
                let la = &mut m.a[o][i * (H + 1)..(i + 1) * (H + 1)];
                for (j, w) in la.iter_mut().enumerate() { ds[j] += vx[i] * *w; *w -= taux * vx[i] * s[j]; }
                let lb = &mut m.b[o][i * (H + 1)..(i + 1) * (H + 1)];
                for (j, w) in lb.iter_mut().enumerate() { ds[j] += vy[i] * *w; *w -= taux * vy[i] * s[j]; }
            }
            }
        }
        // Décroissance des poids du prédicteur.
        let dec = 1.0 - taux * reglage().decroissance;
        // Sans décroissance (dec = 1), rien à faire : la multiplication par 1 ne change aucun bit (04/12, accélération).
        if dec != 1.0 { for o in 0..m.a.len() { for w in m.a[o].iter_mut() { *w *= dec; } for w in m.b[o].iter_mut() { *w *= dec; } } }
        let gf = (fin - mx).exp() / z - if bonne.is_none() { 1.0 } else { 0.0 };
        for (j, w) in m.fin.iter_mut().enumerate() { ds[j] += gf * *w; *w -= taux * gf * s[j]; }
        // À travers la couche cachée : vers W1 et vers l'état d'entrée.
        let mut ds0 = vec![0f32; E];
        for i in 0..H {
            if s[i] <= 0.0 { continue; }
            let g = ds[i];
            let ligne = &mut m.w1[i * E..(i + 1) * E];
            for (j, w) in ligne.iter_mut().enumerate() { ds0[j] += g * *w; *w -= taux * g * s0[j]; }
        }
        let ds = ds0;
        if reglage().structure {
            for (i, d) in drapeaux(p, n, res.len()).iter().enumerate() {
                for (k, &on) in d.iter().enumerate() { if on { for (w, g) in m.etat_v[k].iter_mut().zip(&dval[i]) { *w -= taux * 4.0 * g; } } }
            }
        }
        // L'encodeur : l'état (ses D premières cases) et les nombres de l'énoncé, puis les constantes.
        let te = taux * 4.0;
        let sc = 1.0 / (p.etat.len().max(1) as f32).sqrt();
        let dec_e = 1.0 - te * reglage().decroissance;
        for &f in &p.etat { for (w, d) in m.emb[f as usize * D..(f as usize + 1) * D].iter_mut().zip(&ds[..D]) { *w = *w * dec_e - te * sc * d; } }
        // v20 (`u`) : les descriptions apprennent aussi (la dernière par l'état, chacune par sa valeur).
        if super::enc('u') {
            let faites = descriptions_faites(p);
            let debut = p.nq.len() + nb_c();
            if let Some(f) = faites.last() { let sc = 1.0 / (f.len().max(1) as f32).sqrt(); for &fi in f { for (w, d) in m.emb[fi as usize * D..(fi as usize + 1) * D].iter_mut().zip(&ds[..D]) { *w -= te * sc * d; } } }
            for (j, f) in faites.iter().enumerate().take(res.len()) { let sc = 1.0 / (f.len().max(1) as f32).sqrt(); for &fi in f { for (w, d) in m.emb[fi as usize * D..(fi as usize + 1) * D].iter_mut().zip(&dval[debut + j]) { *w -= te * sc * d; } } }
        }
        for (x, v) in vals.iter().enumerate() {
            if let Some(i) = v.2 {
                let f = &p.nq[i].1;
                let sc = 1.0 / (f.len().max(1) as f32).sqrt();
                for &fi in f { for (w, d) in m.emb[fi as usize * D..(fi as usize + 1) * D].iter_mut().zip(&dval[x]) { *w = *w * dec_e - te * sc * d; } }
            } else if x >= p.nq.len() && x < p.nq.len() + nb_c() {
                for (w, d) in m.consts[x - p.nq.len()].iter_mut().zip(&dval[x]) { *w -= te * d; }
                let f = &p.cst[x - p.nq.len()];
                if !f.is_empty() {
                    let sc = 1.0 / (f.len() as f32).sqrt();
                    for &fi in f { for (w, d) in m.emb[fi as usize * D..(fi as usize + 1) * D].iter_mut().zip(&dval[x]) { *w = *w * dec_e - te * sc * d; } }
                }
            } else if reglage().res_op {
                // v17 : un résultat d'une étape d'avant apprend la marque de son opération.
                let j = x - p.nq.len() - nb_c();
                if let Some(o) = RES_OPS.with(|r| r.borrow().get(j).copied()) { for (w, d) in m.op_v[o].iter_mut().zip(&dval[x]) { *w -= te * d; } }
            }
        }
    }
    (meilleure.1, surete, perte, vals)
}

/// `PISTES=n` : pendant les n dernières époques, le modèle apprend aussi à départager ses propres pistes finies
/// (faisceau étroit) : la part de probabilité de celles qui donnent la bonne réponse parmi toutes, la même que
/// la sûreté de la décision. Rend cette part avant d'apprendre, ou `None` si toutes sont justes ou toutes fausses.
fn departager(m: &mut Modele, p: &Probleme, taux: f32) -> Option<f32> {
    // Le modèle est figé le temps de la recherche ; les caches repèrent les traits par adresse, donc vidés avant et après.
    let vider = || { CACHE.with(|c| c.borrow_mut().clear()); super::predicteur::PRODUITS.with(|c| c.borrow_mut().clear()); };
    vider();
    GEL.with(|g| g.set(true));
    let finies = faisceau(m, p, 5);
    GEL.with(|g| g.set(false));
    vider();
    let mx = finies.iter().map(|f| f.0).fold(f32::MIN, f32::max);
    let parts: Vec<(f32, bool)> = finies.iter().map(|f| ((f.0 - mx).exp(), (f.1 - p.att).abs() < 1e-6)).collect();
    let tout: f32 = parts.iter().map(|x| x.0).sum();
    let bonnes: f32 = parts.iter().filter(|x| x.1).map(|x| x.0).sum();
    if parts.iter().all(|x| x.1) || !parts.iter().any(|x| x.1) || bonnes.is_nan() || tout.is_nan() || bonnes <= 0.0 { return None; }
    // Le poids de chaque choix : (part parmi les bonnes) − (part parmi toutes), sommé sur les pistes qui passent par lui.
    type Etape = Option<(usize, usize, usize)>;
    let mut poids: std::collections::BTreeMap<(Vec<(usize, usize, usize)>, Etape), f32> = Default::default();
    for (f, (part, bon)) in finies.iter().zip(&parts) {
        let w = if *bon { part / bonnes } else { 0.0 } - part / tout;
        let ops = f.3.split('~').next().unwrap_or("").chars().filter_map(|c| OPS.iter().position(|o| *o == c));
        let pas: Vec<(usize, usize, usize)> = ops.zip(f.4.chunks(2)).map(|(o, xy)| (o, xy[0], xy[1])).collect();
        for i in 0..=pas.len() { *poids.entry((pas[..i].to_vec(), pas.get(i).copied())).or_default() += w; }
    }
    AUTRES.with(|a| a.borrow_mut().clear());
    for ((avant, choix), w) in poids {
        if w.abs() < 0.01 { continue; }
        let mut res: Vec<(f64, Vec<f32>)> = Vec::new();
        UTILISEES.with(|u| u.borrow_mut().clear()); RES_OPS.with(|r| r.borrow_mut().clear());
        for (o, x, y) in &avant {
            let vals = valeurs(m, p, &res);
            res.push(resultat(m, &vals, *o, *x, *y).unwrap_or((0.0, vec![0f32; D])));
            UTILISEES.with(|u| u.borrow_mut().extend([*x, *y])); RES_OPS.with(|r| r.borrow_mut().push(*o));
        }
        // Un taux négatif éloigne de ce choix au lieu d'en rapprocher (le réglage est sans décroissance, vérifié au départ).
        pas_(m, p, &res, avant.len(), Some(choix), taux * w);
    }
    Some(bonnes / tout)
}

/// Une ligne de courbe : où en est l'apprentissage (perte et étapes sur ce qui vient d'être appris) et ce que le
/// modèle fait sur des problèmes jamais vus (un sur trois du pli mis à part) : étapes justes, réponses justes.
fn ligne_de_courbe(fichier: &str, m: &mut Modele, mes: &[&Probleme], (ep, rang, sur): (usize, usize, usize), (perte, n, bons): (f64, usize, usize)) {
    let vider = || { CACHE.with(|c| c.borrow_mut().clear()); super::predicteur::PRODUITS.with(|c| c.borrow_mut().clear()); };
    vider();
    GEL.with(|g| g.set(true));
    let vus: Vec<&&Probleme> = mes.iter().step_by(3).collect();
    let (mut nm, mut bm, mut justes) = (0usize, 0usize, 0usize);
    for p in &vus {
        let mut res: Vec<(f64, Vec<f32>)> = Vec::new();
        UTILISEES.with(|u| u.borrow_mut().clear()); RES_OPS.with(|r| r.borrow_mut().clear());
        for pas in 0..=p.gold.len() {
            let bonne = p.gold.get(pas).map(|(o, x, y)| (*o, indice(x, p), indice(y, p)));
            AUTRES.with(|a| *a.borrow_mut() = pretes(p, pas));
            let (choix, _, _, vals) = pas_(m, p, &res, pas, None, 0.0);
            nm += 1;
            bm += usize::from(juste(choix, bonne));
            if let Some((o, x, y)) = bonne { res.push(resultat(m, &vals, o, x, y).unwrap_or((0.0, vec![0f32; D]))); UTILISEES.with(|u| u.borrow_mut().extend([x, y])); RES_OPS.with(|r| r.borrow_mut().push(o)); }
        }
        // Seul, sans la solution : la réponse trouvée.
        let mut res: Vec<(f64, Vec<f32>)> = Vec::new();
        UTILISEES.with(|u| u.borrow_mut().clear()); RES_OPS.with(|r| r.borrow_mut().clear());
        for pas in 0..PAS_MAX {
            let (choix, _, _, vals) = pas_(m, p, &res, pas, None, 0.0);
            let Some((o, x, y)) = choix else { justes += usize::from(res.last().is_some_and(|r| (r.0 - p.att).abs() < 1e-6)); break };
            let Some(v) = resultat(m, &vals, o, x, y) else { break };
            res.push(v);
            UTILISEES.with(|u| u.borrow_mut().extend([x, y])); RES_OPS.with(|r| r.borrow_mut().push(o));
        }
    }
    GEL.with(|g| g.set(false));
    vider();
    let l = format!("{ep}\t{rang}\t{sur}\t{:.4}\t{:.2}\t{:.2}\t{justes}\t{}\n", perte / n.max(1) as f64, 100.0 * bons as f64 / n.max(1) as f64, 100.0 * bm as f64 / nm.max(1) as f64, vus.len());
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(fichier) { let _ = std::io::Write::write_all(&mut f, l.as_bytes()); }
}

/// Apprend un modèle (arguments comme l'ancien brouillon v18) et le mesure ; `SAUVER=fichier` enregistre les poids.
pub fn apprendre_et_mesurer(a: Vec<String>) {
    let b: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let epoques: usize = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(10);
    let taux: f32 = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(0.02);
    let part: f32 = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(0.0);
    // Le réglage de cet apprentissage : arguments et variables d'environnement, comme le brouillon v18.
    let env_un = |n: &str| std::env::var(n).is_ok_and(|x| x == "1");
    let r = Reglage {
        lettres: std::env::var("ENC").unwrap_or_default(),
        liens: env_un("LIENS"),
        entre: env_un("ENTRE"),
        ordre_libre: env_un("ORDRE_LIBRE"),
        paire: env_un("PAIRE"),
        traits_r: std::env::var("TRAITS_R").ok().and_then(|x| x.parse().ok()).unwrap_or(0),
        mode: a.get(7).and_then(|x| x.parse().ok()).unwrap_or(1),
        structure: a.get(8).is_some_and(|x| x == "1"),
        res_op: std::env::var("RES_OP").map_or(true, |x| x != "0"),
        decroissance: a.get(5).and_then(|x| x.parse().ok()).unwrap_or(0.0),
    };
    assert!(super::fixer_reglage(r), "le réglage du JEPA maths est déjà fixé autrement dans ce programme");
    // Exemples générés en plus (même format que la forme B), seulement pour apprendre.
    let generes: Vec<serde_json::Value> = a.get(6).filter(|f| !f.is_empty()).map(|f| serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()).unwrap_or_default();
    let mut probs = Vec::new();
    let mut rejetees = 0;
    let mut rejet_k: std::collections::HashSet<usize> = Default::default();
    for x in &b {
        let (nq, etat) = lire(x["q"].as_str().unwrap());
        let Some(gold) = etapes(x["prog"].as_str().unwrap(), &nq) else { continue };
        if gold.len() >= PAS_MAX { continue; }
        // La solution doit redonner la réponse attendue.
        let mut r: Vec<f64> = Vec::new();
        let v = |x: &Val, r: &[f64]| match x { Val::N(i) => nq[*i].0, Val::C(i) => CONSTANTES[*i], Val::R(i) => r[*i] };
        let mut bonne = true;
        for (o, a, b2) in &gold { match appliquer(*o, v(a, &r), v(b2, &r)) { Some(y) => r.push(y), None => { bonne = false; break; } } }
        let att = x["att"].as_f64().unwrap();
        if !bonne || r.last().is_none_or(|y| (y - att).abs() > 1e-6 * att.abs().max(1.0)) { rejetees += 1; rejet_k.insert(x["k"].as_u64().unwrap() as usize); if std::env::var("VOIR_REJETS").is_ok() { eprintln!("rejet {}\t{:?}\t{}", x["k"], r.last(), att); } }
        let en = std::sync::Arc::new(entre(x["q"].as_str().unwrap(), nq.len()));
        let cst = std::sync::Arc::new(constantes_texte(x["q"].as_str().unwrap()));
        probs.push(Probleme { k: x["k"].as_u64().unwrap() as usize, att: x["att"].as_f64().unwrap(), desc: std::sync::Arc::new(descriptions(x["q"].as_str().unwrap(), nq.len())), etat, nq, gold, entre: en, cst });
    }
    let mut gen_probs = Vec::new();
    for x in &generes {
        let (nq, etat) = lire(x["q"].as_str().unwrap());
        let Some(gold) = etapes(x["prog"].as_str().unwrap(), &nq) else { continue };
        if gold.len() >= PAS_MAX { continue; }
        let en = std::sync::Arc::new(entre(x["q"].as_str().unwrap(), nq.len()));
        let cst = std::sync::Arc::new(constantes_texte(x["q"].as_str().unwrap()));
        gen_probs.push(Probleme { k: 1, att: x["att"].as_f64().unwrap(), desc: std::sync::Arc::new(descriptions(x["q"].as_str().unwrap(), nq.len())), etat, nq, gold, entre: en, cst });
    }
    // `PLI=1..4` : apprendre sans ce pli de l'apprentissage, et proposer sur lui (pour le juge) ; sinon
    // apprendre sur tout l'apprentissage et mesurer sur les rangs multiples de 5.
    let pli: usize = std::env::var("PLI").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
    let (mut app, mes): (Vec<&Probleme>, Vec<&Probleme>) = probs.iter().filter(|p| pli == 0 || p.k % 5 != 0).partition(|p| p.k % 5 != pli);
    // Les solutions fausses ne servent pas à apprendre (mais le problème reste mesuré, sur sa réponse).
    app.retain(|p| !rejet_k.contains(&p.k));
    // `PRE=n` : les exemples en plus servent seuls pendant les n premières époques (préapprentissage), puis plus du tout.
    let pre: usize = std::env::var("PRE").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
    let avant: Vec<&Probleme> = if pre > 0 { gen_probs.iter().collect() } else { Vec::new() };
    if pre == 0 { app.extend(gen_probs.iter()); }
    if !gen_probs.is_empty() { println!("{} exemples générés ajoutés à l'apprentissage", gen_probs.len()); }
    println!("{rejetees} solutions rejetées pour apprendre (leur calcul ne redonne pas la réponse)");
    println!("{} problèmes ({} pour apprendre, {} pour mesurer) ; encodeur {} traits × {D}", probs.len(), app.len(), mes.len(), 1u32 << BITS);
    let graine: u64 = a.get(9).and_then(|x| x.parse().ok()).unwrap_or(0);
    let sortie_reponses = a.get(10).cloned();
    let mut hs = 0x9e3779b97f4a7c15u64 ^ graine.wrapping_mul(0x9E3779B97F4A7C15);
    let mut alea = move || { hs ^= hs << 13; hs ^= hs >> 7; hs ^= hs << 17; hs };
    let mut normal = || ((alea() >> 11) as f32 / (1u64 << 53) as f32 - 0.5) * 0.2;
    let mut m = Modele {
        lignes: None,
        emb: (0..(1usize << BITS) * D).map(|_| normal()).collect(),
        w1: (0..H * E).map(|_| normal() * 0.5).collect(),
        a: (0..OPS.len()).map(|_| (0..D * (H + 1)).map(|_| normal() * 0.1).collect()).collect(),
        b: (0..OPS.len()).map(|_| (0..D * (H + 1)).map(|_| normal() * 0.1).collect()).collect(),
        fin: vec![0f32; H + 1],
        consts: (0..CONSTANTES.len()).map(|_| (0..D).map(|_| normal()).collect()).collect(),
        etat_v: (0..OPS.len()).map(|_| vec![0f32; D]).collect(),
        c: (0..OPS.len()).map(|_| vec![0f32; D * D]).collect(),
        wr: (0..OPS.len()).map(|_| vec![0f32; K * (H + 1)]).collect(),
        we: (0..OPS.len()).map(|_| vec![0f32; 1 << BITS_E]).collect(),
        op_v: (0..OPS.len()).map(|_| vec![0f32; D]).collect(),
    };
    // `DEPUIS=fichier` : reprendre un préapprentissage déjà fait (même encodeur), au lieu de partir du hasard.
    // Les poids livrés sont chiffrés par blocs (08/12) : déchiffrés avant d'être lus.
    if let Ok(f) = std::env::var("DEPUIS") { let o = std::fs::read(&f).expect("poids lus"); let o = if crate::coffre::est_chiffre_par_blocs(&o) { crate::coffre::dechiffrer_par_blocs(&o).expect("poids déchiffrés") } else { o }; m = Modele::depuis_octets(&o).expect("poids du JEPA maths"); println!("repris : {f}"); }
    // 09/12 : des opérations de plus que les poids repris (opérations d'école) : A et B partent du hasard, le reste de zéro.
    while m.a.len() < OPS.len() { m.a.push((0..D * (H + 1)).map(|_| normal() * 0.1).collect()); m.b.push((0..D * (H + 1)).map(|_| normal() * 0.1).collect()); m.etat_v.push(vec![0f32; D]); m.c.push(vec![0f32; D * D]); m.wr.push(vec![0f32; K * (H + 1)]); m.we.push(vec![0f32; 1 << BITS_E]); m.op_v.push(vec![0f32; D]); }
    let mut ordre: Vec<usize> = (0..if pre > 0 { avant.len() } else { app.len() }).collect();
    let mut h2 = 0x2545F4914F6CDD1Du64 ^ graine;
    // `COURBE=fichier` : les mesures pendant l'apprentissage, une ligne chacune (éteint par défaut).
    let courbe = std::env::var("COURBE").ok();
    if let Some(f) = &courbe {
        assert!(mes.iter().all(|p| p.k < 500000), "la courbe ne lit jamais le test");
        std::fs::write(f, "epoque\tproblemes\tsur\tperte\tetape_appris\tetape_jamais_vu\treponses_justes\tmesures\n").unwrap();
        ligne_de_courbe(f, &mut m, &mes, (0, 0, ordre.len()), (0.0, 0, 0));
    }
    // `PISTES=n` : départager ses pistes pendant les n dernières époques (éteint par défaut).
    let pistes: usize = std::env::var("PISTES").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
    assert!(pistes == 0 || reglage().decroissance == 0.0, "PISTES demande une décroissance nulle");
    for ep in 0..epoques {
        if pre > 0 && ep == pre { ordre = (0..app.len()).collect(); }
        GEL.with(|g| g.set(false)); CACHE.with(|c| c.borrow_mut().clear());
        for i in (1..ordre.len()).rev() { h2 ^= h2 << 13; h2 ^= h2 >> 7; h2 ^= h2 << 17; ordre.swap(i, (h2 % (i as u64 + 1)) as usize); }
        let (mut parts, mut vues) = (0.0f64, 0usize);
        let (mut perte, mut n, mut bons) = (0.0, 0, 0);
        for (rang, &pi) in ordre.iter().enumerate() {
            // La courbe : une mesure à chaque quart d'époque (modèle figé le temps de la mesure, rien n'est appris).
            if let Some(f) = &courbe && rang > 0 && rang % ordre.len().div_ceil(4) == 0 { ligne_de_courbe(f, &mut m, &mes, (ep, rang, ordre.len()), (perte, n, bons)); }
            let p0 = if ep < pre { avant[pi] } else { app[pi] };
            let p = &Probleme { k: p0.k, att: p0.att, etat: cacher(&p0.etat, part, &mut h2), nq: p0.nq.iter().map(|(v, f)| (*v, cacher(f, part, &mut h2))).collect(), gold: p0.gold.clone(), entre: p0.entre.clone(), cst: p0.cst.clone(), desc: p0.desc.clone() };
            let mut res: Vec<(f64, Vec<f32>)> = Vec::new();
            UTILISEES.with(|u| u.borrow_mut().clear()); RES_OPS.with(|r| r.borrow_mut().clear());
            for pas in 0..=p.gold.len() {
                let bonne = p.gold.get(pas).map(|(o, x, y)| (*o, indice(x, p), indice(y, p)));
                AUTRES.with(|a| *a.borrow_mut() = pretes(p, pas));
                let (choix, _, l, vals) = pas_(&mut m, p, &res, pas, Some(bonne), taux);
                perte += l;
                n += 1;
                bons += usize::from(juste(choix, bonne));
                if let Some((o, x, y)) = bonne { res.push(resultat(&m, &vals, o, x, y).unwrap_or((0.0, vec![0f32; D]))); UTILISEES.with(|u| u.borrow_mut().extend([x, y])); RES_OPS.with(|r| r.borrow_mut().push(o)); }
            }
            if ep + pistes >= epoques && ep >= pre && let Some(x) = departager(&mut m, p, taux * 0.5) { parts += x as f64; vues += 1; }
        }
        if pistes > 0 && vues > 0 { println!("époque {ep} : pistes départagées sur {vues} problèmes, part des bonnes {:.3}", parts / vues as f64); }
        if let Some(f) = &courbe { ligne_de_courbe(f, &mut m, &mes, (ep, ordre.len(), ordre.len()), (perte, n, bons)); }
        // `PRE_SEUL=1` : le préapprentissage seul, sans mesure (à enregistrer avec SAUVER).
        if std::env::var("PRE_SEUL").is_ok_and(|x| x == "1") { println!("préapprentissage, époque {ep} : perte {:.3}, étape {:.1} %", perte / n as f64, 100.0 * bons as f64 / n as f64); continue; }
        // Mesure à chaque époque : le modèle ne bouge plus, les sens des traits restent en cache.
        GEL.with(|g| g.set(true));
        let (mut nm, mut bm) = (0, 0);
        let mut diag: std::collections::BTreeMap<&str, usize> = Default::default();
        let mut r: Vec<(f32, bool)> = Vec::new();
        let mut lignes: Vec<String> = Vec::new();
        for p in &mes {
            let mut res: Vec<(f64, Vec<f32>)> = Vec::new();
            UTILISEES.with(|u| u.borrow_mut().clear()); RES_OPS.with(|r| r.borrow_mut().clear());
            for pas in 0..=p.gold.len() {
                let bonne = p.gold.get(pas).map(|(o, x, y)| (*o, indice(x, p), indice(y, p)));
                AUTRES.with(|a| *a.borrow_mut() = pretes(p, pas));
                let (choix, _, _, vals) = pas_(&mut m, p, &res, pas, None, 0.0);
                nm += 1;
                bm += usize::from(juste(choix, bonne));
                // Diagnostic : quelle sorte d'erreur (dernière époque).
                if ep + 1 == epoques && !juste(choix, bonne) {
                    let sorte = match (choix, bonne) {
                        (None, _) => "s'arrête trop tôt",
                        (_, None) => "ne s'arrête pas",
                        (Some((o, x, y)), Some((bo, bx, by))) => {
                            let memes = (x == bx && y == by) || (x == by && y == bx && (o == 0 || o == 2) && o == bo);
                            if o != bo && ((x == bx && y == by) || (x == by && y == bx)) { "bons nombres, mauvaise opération" }
                            else if o == bo && x == by && y == bx { "nombres inversés" }
                            else if memes { "équivalent" }
                            else if o == bo && (x == bx || y == by || x == by || y == bx) { "bonne opération, un nombre faux" }
                            else if o == bo { "bonne opération, deux nombres faux" }
                            else if x == bx || y == by || x == by || y == bx { "un bon nombre, mauvaise opération" }
                            else { "tout faux" }
                        }
                    };
                    *diag.entry(sorte).or_insert(0usize) += 1;
                }
                if let Some((o, x, y)) = bonne { res.push(resultat(&m, &vals, o, x, y).unwrap_or((0.0, vec![0f32; D]))); UTILISEES.with(|u| u.borrow_mut().extend([x, y])); RES_OPS.with(|r| r.borrow_mut().push(o)); }
            }
            let mut res: Vec<(f64, Vec<f32>)> = Vec::new();
            UTILISEES.with(|u| u.borrow_mut().clear()); RES_OPS.with(|r| r.borrow_mut().clear());
            let mut surete = 1.0f32;
            let mut reponse = None;
            for pas in 0..PAS_MAX {
                let (choix, s, _, vals) = pas_(&mut m, p, &res, pas, None, 0.0);
                surete = surete.min(s);
                match choix {
                    None => { reponse = res.last().map(|x| x.0); break; }
                    Some((o, x, y)) => match resultat(&m, &vals, o, x, y) { Some(v) => { res.push(v); UTILISEES.with(|u| u.borrow_mut().extend([x, y])); RES_OPS.with(|r| r.borrow_mut().push(o)); } None => break },
                }
            }
            // Filtre : chaque nombre de l'énoncé a servi (sinon, la sûreté tombe à 0).
            let tous = UTILISEES.with(|u| (0..p.nq.len()).all(|i| u.borrow().contains(&i)));
            if let Some(v) = reponse && v > 0.0 && (v - v.round()).abs() < 1e-6 { r.push((if tous || !FILTRE_TOUS { surete } else { -1.0 }, (v - p.att).abs() < 1e-6)); }
            lignes.push(format!("{}\t{}\t{}\t{}\t{}", p.k, p.att, reponse.map_or("-".to_string(), |v| format!("{v}")), surete, tous));
        }
        let ligne: Vec<String> = [-1.0f32, 0.0, 0.1, 0.2, 0.3, 0.5].iter().map(|&s| { let q: Vec<_> = r.iter().filter(|x| x.0 >= s).collect(); let j = q.iter().filter(|x| x.1).count(); format!("≥{s}: {j} justes/{} faux", q.len() - j) }).collect();
        if ep + 1 == epoques && let Some(f) = &sortie_reponses { std::fs::write(f, lignes.join("\n")).unwrap(); }
        if ep + 1 == epoques { let mut d: Vec<_> = diag.iter().collect(); d.sort_by(|a, b| b.1.cmp(a.1)); println!("erreurs d'étape (sur {nm}) : {}", d.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(" ; ")); }
        if ep + 1 == epoques {
            // Faisceau : la réponse qui réunit le plus de probabilité parmi les pistes finies.
            let mut rf: Vec<(f32, bool, bool)> = Vec::new();
            let mut lignes_f: Vec<String> = Vec::new();
            // v18 : les faisceaux des problèmes de mesure sont calculés en parallèle (modèle figé, un cache par cœur).
            let largeur = std::env::var("LARGEUR").ok().and_then(|x| x.parse().ok()).unwrap_or(10);
            let coeurs: usize = std::env::var("COEURS").ok().and_then(|x| x.parse().ok()).unwrap_or(4).max(1);
            let mr = &m;
            let tous_f: Vec<Vec<(f32, f64, bool, String, Vec<usize>)>> = std::thread::scope(|sc| {
                let ch = mes.len().div_ceil(coeurs).max(1);
                let hs: Vec<_> = mes.chunks(ch).map(|part| sc.spawn(move || { GEL.with(|g| g.set(true)); part.iter().map(|p| faisceau(mr, p, largeur)).collect::<Vec<_>>() })).collect();
                hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
            });
            for (p, f) in mes.iter().zip(tous_f) {
                if f.is_empty() { continue; }
                let total: f32 = f.iter().map(|x| x.0.exp()).sum();
                let mut par: Vec<(f64, f32, bool)> = Vec::new();
                let mut ops_de: Vec<String> = Vec::new();
                // v18 : le détail du calcul de la meilleure piste de chaque réponse (« *n0:c3 +r0:n1 » :
                // opération, puis d'où vient chaque valeur et son numéro), pour un vérificateur d'unités.
                let mut det_de: Vec<String> = Vec::new();
                let nq = p.nq.len();
                let nom = |i: usize| if i < nq { format!("n{i}") } else if i < nq + nb_c() { format!("c{}", i - nq) } else { format!("r{}", i - nq - nb_c()) };
                for (l, v, tous, ops, u) in &f {
                    if let Some((i, e)) = par.iter_mut().enumerate().find(|(_, e)| (e.0 - v).abs() < 1e-6) { e.1 += l.exp(); e.2 |= *tous; let _ = i; } else {
                        par.push((*v, l.exp(), *tous));
                        ops_de.push(format!("{ops}~{l}"));
                        let les_ops: Vec<char> = ops.split('~').next().unwrap_or("").chars().filter(|c| OPS.contains(c)).collect();
                        det_de.push(les_ops.iter().zip(u.chunks(2)).map(|(o, xy)| format!("{o}{}:{}", nom(xy[0]), nom(xy[1]))).collect::<Vec<_>>().join(" "));
                    }
                }
                let mut ordre: Vec<usize> = (0..par.len()).collect();
                ordre.sort_by(|&a, &b| par[b].1.total_cmp(&par[a].1));
                // Toutes les réponses possibles (au plus 6) : valeur, part de probabilité, rang, tous les nombres, opérations.
                for (rang, &i) in ordre.iter().take(6).enumerate() {
                    lignes_f.push(format!("{}\t{}\t{}\t{}\t{}\t{rang}\t{}\t{}\t{}", p.k, p.att, par[i].0, par[i].1 / total, par[i].2, ops_de[i], p.nq.len(), det_de[i]));
                }
                let (v, masse, tous) = par[ordre[0]];
                if v > 0.0 && (v - v.round()).abs() < 1e-6 { rf.push((masse / total, tous, (v - p.att).abs() < 1e-6)); }
            }
            if let Some(f) = &sortie_reponses { std::fs::write(format!("{f}.faisceau"), lignes_f.join("\n")).unwrap(); }
            for filtre in [false, true] {
                let ligne: Vec<String> = [0.0f32, 0.3, 0.5, 0.7, 0.9].iter().map(|&s| { let q: Vec<_> = rf.iter().filter(|x| x.0 >= s && (x.1 || !filtre)).collect(); let j = q.iter().filter(|x| x.2).count(); format!("≥{s}: {j}/{}", q.len() - j) }).collect();
                println!("faisceau{} (justes/fausses) : {}", if filtre { " + tous les nombres" } else { "" }, ligne.join("  "));
            }
        }
        println!("époque {ep} : perte {:.3}, étape {:.1} % (appris) / {:.1} % (jamais vu) | {}", perte / n as f64, 100.0 * bons as f64 / n as f64, 100.0 * bm as f64 / nm as f64, ligne.join("  "));
        // 04/12 : les poids de l'époque, gardés à chaque fin d'époque (un arrêt ne perd que l'époque en cours).
        if let Ok(f) = std::env::var("SAUVER") { let tmp = format!("{f}.en-cours"); std::fs::write(&tmp, m.en_octets()).expect("poids écrits"); std::fs::rename(&tmp, format!("{f}.derniere-epoque")).expect("poids renommés"); println!("poids de l'époque {ep} enregistrés"); }
    }
    if let Ok(f) = std::env::var("SAUVER") { std::fs::write(&f, m.en_octets()).expect("poids écrits"); println!("poids enregistrés : {f}"); }
}
