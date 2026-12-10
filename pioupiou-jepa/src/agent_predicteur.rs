// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Essais sur le prédicteur du JEPA agent (01/12, accord de Tony) : rien d'installé.
//! - Un quatrième monde, un shell imité plus grand (8 fichiers, 5 dossiers) ; aucune commande lancée.
//! - A « relecture » : à chaque pas, les faits lus dans le sens prédit sont ré-encodés.
//! - B « 4 pas » : le prédicteur apprend sur plusieurs actions enchaînées.
//!
//! Les vérifications exactes du monde sont celles de `jepa_action` (`verifier`, `avancer`), inchangées.

use pioupiou_jepa::jepa_action::*;
use std::collections::HashSet;

/// Numéro du grand shell dans l'univers agrandi.
pub const GRAND: usize = 3;
pub const G_DOSSIERS: [&str; 5] = [".", "logs", "out", "src", "tmp"];
pub const G_FICHIERS: [&str; 8] = ["notes.txt", "app.log", "data.csv", "rapport.txt", "liste.txt", "erreurs.log", "ventes.csv", "lisez.md"];

/// Un passage et ses suites dans la même marche : état de départ, puis (action, état d'après).
pub type Chaine = (Etat, Vec<(usize, Etat)>);

fn chemin(d: &str, f: &str) -> String {
    if d == "." { f.to_string() } else { format!("{d}/{f}") }
}

/// L'univers installé, suivi du grand shell (mêmes règles que le petit).
pub fn univers() -> Univers {
    let mut u = Univers::nouveau();
    let mut faits = vec![];
    let mut fait = |u: &mut Univers, s: String| -> u16 {
        let i = u.faits.len() as u16;
        u.faits.push(format!("grand:{s}"));
        faits.push(i);
        i
    };
    let dossiers: Vec<Vec<u16>> = G_DOSSIERS.iter().map(|d| if *d == "." { vec![] } else { vec![fait(&mut u, format!("dossier {d}"))] }).collect();
    // Pour chaque chemin : existe, écrit, parti, copie, montre cat / wc / grep.
    let mut ls = vec![];
    let mut faits_de = vec![];
    for d in G_DOSSIERS {
        ls.push(fait(&mut u, format!("montre ls {d}")));
        let l: Vec<[u16; 7]> = G_FICHIERS.iter().map(|f| {
            let p = chemin(d, f);
            ["existe", "ecrit", "parti", "copie", "montre cat", "montre wc", "montre grep"].map(|k| fait(&mut u, format!("{k} {p}")))
        }).collect();
        faits_de.push(l);
    }
    let mut actions = vec![];
    let mut ajouter = |u: &mut Univers, nom: String, pre: Vec<u16>, ajout: Vec<u16>, retrait: Vec<u16>, sensible: bool| {
        actions.push(u.actions.len());
        u.actions.push(Action { nom, monde: GRAND, pre, ajout, retrait, sensible });
    };
    for (i, d) in G_DOSSIERS.iter().enumerate() {
        if *d != "." {
            ajouter(&mut u, format!("mkdir -p {d}"), vec![], dossiers[i].clone(), vec![], false);
        }
        ajouter(&mut u, if *d == "." { "ls".into() } else { format!("ls {d}") }, dossiers[i].clone(), vec![ls[i]], vec![], false);
        for (j, f) in G_FICHIERS.iter().enumerate() {
            let p = chemin(d, f);
            let [existe, ecrit, parti, copie, cat, wc, grep] = faits_de[i][j];
            ajouter(&mut u, format!("echo \"bonjour\" > {p}"), dossiers[i].clone(), vec![existe, ecrit], vec![parti, copie], false);
            ajouter(&mut u, format!("cat {p}"), vec![existe], vec![cat], vec![], false);
            ajouter(&mut u, format!("wc -l {p}"), vec![existe], vec![wc], vec![], false);
            ajouter(&mut u, format!("grep -n \"erreur\" {p}"), vec![existe], vec![grep], vec![], false);
            ajouter(&mut u, format!("rm {p}"), vec![existe], vec![parti], vec![existe, ecrit, copie], true);
            for (k, d2) in G_DOSSIERS.iter().enumerate() {
                if k == i {
                    continue;
                }
                let q = chemin(d2, f);
                let mut pre = vec![existe];
                pre.extend(&dossiers[k]);
                let [cible, ecrit_q, parti_q, copie_q, ..] = faits_de[k][j];
                ajouter(&mut u, format!("cp {p} {q}"), pre.clone(), vec![cible, copie_q], vec![ecrit_q, parti_q], false);
                ajouter(&mut u, format!("mv {p} {q}"), pre, vec![cible, copie_q, parti], vec![existe, ecrit, copie, ecrit_q, parti_q], false);
            }
        }
    }
    u.mondes.push(Monde { nom: "grand", faits, actions });
    u
}

/// Un départ ; le grand shell a le sien, comme le petit.
pub fn depart(u: &Univers, monde: usize, a: &mut Alea) -> Etat {
    if monde != GRAND {
        return depart_au_hasard(u, monde, a);
    }
    let num = |s: String| u.mondes[GRAND].faits.iter().copied().find(|&f| u.faits[f as usize] == format!("grand:{s}")).unwrap();
    loop {
        let (mut e, mut la, mut fichiers) = (Etat::new(), vec!["."], 0);
        for d in &G_DOSSIERS[1..] {
            if a.borne(2) == 0 {
                e.insert(num(format!("dossier {d}")));
                la.push(d);
            }
        }
        for f in G_FICHIERS {
            if a.borne(2) == 0 {
                e.insert(num(format!("existe {}", chemin(la[a.borne(la.len())], f))));
                fichiers += 1;
            }
        }
        if fichiers > 0 {
            return e;
        }
    }
}

/// Un but ; dans le grand shell, 4 à 10 actions au hasard et au moins 3 faits nouveaux demandés.
pub fn but(u: &Univers, monde: usize, depart: &Etat, a: &mut Alea) -> Option<Vec<u16>> {
    if monde != GRAND {
        return but_au_hasard(u, monde, depart, a);
    }
    for _ in 0..20 {
        let mut e = depart.clone();
        for _ in 0..(4 + a.borne(7)) {
            let p = u.possibles(monde, &e);
            e = u.appliquer(&e, p[a.borne(p.len())]).unwrap();
        }
        let mut n: Vec<u16> = e.difference(depart).copied().collect();
        if n.len() < 3 {
            continue;
        }
        for i in (1..n.len()).rev() {
            n.swap(i, a.borne(i + 1));
        }
        let mut b = n[..3].to_vec();
        b.extend(n[3..].iter().filter(|_| a.borne(3) == 0));
        b.sort();
        return Some(b);
    }
    None
}

/// Les marches au hasard, en chaînes glissantes de `pas` actions au plus. Une chaîne s'arrête avant
/// le premier état retenu : aucun état retenu n'est jamais vu. Mêmes tirages que `passages`.
pub fn chaines(u: &Univers, monde: usize, n: usize, graine: u64, pas: usize, retenu: &dyn Fn(&Etat) -> bool) -> Vec<Chaine> {
    let mut a = Alea::new(graine);
    let mut v = vec![];
    let longueur = match monde { CUBES => 30, SHELL => 12, GRAND => 16, _ => 8 };
    let mut faits = 0;
    while faits < n {
        let mut marche = vec![(usize::MAX, depart(u, monde, &mut a))];
        for _ in 0..longueur {
            let e = &marche.last().unwrap().1;
            let p = u.possibles(monde, e);
            let act = p[a.borne(p.len())];
            let s = u.appliquer(e, act).unwrap();
            marche.push((act, s));
            faits += 1;
            if faits == n {
                break;
            }
        }
        for i in 0..marche.len() - 1 {
            if retenu(&marche[i].1) {
                continue;
            }
            let suite: Vec<_> = marche[i + 1..].iter().take(pas).take_while(|(_, s)| !retenu(s)).cloned().collect();
            if !suite.is_empty() {
                v.push((marche[i].1.clone(), suite));
            }
        }
    }
    v
}

// ——— B : apprendre sur plusieurs pas ———

/// Où commence chaque partie des poids (même ordre que « PACT1 »).
struct Parts { ef: usize, be: usize, ea: usize, w1: usize, b1: usize, w2: usize, b2: usize, dw: usize, db: usize, fin: usize }

fn parts(nf: usize, na: usize) -> Parts {
    let ef = 0;
    let be = ef + nf * D;
    let ea = be + D;
    let w1 = ea + na * D;
    let b1 = w1 + 2 * D * H;
    let w2 = b1 + H;
    let b2 = w2 + H * D;
    let dw = b2 + D;
    let db = dw + nf * D;
    Parts { ef, be, ea, w1, b1, w2, b2, dw, db, fin: db + nf }
}

struct Passe { x: Vec<f32>, h: Vec<f32>, sortie: Vec<f32> }

fn encoder(p: &[f32], q: &Parts, e: &Etat) -> Vec<f32> {
    let mut z = p[q.be..q.be + D].to_vec();
    for &f in e {
        let o = q.ef + f as usize * D;
        for (a, b) in z.iter_mut().zip(&p[o..o + D]) {
            *a += b;
        }
    }
    z
}

fn passe(p: &[f32], q: &Parts, z: &[f32], a: usize) -> Passe {
    let mut x = z.to_vec();
    x.extend_from_slice(&p[q.ea + a * D..q.ea + (a + 1) * D]);
    let mut h = p[q.b1..q.b1 + H].to_vec();
    for (i, &xi) in x.iter().enumerate() {
        for (hj, w) in h.iter_mut().zip(&p[q.w1 + i * H..q.w1 + (i + 1) * H]) {
            *hj += xi * w;
        }
    }
    h.iter_mut().for_each(|v| *v = v.max(0.0));
    let mut sortie: Vec<f32> = z.iter().zip(&p[q.b2..q.b2 + D]).map(|(a, b)| a + b).collect();
    for (j, &hj) in h.iter().enumerate() {
        if hj != 0.0 {
            for (s, w) in sortie.iter_mut().zip(&p[q.w2 + j * D..q.w2 + (j + 1) * D]) {
                *s += hj * w;
            }
        }
    }
    Passe { x, h, sortie }
}

/// Le gradient d'une passe, `dp` étant celui de sa sortie ; rend celui du sens d'entrée.
fn retour(p: &[f32], q: &Parts, ps: &Passe, a: usize, dp: &[f32], g: &mut [f32]) -> Vec<f32> {
    let mut dz = dp.to_vec();
    for i in 0..D {
        g[q.b2 + i] += dp[i];
    }
    let mut dh = vec![0.0f32; H];
    for j in 0..H {
        if ps.h[j] > 0.0 {
            let o = q.w2 + j * D;
            let mut acc = 0.0;
            for i in 0..D {
                g[o + i] += ps.h[j] * dp[i];
                acc += p[o + i] * dp[i];
            }
            dh[j] = acc;
            g[q.b1 + j] += acc;
        }
    }
    for i in 0..2 * D {
        let o = q.w1 + i * H;
        let (gl, pl, xi) = (&mut g[o..o + H], &p[o..o + H], ps.x[i]);
        let mut acc = 0.0;
        for j in 0..H {
            gl[j] += xi * dh[j];
            acc += pl[j] * dh[j];
        }
        if i < D { dz[i] += acc } else { g[q.ea + a * D + i - D] += acc }
    }
    dz
}

fn sonde(p: &[f32], q: &Parts, u: &Univers, monde: usize, z: &[f32], vrai: &Etat, g: &mut [f32]) -> Vec<f32> {
    let mut dz = vec![0.0f32; D];
    for &f in &u.mondes[monde].faits {
        let o = q.dw + f as usize * D;
        let w = &p[o..o + D];
        let l = p[q.db + f as usize] + w.iter().zip(z).map(|(a, b)| a * b).sum::<f32>();
        let dl = 1.0 / (1.0 + (-l).exp()) - if vrai.contains(&f) { 1.0 } else { 0.0 };
        g[q.db + f as usize] += dl;
        for i in 0..D {
            g[o + i] += dl * z[i];
            dz[i] += dl * w[i];
        }
    }
    dz
}

/// Le gradient d'une chaîne ; rend sa perte. Avec un seul pas, c'est la perte de `jepa_action`.
/// Les erreurs des pas sont moyennées ; les cibles sont sans gradient ; la sonde ne lit que l'encodeur.
fn gradient(p: &[f32], q: &Parts, u: &Univers, c: &Chaine, g: &mut [f32]) -> f32 {
    let (s, suite) = c;
    let monde = u.actions[suite[0].0].monde;
    let z = encoder(p, q, s);
    let cible = encoder(p, q, &suite[0].1);
    let mut dz = sonde(p, q, u, monde, &z, s, g);
    let dcible = sonde(p, q, u, monde, &cible, &suite[0].1, g);
    let inv = 1.0 / suite.len() as f32;
    let mut perte = 0.0;
    let mut passes = vec![];
    let mut zk = z;
    for (a, sk) in suite {
        let ps = passe(p, q, &zk, *a);
        let ck = encoder(p, q, sk);
        let d: Vec<f32> = ps.sortie.iter().zip(&ck).map(|(x, y)| x - y).collect();
        perte += inv * d.iter().map(|v| v * v).sum::<f32>();
        zk = ps.sortie.clone();
        passes.push((ps, *a, d));
    }
    let mut amont = vec![0.0f32; D];
    for (ps, a, d) in passes.iter().rev() {
        let dp: Vec<f32> = d.iter().zip(&amont).map(|(x, y)| 2.0 * inv * x + y).collect();
        amont = retour(p, q, ps, *a, &dp, g);
    }
    for i in 0..D {
        dz[i] += amont[i];
        g[q.be + i] += dz[i] + dcible[i];
    }
    for (e, d) in [(s, &dz), (&suite[0].1, &dcible)] {
        for &f in e {
            for i in 0..D {
                g[q.ef + f as usize * D + i] += d[i];
            }
        }
    }
    perte
}

/// Apprend sur des chaînes, depuis `m` (Adam, mêmes réglages que `jepa_action`).
pub fn apprendre(m: &JepaAction, u: &Univers, donnees: &[Chaine], r: &Reglages) -> (JepaAction, Vec<f32>) {
    let q = parts(u.faits.len(), u.actions.len());
    let tete = m.en_octets();
    let mut p: Vec<f32> = tete[13..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    assert_eq!(p.len(), q.fin);
    let n = p.len();
    let (mut m1, mut m2, mut g) = (vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]);
    let mut t = 0i32;
    let mut ordre: Vec<usize> = (0..donnees.len()).collect();
    let mut a = Alea::new(r.graine ^ 0xA5A5);
    let mut pertes = vec![];
    for _ in 0..r.epoques {
        for i in (1..ordre.len()).rev() {
            ordre.swap(i, a.borne(i + 1));
        }
        let mut somme = 0.0;
        for lot in ordre.chunks(r.lot) {
            g.fill(0.0);
            for &k in lot {
                somme += gradient(&p, &q, u, &donnees[k], &mut g);
            }
            t += 1;
            let (c1, c2) = (1.0 - 0.9f32.powi(t), 1.0 - 0.999f32.powi(t));
            let inv = 1.0 / lot.len() as f32;
            for i in 0..n {
                let gi = g[i] * inv;
                m1[i] = 0.9 * m1[i] + 0.1 * gi;
                m2[i] = 0.999 * m2[i] + 0.001 * gi * gi;
                p[i] -= r.pas * (m1[i] / c1) / ((m2[i] / c2).sqrt() + 1e-8);
            }
        }
        pertes.push(somme / donnees.len() as f32);
    }
    let mut o = tete[..13].to_vec();
    for v in &p {
        o.extend(v.to_le_bytes());
    }
    (JepaAction::depuis_octets(u, &o).expect("mêmes dimensions"), pertes)
}

// ——— A : relire à chaque pas ———

/// Le sens d'après ; avec `relire`, les faits lus sont ré-encodés (la dérive est effacée).
pub fn pas_predit(m: &JepaAction, u: &Univers, monde: usize, z: &[f32], a: usize, relire: bool) -> Vec<f32> {
    let z = m.predire(z, a);
    if relire { m.encoder(&m.faits_lus(u, monde, &z)) } else { z }
}

/// La recherche de `jepa_action::decider`, avec relecture : le plan rendu est vérifié en entier par
/// les règles exactes, comme l'original ; sinon abstention.
pub fn decider(m: &JepaAction, u: &Univers, monde: usize, depart: &Etat, but: &[u16], r: Recherche, relire: bool) -> (Decision, Trace) {
    if but.iter().all(|f| depart.contains(f)) {
        return (Decision::Fini, Trace::default());
    }
    let plans = plans_predits(m, u, monde, depart, but, r, relire);
    let mut t = Trace { predits: plans.len(), refuses: 0 };
    if plans.is_empty() {
        return (Decision::Abstention(Raison::PasDePlan), t);
    }
    for p in plans {
        if u.verifier(depart, &p, but) {
            return (Decision::Plan(p), t);
        }
        t.refuses += 1;
    }
    (Decision::Abstention(Raison::PlanFaux), t)
}

fn plans_predits(m: &JepaAction, u: &Univers, monde: usize, depart: &Etat, but: &[u16], r: Recherche, relire: bool) -> Vec<Vec<usize>> {
    let note = |z: &[f32]| -> (Etat, f32) {
        let l = m.lire(u, monde, z);
        let n = but.iter().map(|f| l.iter().find(|x| x.0 == *f).map_or(1e-6, |x| x.1).max(1e-6).ln()).sum();
        (l.iter().filter(|x| x.1 >= 0.5).map(|x| x.0).collect(), n)
    };
    let z0 = m.encoder(depart);
    let (f0, _) = note(&z0);
    let mut vus: HashSet<Etat> = HashSet::from([f0.clone()]);
    let mut front = vec![(z0, f0, Vec::<usize>::new(), 0.0f32)];
    let mut trouves = vec![];
    for _ in 0..r.horizon {
        let mut suivants = vec![];
        for (z, faits, plan, _) in &front {
            for a in u.possibles(monde, faits) {
                let z2 = m.predire(z, a);
                let (f2, n) = note(&z2);
                if !vus.insert(f2.clone()) {
                    continue;
                }
                let mut p2 = plan.clone();
                p2.push(a);
                if but.iter().all(|f| f2.contains(f)) {
                    trouves.push(p2);
                    if trouves.len() >= r.essais {
                        return trouves;
                    }
                    continue;
                }
                suivants.push((if relire { m.encoder(&f2) } else { z2 }, f2, p2, n));
            }
        }
        if suivants.is_empty() {
            break;
        }
        suivants.sort_by(|a, b| b.3.total_cmp(&a.3));
        suivants.truncate(r.faisceau);
        front = suivants;
    }
    trouves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_grand_shell_garde_les_regles_et_les_rm_sensibles() {
        let u = univers();
        assert_eq!(u.mondes[GRAND].faits.len(), 4 + 5 + 40 * 7);
        assert_eq!(u.mondes[GRAND].actions.len(), 4 + 5 + 40 * 5 + 40 * 4 * 2);
        assert!(u.mondes[GRAND].actions.iter().all(|&a| u.actions[a].sensible == u.actions[a].nom.starts_with("rm ")));
        let mut a = Alea::new(4);
        for _ in 0..20 {
            let e = depart(&u, GRAND, &mut a);
            let b = but(&u, GRAND, &e, &mut a).unwrap();
            assert!(b.iter().filter(|f| !e.contains(f)).count() >= 3);
        }
    }

    /// Aucun état retenu dans les chaînes.
    #[test]
    fn les_chaines_ne_montrent_aucun_etat_retenu() {
        let u = univers();
        let retenu = |e: &Etat| e.iter().map(|&f| f as u64).sum::<u64>() % 2 == 0;
        for m in [RICUICUI, SHELL, CUBES, GRAND] {
            let c = chaines(&u, m, 400, 3, 4, &retenu);
            assert!(!c.is_empty());
            for (e, s) in &c {
                assert!(!retenu(e) && s.len() <= 4 && s.iter().all(|x| !retenu(&x.1)));
                let mut x = e.clone();
                for (a, y) in s {
                    x = u.appliquer(&x, *a).unwrap();
                    assert_eq!(&x, y);
                }
            }
        }
    }

    /// Le gradient écrit à la main est celui de la perte (différences finies, sur le prédicteur).
    #[test]
    fn le_gradient_sur_quatre_pas_est_juste() {
        let u = univers();
        let m = JepaAction::neuf(&u, 2);
        let q = parts(u.faits.len(), u.actions.len());
        let o = m.en_octets();
        let p: Vec<f32> = o[13..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let c = chaines(&u, SHELL, 12, 1, 4, &|_| false).remove(0);
        assert_eq!(c.1.len(), 4);
        let mut g = vec![0.0; p.len()];
        gradient(&p, &q, &u, &c, &mut g);
        // Les poids du prédicteur et de l'action (pas l'encodeur ni la sonde : la perte rendue ne les compte pas).
        let choix: Vec<usize> = (q.ea + c.1[0].0 * D..q.ea + c.1[0].0 * D + 6).chain((q.b1..q.b1 + H).step_by(40)).chain(q.b2..q.b2 + 6).collect();
        let mut verifies = 0;
        for i in choix {
            let f = |d: f32| {
                let mut p2 = p.clone();
                p2[i] += d;
                gradient(&p2, &q, &u, &c, &mut vec![0.0; p.len()])
            };
            // Le gradient est entre les pentes à gauche et à droite (le seuil du relu peut être entre les deux).
            let (f0, droite, gauche) = (f(0.0), f(1e-2), f(-1e-2));
            let (pd, pg) = ((droite - f0) / 1e-2, (f0 - gauche) / 1e-2);
            let marge = 0.05 * (0.2 + pd.abs().max(pg.abs()));
            assert!(g[i] > pd.min(pg) - marge && g[i] < pd.max(pg) + marge, "poids {i} : {pg} / {pd} contre {}", g[i]);
            verifies += 1;
        }
        assert!(verifies > 10);
    }

    /// À un seul pas, l'apprentissage est celui de `jepa_action` ; sans relecture, la décision aussi.
    #[test]
    fn a_un_pas_et_sans_relecture_rien_ne_change() {
        let u = univers();
        let d = chaines(&u, SHELL, 1500, 11, 1, &|_| false);
        let plat: Vec<_> = d.iter().map(|(e, s)| (e.clone(), s[0].0, s[0].1.clone())).collect();
        assert_eq!(plat, passages(&u, SHELL, 1500, 11));
        let r = Reglages { epoques: 4, ..Reglages::default() };
        let mut m0 = JepaAction::neuf(&u, 1);
        let p0 = m0.apprendre(&u, &plat, &r);
        let (m1, p1) = apprendre(&JepaAction::neuf(&u, 1), &u, &d, &r);
        for (a, b) in p0.iter().zip(&p1) {
            assert!((a - b).abs() < 0.03 * a, "{p0:?} {p1:?}");
        }
        let mut a = Alea::new(5);
        for _ in 0..20 {
            let e = depart(&u, SHELL, &mut a);
            let Some(b) = but(&u, SHELL, &e, &mut a) else { continue };
            let rech = Recherche { horizon: 4, faisceau: 16, ..Recherche::default() };
            let (x, y) = (m1.decider(&u, SHELL, &e, &b, rech), decider(&m1, &u, SHELL, &e, &b, rech, false));
            assert_eq!(x.0, y.0);
            if let Decision::Plan(p) = decider(&m1, &u, SHELL, &e, &b, rech, true).0 {
                assert!(u.verifier(&e, &p, &b));
            }
        }
    }
}
