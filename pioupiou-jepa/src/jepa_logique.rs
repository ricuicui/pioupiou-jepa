// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le JEPA logique (09/12, BBH) : un compositeur appris qui évalue une proposition (vrai / faux) à partir de son
//! arbre. Chaque feuille (True, False) a un vecteur appris ; « not », « and », « or » sont des couches apprises qui
//! composent les vecteurs de leurs enfants ; une dernière couche lit vrai ou faux. Aucune table de vérité n'est
//! écrite : tout est appris sur des propositions générées au hasard (`apprendre`, bin `apprendre_logique`), jamais
//! sur les questions d'un banc.
//!
//! La lecture (analyse de l'expression, ou de la chaîne « X says Y lies ») ne fait que construire l'arbre ; la
//! valeur vient du compositeur. Poids : `poids-preentraines/logique/compositeur.bin`, chiffré.

/// Taille des vecteurs.
pub const D: usize = 12;

/// Une proposition.
#[derive(Debug, Clone, PartialEq)]
pub enum Arbre {
    Feuille(bool),
    Non(Box<Arbre>),
    Et(Box<Arbre>, Box<Arbre>),
    Ou(Box<Arbre>, Box<Arbre>),
}

impl Arbre {
    /// La vraie valeur, seulement pour générer les exemples d'apprentissage et les tests.
    pub fn valeur(&self) -> bool {
        match self {
            Arbre::Feuille(v) => *v,
            Arbre::Non(a) => !a.valeur(),
            Arbre::Et(a, b) => a.valeur() && b.valeur(),
            Arbre::Ou(a, b) => a.valeur() || b.valeur(),
        }
    }
}

// ——— Lecture ———

/// « not ( True ) and ( True ) is » : l'arbre, avec la priorité habituelle (not, puis and, puis or).
pub fn expression(texte: &str) -> Option<Arbre> {
    let t = texte.trim().trim_end_matches('?').trim_end();
    let t = t.strip_suffix(" is").unwrap_or(t);
    let espace = t.replace('(', " ( ").replace(')', " ) ");
    let jetons: Vec<&str> = espace.split_whitespace().collect();
    if jetons.is_empty() || !jetons.iter().all(|j| matches!(*j, "True" | "False" | "not" | "and" | "or" | "(" | ")")) {
        return None;
    }
    let mut k = 0;
    let a = ou(&jetons, &mut k)?;
    (k == jetons.len()).then_some(a)
}

fn ou(j: &[&str], k: &mut usize) -> Option<Arbre> {
    let mut a = et(j, k)?;
    while j.get(*k) == Some(&"or") {
        *k += 1;
        a = Arbre::Ou(Box::new(a), Box::new(et(j, k)?));
    }
    Some(a)
}

fn et(j: &[&str], k: &mut usize) -> Option<Arbre> {
    let mut a = non(j, k)?;
    while j.get(*k) == Some(&"and") {
        *k += 1;
        a = Arbre::Et(Box::new(a), Box::new(non(j, k)?));
    }
    Some(a)
}

fn non(j: &[&str], k: &mut usize) -> Option<Arbre> {
    match *j.get(*k)? {
        "not" => {
            *k += 1;
            Some(Arbre::Non(Box::new(non(j, k)?)))
        }
        "(" => {
            *k += 1;
            let a = ou(j, k)?;
            (j.get(*k) == Some(&")")).then(|| *k += 1)?;
            Some(a)
        }
        "True" => {
            *k += 1;
            Some(Arbre::Feuille(true))
        }
        "False" => {
            *k += 1;
            Some(Arbre::Feuille(false))
        }
        _ => None,
    }
}

/// « Vina tells the truth. Helene says Vina lies. … Does Ka tell the truth? » : l'arbre de la dernière personne.
/// Dire qu'un autre ment, c'est « not » sa valeur ; dire qu'il dit vrai, c'est « not not ».
pub fn menteurs(texte: &str) -> Option<Arbre> {
    let t = texte.rsplit_once("Question:").map_or(texte, |x| x.1);
    let (corps, question) = t.trim().rsplit_once("Does ")?;
    let cible = question.trim().strip_suffix("tell the truth?")?.trim();
    let mut connus: Vec<(String, Arbre)> = Vec::new();
    for phrase in corps.split('.').map(str::trim).filter(|p| !p.is_empty()) {
        let (qui, a) = if let Some((qui, dit)) = phrase.split_once(" says ") {
            let (autre, ment) = if let Some(x) = dit.strip_suffix(" lies") {
                (x.trim(), true)
            } else {
                (dit.strip_suffix(" tells the truth")?.trim(), false)
            };
            let base = connus.iter().rev().find(|(n, _)| n == autre)?.1.clone();
            let a = if ment { Arbre::Non(Box::new(base)) } else { Arbre::Non(Box::new(Arbre::Non(Box::new(base)))) };
            (qui.trim(), a)
        } else if let Some(x) = phrase.strip_suffix(" lies") {
            (x.trim(), Arbre::Feuille(false))
        } else {
            (phrase.strip_suffix(" tells the truth")?.trim(), Arbre::Feuille(true))
        };
        connus.push((qui.to_string(), a));
    }
    connus.into_iter().rev().find(|(n, _)| n == cible).map(|x| x.1)
}

// ——— Le compositeur ———

/// Les poids : feuilles, not, and, or, lecture.
#[derive(Clone)]
pub struct Compositeur {
    feuilles: [[f32; D]; 2],
    non_w: Vec<f32>, // D × D
    non_b: [f32; D],
    et_w: Vec<f32>, // D × 2D
    et_b: [f32; D],
    ou_w: Vec<f32>, // D × 2D
    ou_b: [f32; D],
    lire_w: [f32; D],
    lire_b: f32,
}

/// Un nœud évalué, gardé pour le retour du gradient.
struct Noeud {
    sorte: u8, // 0 feuille, 1 not, 2 and, 3 or
    feuille: usize,
    enfants: [usize; 2],
    z: [f32; D],
}

struct Hasard(u64);
impl Hasard {
    fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn reel(&mut self) -> f32 {
        (self.suivant() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn sous(&mut self, n: usize) -> usize {
        (self.suivant() % n as u64) as usize
    }
}

impl Compositeur {
    fn nouveau(h: &mut Hasard) -> Compositeur {
        let mut v = |n: usize, e: f32| (0..n).map(|_| (h.reel() * 2.0 - 1.0) * e).collect::<Vec<f32>>();
        let f = v(2 * D, 1.0);
        let mut feuilles = [[0.0; D]; 2];
        feuilles[0].copy_from_slice(&f[..D]);
        feuilles[1].copy_from_slice(&f[D..]);
        let e1 = 1.0 / (D as f32).sqrt();
        let e2 = 1.0 / (2.0 * D as f32).sqrt();
        let lw = v(D, e1);
        let mut lire_w = [0.0; D];
        lire_w.copy_from_slice(&lw);
        Compositeur { feuilles, non_w: v(D * D, e1), non_b: [0.0; D], et_w: v(2 * D * D, e2), et_b: [0.0; D], ou_w: v(2 * D * D, e2), ou_b: [0.0; D], lire_w, lire_b: 0.0 }
    }

    fn evaluer(&self, a: &Arbre, bande: &mut Vec<Noeud>) -> usize {
        let n = match a {
            Arbre::Feuille(v) => Noeud { sorte: 0, feuille: usize::from(*v), enfants: [0; 2], z: self.feuilles[usize::from(*v)] },
            Arbre::Non(x) => {
                let i = self.evaluer(x, bande);
                let zi = bande[i].z;
                let mut z = [0.0; D];
                for (r, zr) in z.iter_mut().enumerate() {
                    *zr = (self.non_b[r] + (0..D).map(|c| self.non_w[r * D + c] * zi[c]).sum::<f32>()).tanh();
                }
                Noeud { sorte: 1, feuille: 0, enfants: [i, 0], z }
            }
            Arbre::Et(x, y) | Arbre::Ou(x, y) => {
                let i = self.evaluer(x, bande);
                let j = self.evaluer(y, bande);
                let (w, b, s) = if matches!(a, Arbre::Et(..)) { (&self.et_w, &self.et_b, 2) } else { (&self.ou_w, &self.ou_b, 3) };
                let (zi, zj) = (bande[i].z, bande[j].z);
                let mut z = [0.0; D];
                for (r, zr) in z.iter_mut().enumerate() {
                    let l = &w[r * 2 * D..(r + 1) * 2 * D];
                    *zr = (b[r] + (0..D).map(|c| l[c] * zi[c] + l[D + c] * zj[c]).sum::<f32>()).tanh();
                }
                Noeud { sorte: s, feuille: 0, enfants: [i, j], z }
            }
        };
        bande.push(n);
        bande.len() - 1
    }

    /// La probabilité que la proposition soit vraie.
    pub fn proba(&self, a: &Arbre) -> f32 {
        let mut bande = Vec::new();
        let r = self.evaluer(a, &mut bande);
        sigmoide(self.lire_b + (0..D).map(|c| self.lire_w[c] * bande[r].z[c]).sum::<f32>())
    }

    /// Un pas d'apprentissage ; renvoie la perte.
    fn pas(&mut self, a: &Arbre, vrai: bool, lr: f32) -> f32 {
        let mut bande = Vec::new();
        let r = self.evaluer(a, &mut bande);
        let p = sigmoide(self.lire_b + (0..D).map(|c| self.lire_w[c] * bande[r].z[c]).sum::<f32>());
        let y = if vrai { 1.0 } else { 0.0 };
        let g = p - y;
        let mut dz = vec![[0.0f32; D]; bande.len()];
        for c in 0..D {
            dz[r][c] = g * self.lire_w[c];
            self.lire_w[c] -= lr * g * bande[r].z[c];
        }
        self.lire_b -= lr * g;
        for k in (0..bande.len()).rev() {
            let n = &bande[k];
            let d = dz[k];
            match n.sorte {
                0 => {
                    for c in 0..D {
                        self.feuilles[n.feuille][c] -= lr * d[c];
                    }
                }
                1 => {
                    let i = n.enfants[0];
                    let zi = bande[i].z;
                    for rr in 0..D {
                        let gp = d[rr] * (1.0 - n.z[rr] * n.z[rr]);
                        for c in 0..D {
                            dz[i][c] += gp * self.non_w[rr * D + c];
                            self.non_w[rr * D + c] -= lr * gp * zi[c];
                        }
                        self.non_b[rr] -= lr * gp;
                    }
                }
                s => {
                    let (i, j) = (n.enfants[0], n.enfants[1]);
                    let (zi, zj) = (bande[i].z, bande[j].z);
                    let (w, b) = if s == 2 { (&mut self.et_w, &mut self.et_b) } else { (&mut self.ou_w, &mut self.ou_b) };
                    for rr in 0..D {
                        let gp = d[rr] * (1.0 - n.z[rr] * n.z[rr]);
                        for c in 0..D {
                            dz[i][c] += gp * w[rr * 2 * D + c];
                            dz[j][c] += gp * w[rr * 2 * D + D + c];
                            w[rr * 2 * D + c] -= lr * gp * zi[c];
                            w[rr * 2 * D + D + c] -= lr * gp * zj[c];
                        }
                        b[rr] -= lr * gp;
                    }
                }
            }
        }
        -(if vrai { p.max(1e-7).ln() } else { (1.0 - p).max(1e-7).ln() })
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut v: Vec<f32> = Vec::new();
        v.extend(self.feuilles.iter().flatten());
        v.extend(&self.non_w);
        v.extend(&self.non_b);
        v.extend(&self.et_w);
        v.extend(&self.et_b);
        v.extend(&self.ou_w);
        v.extend(&self.ou_b);
        v.extend(&self.lire_w);
        v.push(self.lire_b);
        let mut o = b"PLOGIQ1".to_vec();
        o.extend(v.iter().flat_map(|x| x.to_le_bytes()));
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Compositeur, String> {
        let o = crate::coffre::ouvrir(o)?;
        let o = o.strip_prefix(b"PLOGIQ1").ok_or("pas un compositeur logique")?;
        let n = 2 * D + D * D + D + 2 * (2 * D * D + D) + D + 1;
        if o.len() != 4 * n {
            return Err("taille inattendue".into());
        }
        let v: Vec<f32> = o.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let mut k = 0;
        let mut pris = |m: usize| {
            k += m;
            v[k - m..k].to_vec()
        };
        let mut c = Compositeur { feuilles: [[0.0; D]; 2], non_w: vec![], non_b: [0.0; D], et_w: vec![], et_b: [0.0; D], ou_w: vec![], ou_b: [0.0; D], lire_w: [0.0; D], lire_b: 0.0 };
        let f = pris(2 * D);
        c.feuilles[0].copy_from_slice(&f[..D]);
        c.feuilles[1].copy_from_slice(&f[D..]);
        c.non_w = pris(D * D);
        c.non_b.copy_from_slice(&pris(D));
        c.et_w = pris(2 * D * D);
        c.et_b.copy_from_slice(&pris(D));
        c.ou_w = pris(2 * D * D);
        c.ou_b.copy_from_slice(&pris(D));
        c.lire_w.copy_from_slice(&pris(D));
        c.lire_b = pris(1)[0];
        Ok(c)
    }
}

fn sigmoide(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// Une proposition au hasard, de profondeur `p` au plus ; les chaînes de « not » sont fréquentes (menteurs).
fn au_hasard(h: &mut Hasard, p: usize) -> Arbre {
    if p == 0 || h.sous(4) == 0 {
        return Arbre::Feuille(h.sous(2) == 1);
    }
    match h.sous(3) {
        0 => Arbre::Non(Box::new(au_hasard(h, p - 1))),
        1 => Arbre::Et(Box::new(au_hasard(h, p - 1)), Box::new(au_hasard(h, p - 1))),
        _ => Arbre::Ou(Box::new(au_hasard(h, p - 1)), Box::new(au_hasard(h, p - 1))),
    }
}

/// Une chaîne de 1 à 14 « not » sur une feuille (les menteurs).
fn chaine(h: &mut Hasard) -> Arbre {
    let mut a = Arbre::Feuille(h.sous(2) == 1);
    for _ in 0..1 + h.sous(14) {
        a = Arbre::Non(Box::new(a));
    }
    a
}

/// Apprend sur des propositions générées ; renvoie le compositeur et la justesse sur des propositions nouvelles.
pub fn apprendre(pas: usize, graine: u64) -> (Compositeur, f32) {
    let mut h = Hasard(graine | 1);
    let mut c = Compositeur::nouveau(&mut h);
    let mut perte = 0.0;
    for k in 0..pas {
        let lr = 0.05 * (1.0 - k as f32 / pas as f32).max(0.05);
        let p = 1 + h.sous(5);
        let a = if h.sous(3) == 0 { chaine(&mut h) } else { au_hasard(&mut h, p) };
        perte += c.pas(&a, a.valeur(), lr);
        if (k + 1) % 50_000 == 0 {
            eprintln!("pas {} : perte {:.4}", k + 1, perte / 50_000.0);
            perte = 0.0;
        }
    }
    let mut h2 = Hasard(graine.wrapping_mul(7919) | 1);
    let mut justes = 0;
    for k in 0..4000 {
        let p = 1 + h2.sous(5);
        let a = if k % 3 == 0 { chaine(&mut h2) } else { au_hasard(&mut h2, p) };
        justes += usize::from((c.proba(&a) >= 0.5) == a.valeur());
    }
    (c, justes as f32 / 4000.0)
}

/// Le compositeur livré, s'il est là.
pub fn compositeur() -> Option<&'static Compositeur> {
    static C: std::sync::OnceLock<Option<Compositeur>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let o = std::fs::read(crate::dossier_poids().join("poids-preentraines/logique/compositeur.bin")).ok()?;
        Compositeur::depuis_octets(&o).ok()
    })
    .as_ref()
}

// ——— Le marcheur (navigate), en JEPA ———
//
// L'encodeur de sens lit chaque phrase de la marche ; un prédicteur appris (deux têtes sur le vecteur de sens) dit
// quel pas elle demande (sens et nombre). Appris sur des phrases générées, jamais sur un banc. L'outil exact
// (`revient`) n'exécute que les pas prédits : il les additionne et dit si l'on est revenu au départ.

/// Les sortes de pas : avant, arrière, gauche, droite, tourner à gauche, à droite, demi-tour, rien.
pub const SORTES_PAS: usize = 8;
/// Les nombres de pas appris : 1 à 10.
pub const NOMBRES_PAS: usize = 10;

/// Les phrases d'une marche (« … return to the starting point? Take 3 steps left. Turn around. »), découpées aux
/// points, sans rien y lire d'autre.
pub fn phrases_de_marche(texte: &str) -> Option<Vec<String>> {
    let (_, reste) = texte.split_once("return to the starting point?")?;
    let reste = reste.split("\nOptions:").next()?;
    let v: Vec<String> = reste.split('.').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect();
    (!v.is_empty()).then_some(v)
}

/// L'outil exact : exécute les pas prédits (sorte, nombre) et dit si la marche revient au départ.
pub fn revient(pas: &[(usize, usize)]) -> bool {
    let (mut x, mut y, mut cap) = (0i64, 0i64, 0usize); // cap : 0 nord, 1 est, 2 sud, 3 ouest
    for &(sorte, n) in pas {
        let n = n as i64;
        let dir = match sorte {
            0 => cap,
            1 => (cap + 2) % 4,
            2 => (cap + 3) % 4,
            3 => (cap + 1) % 4,
            4 => {
                cap = (cap + 3) % 4;
                continue;
            }
            5 => {
                cap = (cap + 1) % 4;
                continue;
            }
            6 => {
                cap = (cap + 2) % 4;
                continue;
            }
            _ => continue,
        };
        match dir {
            0 => y += n,
            1 => x += n,
            2 => y -= n,
            _ => x -= n,
        }
    }
    x == 0 && y == 0
}

/// Le prédicteur de pas : deux têtes linéaires sur le vecteur de sens (centré, réduit).
#[derive(Clone)]
pub struct PredicteurPas {
    dim: usize,
    moy: Vec<f32>,
    ec: Vec<f32>,
    ws: Vec<f32>,
    bs: Vec<f32>,
    wn: Vec<f32>,
    bn: Vec<f32>,
}

fn argmax_tete(w: &[f32], b: &[f32], z: &[f32]) -> Vec<f32> {
    let d = z.len();
    b.iter().enumerate().map(|(k, bk)| bk + (0..d).map(|c| w[k * d + c] * z[c]).sum::<f32>()).collect()
}

fn softmax_v(x: &[f32]) -> Vec<f32> {
    let m = x.iter().copied().fold(f32::MIN, f32::max);
    let e: Vec<f32> = x.iter().map(|v| (v - m).exp()).collect();
    let s: f32 = e.iter().sum();
    e.iter().map(|v| v / s).collect()
}

impl PredicteurPas {
    fn reduire(&self, z: &[f32]) -> Vec<f32> {
        (0..self.dim).map(|c| (z[c] - self.moy[c]) / self.ec[c]).collect()
    }

    /// (sorte, nombre) prédits pour le vecteur de sens d'une phrase.
    pub fn predire(&self, z: &[f32]) -> (usize, usize) {
        let r = self.reduire(z);
        let s = argmax_tete(&self.ws, &self.bs, &r);
        let n = argmax_tete(&self.wn, &self.bn, &r);
        let am = |v: &[f32]| (0..v.len()).max_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap_or(0);
        (am(&s), 1 + am(&n))
    }

    /// Apprend sur (vecteur de sens, sorte, nombre) ; le nombre ne compte que pour les sortes 0 à 3.
    pub fn apprendre(ex: &[(Vec<f32>, usize, usize)], epoques: usize, graine: u64) -> PredicteurPas {
        let dim = ex[0].0.len();
        let mut moy = vec![0.0f32; dim];
        let mut ec = vec![0.0f32; dim];
        for (z, _, _) in ex {
            for c in 0..dim {
                moy[c] += z[c] / ex.len() as f32;
            }
        }
        for (z, _, _) in ex {
            for c in 0..dim {
                ec[c] += (z[c] - moy[c]).powi(2) / ex.len() as f32;
            }
        }
        let ec: Vec<f32> = ec.iter().map(|v| v.sqrt().max(1e-6)).collect();
        let mut p = PredicteurPas { dim, moy, ec, ws: vec![0.0; SORTES_PAS * dim], bs: vec![0.0; SORTES_PAS], wn: vec![0.0; NOMBRES_PAS * dim], bn: vec![0.0; NOMBRES_PAS] };
        let r: Vec<Vec<f32>> = ex.iter().map(|(z, _, _)| p.reduire(z)).collect();
        let mut h = Hasard(graine | 1);
        let mut ordre: Vec<usize> = (0..ex.len()).collect();
        for ep in 0..epoques {
            let lr = 0.05 * (1.0 - ep as f32 / epoques as f32).max(0.05) / (dim as f32).sqrt();
            for i in (1..ordre.len()).rev() {
                let j = h.sous(i + 1);
                ordre.swap(i, j);
            }
            for &i in &ordre {
                let (z, (_, s, n)) = (&r[i], &ex[i]);
                let mut tete = |w: &mut Vec<f32>, b: &mut Vec<f32>, k: usize| {
                    let q = softmax_v(&argmax_tete(w, b, z));
                    for (c, qc) in q.iter().enumerate() {
                        let g = qc - if c == k { 1.0 } else { 0.0 };
                        b[c] -= lr * g;
                        for d in 0..dim {
                            w[c * dim + d] -= lr * g * z[d];
                        }
                    }
                };
                tete(&mut p.ws, &mut p.bs, *s);
                if *s < 4 {
                    tete(&mut p.wn, &mut p.bn, n - 1);
                }
            }
        }
        p
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PPASJ1".to_vec();
        o.extend((self.dim as u32).to_le_bytes());
        for x in self.moy.iter().chain(&self.ec).chain(&self.ws).chain(&self.bs).chain(&self.wn).chain(&self.bn) {
            o.extend(x.to_le_bytes());
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<PredicteurPas, String> {
        let o = crate::coffre::ouvrir(o)?;
        let o = o.strip_prefix(b"PPASJ1").ok_or("pas un prédicteur de pas")?;
        let dim = u32::from_le_bytes(o.get(..4).ok_or("trop court")?.try_into().unwrap()) as usize;
        let v: Vec<f32> = o[4..].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if v.len() != 2 * dim + (SORTES_PAS + NOMBRES_PAS) * (dim + 1) {
            return Err("taille inattendue".into());
        }
        let mut k = 0;
        let mut pris = |m: usize| {
            k += m;
            v[k - m..k].to_vec()
        };
        Ok(PredicteurPas { dim, moy: pris(dim), ec: pris(dim), ws: pris(SORTES_PAS * dim), bs: pris(SORTES_PAS), wn: pris(NOMBRES_PAS * dim), bn: pris(NOMBRES_PAS) })
    }
}

/// Une phrase de marche générée pour (sorte, nombre), selon un gabarit ; `tenu` = gabarits gardés pour la mesure.
pub fn phrase_de_pas(sorte: usize, n: usize, gabarit: usize, tenu: bool) -> String {
    let nb = |n: usize| if n == 1 { "1 step".to_string() } else { format!("{n} steps") };
    let dirs = ["forward", "backward", "left", "right"];
    match sorte {
        0..=3 if !tenu => match gabarit % 4 {
            0 => format!("Take {} {}", nb(n), dirs[sorte]),
            1 if sorte == 0 => format!("Take {}", nb(n)),
            2 => format!("Walk {} {}", nb(n), dirs[sorte]),
            _ => format!("Move {} {}", nb(n), dirs[sorte]),
        },
        0..=3 => format!("Go {} {}", nb(n), dirs[sorte]),
        4 => ["Turn left", "Turn to the left", "Rotate left"][gabarit % 3].into(),
        5 => ["Turn right", "Turn to the right", "Rotate right"][gabarit % 3].into(),
        6 => ["Turn around", "Turn back", "Make a U-turn"][gabarit % 3].into(),
        _ => ["Always face forward", "Keep facing forward", "Face forward"][gabarit % 3].into(),
    }
}

/// Le prédicteur de pas livré, s'il est là.
pub fn predicteur_pas() -> Option<&'static PredicteurPas> {
    static M: std::sync::OnceLock<Option<PredicteurPas>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let o = std::fs::read(crate::dossier_poids().join("poids-preentraines/logique/pas.bin")).ok()?;
        PredicteurPas::depuis_octets(&o).ok()
    })
    .as_ref()
}

// ——— Les têtes de lecture (09/12, BBH sans règles) ———
//
// Même schéma que le marcheur : l'encodeur de sens lit chaque morceau (un mot, une phrase, un objet d'une liste),
// une tête apprise sur des morceaux générés dit ce qu'il est, et un outil exact n'exécute que ce qu'elle a dit.

/// Une tête linéaire apprise sur le vecteur de sens (centré, réduit) : `k` classes.
#[derive(Clone)]
pub struct Tete {
    dim: usize,
    k: usize,
    moy: Vec<f32>,
    ec: Vec<f32>,
    w: Vec<f32>,
    b: Vec<f32>,
}

impl Tete {
    /// La classe prédite et sa probabilité.
    pub fn predire(&self, z: &[f32]) -> (usize, f32) {
        let r: Vec<f32> = (0..self.dim).map(|c| (z[c] - self.moy[c]) / self.ec[c]).collect();
        let q = softmax_v(&argmax_tete(&self.w, &self.b, &r));
        let i = (0..q.len()).max_by(|&a, &b| q[a].total_cmp(&q[b])).unwrap_or(0);
        (i, q[i])
    }

    /// Les probabilités de toutes les classes.
    pub fn probas(&self, z: &[f32]) -> Vec<f32> {
        let r: Vec<f32> = (0..self.dim).map(|c| (z[c] - self.moy[c]) / self.ec[c]).collect();
        softmax_v(&argmax_tete(&self.w, &self.b, &r))
    }

    pub fn apprendre(ex: &[(Vec<f32>, usize)], k: usize, epoques: usize, graine: u64) -> Tete {
        let dim = ex[0].0.len();
        let n = ex.len() as f32;
        let mut moy = vec![0.0f32; dim];
        for (z, _) in ex {
            for c in 0..dim {
                moy[c] += z[c] / n;
            }
        }
        let mut ec = vec![0.0f32; dim];
        for (z, _) in ex {
            for c in 0..dim {
                ec[c] += (z[c] - moy[c]).powi(2) / n;
            }
        }
        let ec: Vec<f32> = ec.iter().map(|v| v.sqrt().max(1e-6)).collect();
        let r: Vec<Vec<f32>> = ex.iter().map(|(z, _)| (0..dim).map(|c| (z[c] - moy[c]) / ec[c]).collect()).collect();
        let (mut w, mut b) = (vec![0.0f32; k * dim], vec![0.0f32; k]);
        let mut h = Hasard(graine | 1);
        let mut ordre: Vec<usize> = (0..ex.len()).collect();
        for ep in 0..epoques {
            let lr = 0.05 * (1.0 - ep as f32 / epoques as f32).max(0.05) / (dim as f32).sqrt();
            for i in (1..ordre.len()).rev() {
                let j = h.sous(i + 1);
                ordre.swap(i, j);
            }
            for &i in &ordre {
                let q = softmax_v(&argmax_tete(&w, &b, &r[i]));
                for (c, qc) in q.iter().enumerate() {
                    let g = qc - if c == ex[i].1 { 1.0 } else { 0.0 };
                    b[c] -= lr * g;
                    for d in 0..dim {
                        w[c * dim + d] -= lr * g * r[i][d];
                    }
                }
            }
        }
        Tete { dim, k, moy, ec, w, b }
    }

    fn ecrire(&self, o: &mut Vec<u8>) {
        o.extend((self.dim as u32).to_le_bytes());
        o.extend((self.k as u32).to_le_bytes());
        for x in self.moy.iter().chain(&self.ec).chain(&self.w).chain(&self.b) {
            o.extend(x.to_le_bytes());
        }
    }

    fn lire(o: &[u8], k0: &mut usize) -> Option<Tete> {
        let u = |o: &[u8], p: usize| o.get(p..p + 4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize);
        let dim = u(o, *k0)?;
        let k = u(o, *k0 + 4)?;
        *k0 += 8;
        let n = 2 * dim + k * dim + k;
        let v: Vec<f32> = o.get(*k0..*k0 + 4 * n)?.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        *k0 += 4 * n;
        Some(Tete { dim, k, moy: v[..dim].to_vec(), ec: v[dim..2 * dim].to_vec(), w: v[2 * dim..2 * dim + k * dim].to_vec(), b: v[2 * dim + k * dim..].to_vec() })
    }
}

/// Des têtes dans un fichier chiffré (« PTETES1 », nombre, têtes).
pub fn tetes_en_octets(t: &[&Tete]) -> Vec<u8> {
    let mut o = b"PTETES1".to_vec();
    o.extend((t.len() as u32).to_le_bytes());
    for x in t {
        x.ecrire(&mut o);
    }
    o
}

pub fn tetes_depuis_octets(o: &[u8]) -> Result<Vec<Tete>, String> {
    let o = crate::coffre::ouvrir(o)?;
    let o = o.strip_prefix(b"PTETES1").ok_or("pas des têtes")?;
    let n = u32::from_le_bytes(o.get(..4).ok_or("court")?.try_into().unwrap()) as usize;
    let mut k = 4;
    (0..n).map(|_| Tete::lire(o, &mut k).ok_or_else(|| "têtes tronquées".to_string())).collect()
}

fn tetes_livrees(nom: &str) -> Option<Vec<Tete>> {
    let o = std::fs::read(crate::dossier_poids().join("poids-preentraines/logique").join(nom)).ok()?;
    tetes_depuis_octets(&o).ok()
}

// Jetons d'une proposition : 0 True, 1 False, 2 not, 3 and, 4 or, 5 « ( », 6 « ) », 7 autre mot.
pub const JETONS: usize = 8;

/// Les jetons appris (le mot et sa classe) ; les autres mots, appris comme « autre », viennent de `AUTRES_MOTS`.
pub const MOTS_JETONS: [(&str, usize); 7] = [("True", 0), ("False", 1), ("not", 2), ("and", 3), ("or", 4), ("(", 5), (")", 6)];

/// Des mots ordinaires, appris comme « autre » (la tête refuse ce qui n'est pas une proposition).
pub const AUTRES_MOTS: &[&str] = &[
    "the", "cat", "is", "yes", "no", "a", "of", "to", "in", "it", "you", "that", "was", "for", "on", "are", "with", "as", "I", "his",
    "they", "be", "at", "one", "have", "this", "from", "by", "hot", "word", "but", "what", "some", "we", "can", "out", "other", "were", "all", "there",
    "when", "up", "use", "your", "how", "said", "an", "each", "she", "which", "do", "their", "time", "if", "will", "way", "about", "many", "then",
    "them", "write", "would", "like", "so", "these", "her", "long", "make", "thing", "see", "him", "two", "has", "look", "more", "day", "could", "go",
    "come", "did", "number", "sound", "most", "people", "my", "over", "know", "water", "than", "call", "first", "who", "may", "down", "side", "been",
    "now", "find", "?", ".", ",", "Truth", "lies", "nor", "xor", "maybe", "Yes", "No", "1", "0", "-", "+", "=",
];

/// La valeur d'une proposition écrite en jetons (« not ( True ) and ( True ) is ») : la tête lit chaque mot, l'arbre
/// est bâti sur ses classes, le compositeur appris l'évalue. Rien si un mot n'est pas un jeton sûr.
pub fn valeur_proposition(texte: &str, e: &dyn Fn(&str) -> Vec<f32>) -> Option<bool> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    let tete = T.get_or_init(|| tetes_livrees("jetons.bin")).as_ref()?.first()?;
    let c = compositeur()?;
    let t = texte.trim();
    let t = t.strip_suffix(" is")?;
    let espace = t.replace('(', " ( ").replace(')', " ) ");
    let mots: Vec<&str> = espace.split_whitespace().collect();
    if mots.len() < 2 || mots.len() > 40 {
        return None;
    }
    let mut canon = Vec::new();
    for m in mots {
        // Les parenthèses découpent, comme les points d'une marche : la tête ne lit que les mots.
        if m == "(" || m == ")" {
            canon.push(m);
            continue;
        }
        let (k, p) = tete.predire(&e(m));
        if k == 7 || k >= 5 || p < 0.6 {
            return None;
        }
        canon.push(MOTS_JETONS[k].0);
    }
    let a = expression(&canon.join(" "))?;
    Some(c.proba(&a) >= 0.5)
}

// Phrases des menteurs : 0 « X tells the truth », 1 « X lies », 2 « X says Y lies », 3 « X says Y tells the truth »,
// 4 « Does X tell the truth? », 5 autre.
pub const SORTES_MENTEURS: usize = 6;

/// Une phrase de menteurs générée (noms inventés), de la sorte demandée.
pub fn phrase_menteur(sorte: usize, a: &str, b: &str, g: usize) -> String {
    match sorte {
        0 => format!("{a} tells the truth"),
        1 => format!("{a} lies"),
        2 => format!("{a} says {b} lies"),
        3 => format!("{a} says {b} tells the truth"),
        4 => format!("Does {a} tell the truth?"),
        _ => ["The weather is nice today", "I like to read books", "She went to the market", "How old is the house?", "Take 3 steps left", "There are five apples"][g % 6].to_string(),
    }
}

/// Un nom inventé (syllabes au hasard).
pub fn nom_invente(h: u64) -> String {
    let s = ["ka", "lo", "mi", "ra", "ten", "vi", "sha", "del", "jo", "na", "bert", "lin", "da", "mar", "ko", "el", "nor", "fa"];
    let mut x = h | 1;
    let mut n = String::new();
    for _ in 0..2 + (h % 2) as usize {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        n += s[(x % s.len() as u64) as usize];
    }
    let mut c = n.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Les menteurs : la tête lit chaque phrase ; l'outil exact suit la chaîne (dire que l'autre ment retourne la valeur).
pub fn verite_menteurs(texte: &str, e: &dyn Fn(&str) -> Vec<f32>) -> Option<bool> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    let tete = T.get_or_init(|| tetes_livrees("menteurs.bin")).as_ref()?.first()?;
    let t = texte.trim();
    let t = t.strip_prefix("Question:").unwrap_or(t).trim();
    if !t.ends_with('?') {
        return None;
    }
    let phrases: Vec<&str> = t.split_inclusive(['.', '?']).map(|p| p.trim().trim_end_matches('.')).filter(|p| !p.is_empty()).collect();
    if phrases.len() < 3 || phrases.len() > 20 {
        return None;
    }
    let mut v: Option<bool> = None;
    for (i, p) in phrases.iter().enumerate() {
        let (k, q) = tete.predire(&e(p));
        if q < 0.6 {
            return None;
        }
        v = match (i, k) {
            (0, 0) => Some(true),
            (0, 1) => Some(false),
            (i, 2) if i > 0 && i + 1 < phrases.len() => v.map(|x| !x),
            (i, 3) if i > 0 && i + 1 < phrases.len() => v,
            (i, 4) if i + 1 == phrases.len() => return v,
            _ => return None,
        };
    }
    None
}

// Comptage : la tête « quantité » (1 à 10) et la tête « sorte » (0 fruit, 1 légume, 2 instrument, 3 animal, 4 objet)
// lisent chaque objet de la liste ; la tête « question » lit la sorte demandée (5 = tous les objets). L'outil exact
// additionne les quantités des objets de la sorte demandée.
pub const SORTES_OBJETS: [&[&str]; 5] = [
    &["apple", "banana", "orange", "peach", "plum", "grape", "strawberry", "blackberry", "raspberry", "nectarine", "pear", "cherry", "mango", "lemon", "lime", "kiwi", "pineapple", "melon", "apricot", "fig", "blueberry", "papaya", "coconut", "watermelon"],
    &["carrot", "potato", "onion", "cabbage", "lettuce", "garlic", "celery", "broccoli", "cauliflower", "yam", "head of broccoli", "stalk of celery", "spinach", "pea", "bean", "pumpkin", "radish", "leek", "zucchini", "eggplant", "turnip", "beet", "cucumber", "asparagus"],
    &["piano", "flute", "violin", "trumpet", "drum", "clarinet", "trombone", "accordion", "guitar", "harp", "cello", "saxophone", "banjo", "tuba", "oboe", "harmonica", "ukulele", "viola", "bassoon", "xylophone", "mandolin", "organ", "bagpipe", "tambourine"],
    &["dog", "cat", "rabbit", "mouse", "cow", "pig", "goat", "fish", "snake", "duck", "chicken", "frog", "bear", "donkey", "snail", "horse", "sheep", "lion", "tiger", "goose", "turtle", "parrot", "hamster", "owl"],
    &["chair", "table", "bed", "couch", "lamp", "stove", "oven", "fridge", "microwave", "toaster", "car", "book", "cup", "spoon", "clock", "phone", "pen", "door", "mirror", "rug", "sofa", "desk", "kettle", "blender"],
];
pub const NOMS_SORTES: [[&str; 2]; 6] = [["fruit", "fruits"], ["vegetable", "vegetables"], ["musical instrument", "musical instruments"], ["animal", "animals"], ["object", "household item"], ["objects", "things"]];
pub const NOMBRES_MOTS: [&str; 11] = ["", "a", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

/// Le pluriel anglais, pour générer (« strawberries », « peaches »).
pub fn pluriel(m: &str) -> String {
    if let Some(x) = m.strip_prefix("head of ") {
        return format!("heads of {x}");
    }
    if let Some(x) = m.strip_prefix("stalk of ") {
        return format!("stalks of {x}");
    }
    if m == "mouse" {
        return "mice".into();
    }
    if m == "fish" || m == "sheep" {
        return m.into();
    }
    if m.ends_with('y') && !m.ends_with("ey") {
        format!("{}ies", &m[..m.len() - 1])
    } else if m.ends_with("ch") || m.ends_with("sh") || m.ends_with('x') || m.ends_with('s') || m.ends_with("o") && m != "piano" && m != "banjo" && m != "cello" {
        format!("{m}es")
    } else {
        format!("{m}s")
    }
}

/// Un objet de liste généré : « three strawberries », « a piano », « an oven ».
pub fn objet_genere(m: &str, n: usize) -> String {
    if n == 1 {
        let an = m.starts_with(['a', 'e', 'i', 'o', 'u']);
        format!("{} {m}", if an { "an" } else { "a" })
    } else {
        format!("{} {}", NOMBRES_MOTS[n], pluriel(m))
    }
}

/// « I have a fridge, a chair, and a microwave. How many objects do I have? » : le total.
pub fn compte(texte: &str, e: &dyn Fn(&str) -> Vec<f32>) -> Option<usize> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| tetes_livrees("comptage.bin")).as_ref()?;
    let (tq, ts, tqst) = (t.first()?, t.get(1)?, t.get(2)?);
    let (liste, question) = texte.trim().split_once(". How many ")?;
    let liste = liste.strip_prefix("I have ")?;
    let sorte_q = question.split(" do I have").next()?;
    let (sq, _) = tqst.predire(&e(sorte_q));
    let mut n = 0;
    for m in liste.replace(", and ", ", ").replace(" and ", ", ").split(", ").map(str::trim).filter(|m| !m.is_empty()) {
        let z = e(m);
        let (q, _) = tq.predire(&z);
        let (s, _) = ts.predire(&z);
        if sq == 5 || s == sq {
            n += q + 1;
        }
    }
    Some(n)
}

// ——— Les échanges (tracking shuffled objects) ———
//
// La tête « morceau » lit chaque morceau de phrase : 0 échange (« Claire and Bob swap books »), 1 attribution
// (« Alice gets Ulysses »), 2 autre. L'outil exact tient qui a quoi : il pose les attributions, exécute les échanges
// dans l'ordre et lit ce que la personne du dernier morceau tient à la fin. Les noms sont les mots en capitale des
// attributions ; un objet est l'option écrite dans le morceau.
pub const MORCEAUX: usize = 3;

/// Les morceaux d'un texte : coupé aux points, deux-points et virgules, sans « and » en tête.
pub fn morceaux(t: &str) -> Vec<String> {
    t.split(['.', ':', ',', '\n']).map(|m| m.trim()).map(|m| m.strip_prefix("and ").unwrap_or(m).trim().to_string()).filter(|m| !m.is_empty()).collect()
}

/// La réponse (indice de l'option) d'une tâche d'échanges, si la tête y lit des attributions et des échanges.
pub fn resoudre_echanges(tete: &Tete, tronc: &str, options: &[String], e: &dyn Fn(&str) -> Vec<f32>) -> Option<usize> {
    let ms = morceaux(tronc);
    let (question, corps) = ms.split_last()?;
    let mut qui: Vec<(String, usize)> = Vec::new();
    let mut echanges: Vec<(String, String)> = Vec::new();
    let noms_de = |m: &str| -> Vec<String> { m.split_whitespace().filter(|w| w.chars().next().is_some_and(char::is_uppercase)).map(str::to_string).collect() };
    for m in corps {
        let (k, p) = tete.predire(&e(m));
        if p < 0.5 {
            continue;
        }
        match k {
            1 => {
                let o: Vec<usize> = (0..options.len()).filter(|&i| m.contains(options[i].as_str())).collect();
                let n = noms_de(m);
                if o.len() == 1 && !n.is_empty() {
                    qui.push((n[0].clone(), o[0]));
                }
            }
            0 => {
                if let [a, b, ..] = noms_de(m).as_slice() {
                    echanges.push((a.clone(), b.clone()));
                }
            }
            _ => {}
        }
    }
    if qui.len() < 2 || echanges.is_empty() || qui.len() != options.len() {
        return None;
    }
    for (a, b) in &echanges {
        let ia = qui.iter().position(|x| &x.0 == a)?;
        let ib = qui.iter().position(|x| &x.0 == b)?;
        let t = qui[ia].1;
        qui[ia].1 = qui[ib].1;
        qui[ib].1 = t;
    }
    let cible = noms_de(question).into_iter().find(|n| qui.iter().any(|x| &x.0 == n))?;
    qui.iter().find(|x| x.0 == cible).map(|x| x.1)
}

/// Une tâche d'échanges générée par un programme : (texte, options, indice juste).
pub fn tache_echanges(graine: u64) -> (String, Vec<String>, usize) {
    let mut h = Hasard(graine.wrapping_mul(2_654_435_761) | 1);
    let n = 3 + h.sous(3);
    let mut noms: Vec<String> = Vec::new();
    while noms.len() < n {
        let x = nom_invente(h.suivant());
        if !noms.contains(&x) {
            noms.push(x);
        }
    }
    let familles: [(&str, &str, &[&str], &str, &str); 4] = [
        ("are friends who trade books", "gets", &["Ulysses", "Frankenstein", "Lolita", "Moby Dick", "Hamlet", "Emma", "Dracula"], "swap books", "has"),
        ("are playing a game with balls", "has a", &["red ball", "blue ball", "green ball", "yellow ball", "pink ball", "black ball", "white ball"], "trade balls", "has the"),
        ("are dancers at a square dance", "is dancing with", &["Patrick", "Sam", "Jamie", "Lola", "Rodrigo", "Melissa", "Karl"], "switch partners", "is dancing with"),
        ("are on the same soccer team", "is playing", &["goalkeeper", "left winger", "striker", "center midfielder", "right winger", "fullback", "cheerleader"], "trade positions", "is playing"),
    ];
    let (intro, verbe, objets, echange, fin) = familles[h.sous(4)];
    let mut ob: Vec<&str> = objets.to_vec();
    for i in (1..ob.len()).rev() {
        let j = h.sous(i + 1);
        ob.swap(i, j);
    }
    ob.truncate(n);
    let liste = |v: &[String]| format!("{}, and {}", v[..v.len() - 1].join(", "), v[v.len() - 1]);
    let attributions: Vec<String> = (0..n).map(|i| format!("{} {verbe} {}", noms[i], ob[i])).collect();
    let mut texte = format!("{} {intro}. At the start, they each get one: {}.\n", liste(&noms), liste(&attributions));
    let mut tient: Vec<usize> = (0..n).collect();
    let mots = ["First", "Then", "Then", "Then", "Finally"];
    let k = 3 + h.sous(3);
    for e in 0..k {
        let a = h.sous(n);
        let b = (a + 1 + h.sous(n - 1)) % n;
        tient.swap(a, b);
        let mot = if e == 0 { mots[0] } else if e + 1 == k { mots[4] } else { mots[1] };
        texte += &format!("{mot}, {} and {} {echange}. ", noms[a], noms[b]);
    }
    let cible = h.sous(n);
    texte += &format!("At the end, {} {fin}", noms[cible]);
    let options: Vec<String> = ob.iter().map(|s| s.to_string()).collect();
    (texte, options, tient[cible])
}

/// Les morceaux étiquetés d'une tâche générée (pour apprendre la tête), avec les noms et objets connus.
pub fn morceaux_etiquetes(texte: &str, options: &[String]) -> Vec<(String, usize)> {
    morceaux(texte)
        .into_iter()
        .map(|m| {
            let k = if ["swap books", "trade balls", "switch partners", "trade positions"].iter().any(|x| m.ends_with(x)) && m.contains(" and ") {
                0
            } else if options.iter().any(|o| m.contains(o.as_str())) {
                1
            } else {
                2
            };
            (m, k)
        })
        .collect()
}

/// La tête des échanges livrée, si elle est là.
pub fn tete_echanges() -> Option<&'static Tete> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    T.get_or_init(|| tetes_livrees("echanges.bin")).as_ref()?.first()
}

// ——— La déduction d'ordre (logical deduction) ———
//
// Cinq objets dans un ordre caché. La tête « relation » lit chaque phrase : 0 rang absolu (« The owl is the
// leftmost »), 1 avant (« The robin is to the left of the raven »), 2 après, 3 autre. La tête « rang » lit le rang
// d'une phrase absolue (1 à 5). Les objets sont ce qui change d'une option à l'autre. L'outil exact essaie les
// 120 ordres, garde ceux qui tiennent toutes les phrases lues, et rend l'option vraie.
pub const RELATIONS: usize = 4;

/// Les objets des options : chaque option sans ce qu'elles ont toutes en commun au début et à la fin.
pub fn objets_des_options(options: &[String]) -> Option<Vec<String>> {
    let a = options.first()?;
    // Coupé aux espaces seulement : un nom n'est jamais tronqué.
    let pre = (0..=a.len()).rev().find(|&n| a.is_char_boundary(n) && (n == 0 || a[..n].ends_with(' ')) && options.iter().all(|o| o.starts_with(&a[..n])))?;
    let suf = (0..=a.len()).rev().find(|&n| a.is_char_boundary(a.len() - n) && (n == 0 || a[a.len() - n..].starts_with(' ')) && options.iter().all(|o| o.ends_with(&a[a.len() - n..])))?;
    let v: Vec<String> = options.iter().map(|o| o.get(pre..o.len().saturating_sub(suf)).unwrap_or("").trim().to_string()).collect();
    (v.iter().all(|x| !x.is_empty()) && v.len() >= 3).then_some(v)
}

/// Les objets cités dans une phrase, dans l'ordre où ils apparaissent.
fn cites(phrase: &str, objets: &[String]) -> Vec<usize> {
    let bas = format!(" {} ", phrase.to_lowercase());
    let mut v: Vec<(usize, usize)> = objets.iter().enumerate().filter_map(|(i, o)| bas.find(&format!(" {} ", o.to_lowercase())).map(|p| (p, i))).collect();
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

/// L'option juste d'une tâche de déduction, si les têtes y lisent assez de phrases pour un seul ordre.
pub fn resoudre_deduction(rel: &Tete, rang: &Tete, tronc: &str, options: &[String], e: &dyn Fn(&str) -> Vec<f32>) -> Option<usize> {
    let objets = objets_des_options(options)?;
    let n = objets.len();
    if n > 7 {
        return None;
    }
    let mut regles: Vec<(usize, usize, usize)> = Vec::new(); // (sorte, a, b ou rang)
    for ph in tronc.split(['.', '\n']).map(str::trim).filter(|p| !p.is_empty()) {
        let c = cites(ph, &objets);
        let z = e(ph);
        let (k, p) = rel.predire(&z);
        if p < 0.5 {
            continue;
        }
        match (k, c.as_slice()) {
            (0, [a]) => regles.push((0, *a, rang.predire(&z).0)),
            (1, [a, b]) => regles.push((1, *a, *b)),
            (2, [a, b]) => regles.push((1, *b, *a)),
            _ => {}
        }
    }
    if regles.is_empty() {
        return None;
    }
    // Le rang appris va de 1 à 5 ; pour n objets, le dernier rang (classe 4) est le n-ième.
    let pos = |r: usize| if r == 4 { n - 1 } else { r };
    let mut ordre: Vec<usize> = (0..n).collect();
    let mut bons: Vec<Vec<usize>> = Vec::new();
    permuter(&mut ordre, 0, &mut |o: &[usize]| {
        let place = |x: usize| o.iter().position(|&y| y == x).unwrap_or(0);
        if regles.iter().all(|&(s, a, b)| if s == 0 { place(a) == pos(b) } else { place(a) < place(b) }) {
            bons.push(o.to_vec());
        }
    });
    let o = bons.first()?;
    // L'option vraie : la tête « rang » lit le rang que chaque option affirme.
    (0..n).find(|&i| {
        let r = rang.predire(&e(&options[i])).0;
        o.iter().position(|&y| y == i) == Some(pos(r))
    })
}

fn permuter(v: &mut Vec<usize>, k: usize, f: &mut dyn FnMut(&[usize])) {
    if k == v.len() {
        f(v);
        return;
    }
    for i in k..v.len() {
        v.swap(k, i);
        permuter(v, k + 1, f);
        v.swap(k, i);
    }
}

/// Une famille de déduction : objets, rangs écrits (1 à 5), avant, après.
struct Famille {
    intro: &'static str,
    objets: &'static [&'static str],
    rangs: [&'static str; 5],
    avant: &'static str,
    apres: &'static str,
    golf: bool,
}

const FAMILLES_DEDUCTION: [Famille; 5] = [
    Famille { intro: "On a branch, there are five birds", objets: &["quail", "owl", "raven", "falcon", "robin", "crow", "hawk", "blue jay", "cardinal", "hummingbird", "parrot"], rangs: ["the leftmost", "the second from the left", "the third from the left", "the second from the right", "the rightmost"], avant: "to the left of", apres: "to the right of", golf: false },
    Famille { intro: "On a shelf, there are five books", objets: &["red book", "blue book", "green book", "black book", "white book", "orange book", "purple book", "gray book", "brown book", "yellow book"], rangs: ["the leftmost", "the second from the left", "the third from the left", "the second from the right", "the rightmost"], avant: "to the left of", apres: "to the right of", golf: false },
    Famille { intro: "In an antique car show, there are five vehicles", objets: &["convertible", "sedan", "tractor", "minivan", "truck", "limousine", "bus", "motorcyle", "station wagon", "hatchback"], rangs: ["the oldest", "the second-oldest", "the third-oldest", "the second-newest", "the newest"], avant: "older than", apres: "newer than", golf: false },
    Famille { intro: "A fruit stand sells five fruits", objets: &["apples", "peaches", "mangoes", "plums", "kiwis", "pears", "oranges", "loquats", "watermelons", "cantaloupes"], rangs: ["the cheapest", "the second-cheapest", "the third-cheapest", "the second-most expensive", "the most expensive"], avant: "less expensive than", apres: "more expensive than", golf: false },
    Famille { intro: "In a golf tournament, there were five golfers", objets: &[], rangs: ["first", "second", "third", "second-to-last", "last"], avant: "above", apres: "below", golf: true },
];

/// Une tâche de déduction générée : (texte, options, juste, phrases étiquetées (phrase, relation, rang)).
pub fn tache_deduction(graine: u64) -> (String, Vec<String>, usize, Vec<(String, usize, usize)>) {
    let mut h = Hasard(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let f = &FAMILLES_DEDUCTION[h.sous(FAMILLES_DEDUCTION.len())];
    let mut pris: Vec<String> = Vec::new();
    while pris.len() < 5 {
        let x = if f.golf { nom_invente(h.suivant()) } else { f.objets[h.sous(f.objets.len())].to_string() };
        if !pris.contains(&x) {
            pris.push(x);
        }
    }
    let nom = |x: &str| if f.golf { x.to_string() } else { format!("The {x}") };
    let absolu = |x: &str, r: usize| if f.golf { format!("{x} finished {}", f.rangs[r]) } else { format!("{} is {}", nom(x), f.rangs[r]) };
    let relatif = |a: &str, b: &str, avant: bool| {
        let rel = if avant { f.avant } else { f.apres };
        if f.golf { format!("{a} finished {rel} {b}") } else { format!("{} is {rel} the {b}", nom(a)) }
    };
    // L'ordre caché : pris[ordre[k]] est au rang k.
    let mut ordre: Vec<usize> = (0..5).collect();
    for i in (1..5).rev() {
        let j = h.sous(i + 1);
        ordre.swap(i, j);
    }
    let place = |x: usize| ordre.iter().position(|&y| y == x).unwrap();
    let mut phrases: Vec<(String, usize, usize)> = Vec::new();
    let mut regles: Vec<(usize, usize, usize)> = Vec::new();
    for _ in 0..40 {
        let mut o: Vec<usize> = (0..5).collect();
        let mut n = 0;
        permuter(&mut o, 0, &mut |p: &[usize]| {
            let pl = |x: usize| p.iter().position(|&y| y == x).unwrap();
            if regles.iter().all(|&(s, a, b)| if s == 0 { pl(a) == b } else { pl(a) < pl(b) }) {
                n += 1;
            }
        });
        if n == 1 {
            break;
        }
        let a = h.sous(5);
        if h.sous(2) == 0 {
            let r = place(a);
            regles.push((0, a, r));
            phrases.push((absolu(&pris[a], r), 0, r));
        } else {
            let b = (a + 1 + h.sous(4)) % 5;
            let avant = h.sous(2) == 0;
            let (x, y) = if (place(a) < place(b)) == avant { (a, b) } else { (b, a) };
            regles.push((1, if avant { x } else { y }, if avant { y } else { x }));
            phrases.push((relatif(&pris[x], &pris[y], avant), if avant { 1 } else { 2 }, 0));
        }
    }
    let liste = pris.iter().map(|x| if f.golf { x.clone() } else { format!("a {x}") }).collect::<Vec<_>>();
    let mut texte = format!("The following paragraphs each describe a set of five objects arranged in a fixed order. {}: {}, and {}. ", f.intro, liste[..4].join(", "), liste[4]);
    for (p, _, _) in &phrases {
        texte += &format!("{p}. ");
    }
    let r = h.sous(5);
    let options: Vec<String> = pris.iter().map(|x| absolu(x, r)).collect();
    let juste = ordre[r];
    let mut etiquettes = phrases.clone();
    etiquettes.push((format!("The following paragraphs each describe a set of five objects arranged in a fixed order"), 3, 0));
    etiquettes.push((format!("{}: {}, and {}", f.intro, liste[..4].join(", "), liste[4]), 3, 0));
    for x in &options {
        etiquettes.push((x.clone(), 0, r));
    }
    (texte.trim().to_string(), options, juste, etiquettes)
}

/// Les têtes de déduction livrées (relation, rang), si elles sont là.
pub fn tetes_deduction() -> Option<&'static [Tete]> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    T.get_or_init(|| tetes_livrees("deduction.bin").filter(|v| v.len() == 2)).as_deref()
}

// ——— Les dates (date understanding) ———
//
// La tête « repère » lit chaque phrase : 0 « today is D », 1 « tomorrow is D », 2 « yesterday is D », 3 « today
// is D » écrit jour/mois (à l'anglaise), 4 anniversaire de N ans aujourd'hui, 5 autre. La tête « question » lit la
// question : le décalage demandé (`DECALAGES`). L'outil exact lit les chiffres de la date, calcule, et rend l'option
// qui porte la date trouvée (MM/DD/YYYY).
pub const REPERES: usize = 6;
/// (jours, mois, ans) de chaque décalage, et sa phrase de question.
pub const DECALAGES: [((i64, i64, i64), &str); 10] = [
    ((0, 0, 0), "What is the date today"),
    ((1, 0, 0), "What is the date tomorrow"),
    ((-1, 0, 0), "What is the date yesterday"),
    ((-7, 0, 0), "What is the date one week ago from today"),
    ((7, 0, 0), "What is the date one week from today"),
    ((0, -1, 0), "What is the date a month ago"),
    ((0, 0, -1), "What is the date one year ago from today"),
    ((0, 0, 1), "What is the date one year from today"),
    ((-10, 0, 0), "What is the date 10 days ago"),
    ((0, 0, 0), "What is the date 24 hours later"),
];
const MOIS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn bissextile(a: i64) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}
fn jours_du_mois(m: i64, a: i64) -> i64 {
    [31, if bissextile(a) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) as usize]
}
/// Jours depuis une origine (pour ajouter des jours).
fn en_jours(a: i64, m: i64, j: i64) -> i64 {
    let (y, mm) = if m <= 2 { (a - 1, m + 9) } else { (a, m - 3) };
    365 * y + y / 4 - y / 100 + y / 400 + (153 * mm + 2) / 5 + j - 1
}
fn de_jours(n: i64) -> (i64, i64, i64) {
    let mut a = (10000 * n + 14780) / 3652425;
    let mut dd = n - (365 * a + a / 4 - a / 100 + a / 400);
    if dd < 0 {
        a -= 1;
        dd = n - (365 * a + a / 4 - a / 100 + a / 400);
    }
    let mi = (100 * dd + 52) / 3060;
    let m = (mi + 2) % 12 + 1;
    let a = a + (mi + 2) / 12;
    let j = dd - (mi * 306 + 5) / 10 + 1;
    (a, m, j)
}
/// Ajoute (jours, mois, ans) ; un jour trop grand pour le mois est ramené au dernier jour.
pub fn decaler((a, m, j): (i64, i64, i64), (dj, dm, da): (i64, i64, i64)) -> (i64, i64, i64) {
    let (mut a, mut m) = (a + da, m + dm);
    while m < 1 {
        m += 12;
        a -= 1;
    }
    while m > 12 {
        m -= 12;
        a += 1;
    }
    let j = j.min(jours_du_mois(m, a));
    de_jours(en_jours(a, m, j) + dj)
}
pub fn ecrire_date((a, m, j): (i64, i64, i64)) -> String {
    format!("{m:02}/{j:02}/{a:04}")
}

/// La date écrite dans une phrase (« 7/9/1972 », « Jan 2, 1958 ») : (premier, second, année) tels qu'écrits, et si
/// le mois est en lettres. L'outil ne fait que lire des chiffres.
fn date_ecrite(p: &str) -> Option<(i64, i64, i64, bool)> {
    for mot in p.split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ',') {
        let t = mot.trim_end_matches(['.', '?']);
        let v: Vec<&str> = t.split('/').collect();
        if v.len() == 3 && let (Ok(x), Ok(y), Ok(z)) = (v[0].parse(), v[1].parse(), v[2].parse()) {
            return Some((x, y, z, false));
        }
    }
    let mots: Vec<&str> = p.split(|c: char| c.is_whitespace() || c == ',').filter(|m| !m.is_empty()).collect();
    for w in mots.windows(3) {
        if let Some(m) = MOIS.iter().position(|x| w[0].starts_with(x))
            && let (Ok(j), Ok(a)) = (w[1].parse::<i64>(), w[2].trim_end_matches(['.', '?', ')']).parse::<i64>())
        {
            return Some((m as i64 + 1, j, a, true));
        }
    }
    None
}

/// Le premier nombre d'une phrase hors date (« their 5-year anniversary »).
fn nombre_ans(p: &str) -> Option<i64> {
    p.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).find_map(|x| x.parse().ok()).filter(|&n: &i64| n < 200)
}

/// L'option juste d'une question de date, si les têtes y lisent un repère et un décalage.
pub fn resoudre_date(rep: &Tete, dec: &Tete, tronc: &str, options: &[String], e: &dyn Fn(&str) -> Vec<f32>) -> Option<usize> {
    let phrases: Vec<&str> = tronc.split_inclusive(['.', '?']).map(str::trim).filter(|p| !p.is_empty()).collect();
    let (question, corps) = phrases.split_last()?;
    let mut date: Option<(i64, i64, i64)> = None;
    let mut ajout = (0i64, 0i64, 0i64);
    for p in corps {
        let (k, q) = rep.predire(&e(p));
        if q < 0.5 || k == 5 {
            if let Some((x, y, z, _)) = date_ecrite(p) {
                date.get_or_insert((z, x, y));
            }
            continue;
        }
        let ecrite = date_ecrite(p);
        match (k, ecrite) {
            (0, Some((x, y, z, _))) => date = Some((z, x, y)),
            (1, Some((x, y, z, _))) => {
                date = Some((z, x, y));
                ajout.0 -= 1;
            }
            (2, Some((x, y, z, _))) => {
                date = Some((z, x, y));
                ajout.0 += 1;
            }
            (3, Some((x, y, z, false))) => date = Some((z, y, x)),
            (4, _) => ajout.2 += nombre_ans(p).unwrap_or(0),
            _ => {}
        }
    }
    let (a, m, j) = date?;
    if !(1..=12).contains(&m) || j < 1 || j > jours_du_mois(m, a) {
        return None;
    }
    let today = decaler((a, m, j), ajout);
    let (d, _) = dec.predire(&e(question));
    let cible = ecrire_date(decaler(today, DECALAGES[d].0));
    options.iter().position(|o| o.trim() == cible)
}

/// Une tâche de date générée : (texte, options, juste, phrases étiquetées (phrase, repère ou décalage, sorte)).
/// sorte 0 = tête « repère », 1 = tête « question ».
pub fn tache_date(graine: u64) -> (String, Vec<String>, usize, Vec<(String, usize, usize)>) {
    let mut h = Hasard(graine.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
    let a = 1900 + h.sous(130) as i64;
    let m = 1 + h.sous(12) as i64;
    let j = 1 + h.sous(jours_du_mois(m, a) as usize) as i64;
    let k = h.sous(5);
    let noms = ["Jane", "John", "Tom", "Anna", "May", "Sam"];
    let qui = noms[h.sous(6)];
    let lettres = |(a, m, j): (i64, i64, i64)| format!("{} {}, {}", MOIS[(m - 1) as usize], j, a);
    let (phrases, today): (Vec<(String, usize)>, (i64, i64, i64)) = match k {
        0 => (vec![(format!("Today is {}.", if h.sous(2) == 0 { ecrire_date((a, m, j)) } else { lettres((a, m, j)) }), 0)], (a, m, j)),
        1 => (vec![(format!("{qui} has an appointment tomorrow, {}.", ecrire_date((a, m, j))), 1)], decaler((a, m, j), (-1, 0, 0))),
        2 => (vec![(format!("Yesterday was {}.", ecrire_date((a, m, j))), 2)], decaler((a, m, j), (1, 0, 0))),
        3 => (
            vec![
                ("In the UK, people usually put the day before the month when formatting the date.".to_string(), 5),
                (format!("Therefore, today is {j:02}/{m:02}/{a} to them."), 3),
            ],
            (a, m, j),
        ),
        _ => {
            let n = 1 + h.sous(40) as i64;
            (
                vec![(format!("{qui} and Sam married on {}.", lettres((a, m, j))), 5), (format!("It is their {n}-year anniversary today."), 4)],
                decaler((a, m, j), (0, 0, n)),
            )
        }
    };
    let d = h.sous(DECALAGES.len());
    let question = format!("{} in MM/DD/YYYY?", DECALAGES[d].1);
    let juste = ecrire_date(decaler(today, DECALAGES[d].0));
    let mut options = vec![juste.clone()];
    while options.len() < 6 {
        let x = ecrire_date(decaler(today, (h.sous(60) as i64 - 30, h.sous(3) as i64 - 1, h.sous(3) as i64 - 1)));
        if !options.contains(&x) {
            options.push(x);
        }
    }
    for i in (1..options.len()).rev() {
        let jj = h.sous(i + 1);
        options.swap(i, jj);
    }
    let bon = options.iter().position(|o| *o == juste).unwrap();
    let mut texte = String::new();
    let mut et: Vec<(String, usize, usize)> = Vec::new();
    for (p, c) in &phrases {
        texte += p;
        texte.push(' ');
        et.push((p.clone(), *c, 0));
    }
    texte += &question;
    et.push((question, d, 1));
    (texte, options, bon, et)
}

/// Les têtes des dates livrées (repère, question), si elles sont là.
pub fn tetes_dates() -> Option<&'static [Tete]> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    T.get_or_init(|| tetes_livrees("dates.bin").filter(|v| v.len() == 2)).as_deref()
}

// ——— Les formes d'un tracé SVG (geometric shapes) ———
//
// L'outil exact lit les commandes du tracé (M, L, A) et en tire des mesures : points distincts, arcs, degré des
// points, rapport des côtés, angles droits, côtés voisins égaux. La tête « forme », apprise sur des tracés générés
// dans une boucle générer-classer-vérifier-réapprendre, dit la forme. Aucun seuil écrit à la main.
pub const FORMES: [&str; 12] = ["circle", "ellipse", "heptagon", "hexagon", "kite", "line", "octagon", "pentagon", "rectangle", "sector", "triangle", "trapezoid"];

/// Les mesures d'un tracé, ou rien si ce n'est pas un tracé lisible.
pub fn traits_svg(d: &str) -> Option<Vec<f32>> {
    let t = d.replace(',', " ");
    let mut it = t.split_whitespace().peekable();
    let mut cour = (0.0f64, 0.0f64);
    let mut debut = cour;
    let mut segs: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let mut arcs: Vec<(f64, f64)> = Vec::new();
    let mut lu = 0;
    let mut nb = |it: &mut std::iter::Peekable<std::str::SplitWhitespace>| -> Option<f64> { it.next()?.parse().ok() };
    while let Some(c) = it.next() {
        match c {
            "M" => {
                cour = (nb(&mut it)?, nb(&mut it)?);
                debut = cour;
            }
            "L" => {
                let p = (nb(&mut it)?, nb(&mut it)?);
                segs.push((cour, p));
                cour = p;
            }
            "A" => {
                let (rx, ry) = (nb(&mut it)?, nb(&mut it)?);
                for _ in 0..3 {
                    nb(&mut it)?;
                }
                let p = (nb(&mut it)?, nb(&mut it)?);
                arcs.push((rx, ry));
                cour = p;
            }
            "Z" | "z" => {
                segs.push((cour, debut));
                cour = debut;
            }
            _ => return None,
        }
        lu += 1;
    }
    if lu == 0 {
        return None;
    }
    let cle = |p: (f64, f64)| ((p.0 * 10.0).round() as i64, (p.1 * 10.0).round() as i64);
    let mut points: Vec<(i64, i64)> = Vec::new();
    let mut degre: std::collections::HashMap<(i64, i64), usize> = Default::default();
    let mut voisins: std::collections::HashMap<(i64, i64), Vec<(f64, f64)>> = Default::default();
    for &(a, b) in &segs {
        for (p, q) in [(a, b), (b, a)] {
            let k = cle(p);
            if !points.contains(&k) {
                points.push(k);
            }
            *degre.entry(k).or_default() += 1;
            voisins.entry(k).or_default().push((q.0 - p.0, q.1 - p.1));
        }
    }
    let longueurs: Vec<f64> = segs.iter().map(|(a, b)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()).filter(|l| *l > 1e-6).collect();
    let (mn, mx) = longueurs.iter().fold((f64::MAX, 0.0f64), |(a, b), &l| (a.min(l), b.max(l)));
    let rapport = if longueurs.is_empty() { 0.0 } else { mn / mx };
    let mut droits = 0.0;
    let mut egaux = 0.0;
    let mut coins = 0.0;
    for v in voisins.values() {
        if v.len() == 2 {
            coins += 1.0;
            let (a, b) = (v[0], v[1]);
            let (la, lb) = ((a.0 * a.0 + a.1 * a.1).sqrt(), (b.0 * b.0 + b.1 * b.1).sqrt());
            if la > 0.0 && lb > 0.0 {
                let c = (a.0 * b.0 + a.1 * b.1) / (la * lb);
                droits += f64::from(u8::from(c.abs() < 0.05));
                egaux += f64::from(u8::from((la - lb).abs() / la.max(lb) < 0.03));
            }
        }
    }
    let n = points.len();
    let mut f = vec![0.0f32; 24];
    f[n.min(9)] = 1.0;
    f[10 + arcs.len().min(2)] = 1.0;
    f[13] = arcs.iter().map(|(x, y)| (x.min(*y) / x.max(*y).max(1e-9)) as f32).fold(0.0, f32::max);
    f[14] = rapport as f32;
    f[15] = if coins > 0.0 { (droits / coins) as f32 } else { 0.0 };
    f[16] = if coins > 0.0 { (egaux / coins) as f32 } else { 0.0 };
    f[17] = degre.values().filter(|&&x| x == 1).count() as f32 / 2.0;
    f[18] = (segs.len() as f32) / 10.0;
    f[19] = f32::from(u8::from(arcs.is_empty() && segs.is_empty()));
    f[20] = f32::from(u8::from(n == 2));
    f[21] = 1.0;
    // Paires de côtés parallèles (directions des segments comparées deux à deux).
    let dirs: Vec<(f64, f64)> = segs.iter().map(|(a, b)| (b.0 - a.0, b.1 - a.1)).filter(|v| v.0.abs() + v.1.abs() > 1e-6).collect();
    let mut par = 0.0;
    for i in 0..dirs.len() {
        for j in i + 1..dirs.len() {
            let (a, b) = (dirs[i], dirs[j]);
            let c = (a.0 * b.1 - a.1 * b.0).abs() / ((a.0 * a.0 + a.1 * a.1).sqrt() * (b.0 * b.0 + b.1 * b.1).sqrt());
            par += f64::from(u8::from(c < 0.02));
        }
    }
    f[22] = (par as f32) / 4.0;
    Some(f)
}

/// Le tracé d'une question (« <path d="…"/> »).
pub fn trace_de(texte: &str) -> Option<&str> {
    let i = texte.find("d=\"")? + 3;
    let j = texte[i..].find('"')? + i;
    Some(&texte[i..j])
}

/// L'option juste d'une question de forme, si la tête lit le tracé.
pub fn resoudre_forme(t: &Tete, tronc: &str, options: &[String]) -> Option<usize> {
    let f = traits_svg(trace_de(tronc)?)?;
    let (k, _) = t.predire(&f);
    options.iter().position(|o| o.trim().eq_ignore_ascii_case(FORMES[k]))
}

/// Un tracé généré : (chemin, classe).
pub fn trace_genere(graine: u64) -> (String, usize) {
    let mut h = Hasard(graine.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
    let r = |h: &mut Hasard, a: f32, b: f32| a + (b - a) * h.reel();
    let (cx, cy) = (r(&mut h, 10.0, 90.0), r(&mut h, 10.0, 90.0));
    let rot = r(&mut h, 0.0, 6.283);
    let tourne = |x: f32, y: f32| (cx + x * rot.cos() - y * rot.sin(), cy + x * rot.sin() + y * rot.cos());
    let ecrire = |pts: &[(f32, f32)], h: &mut Hasard| -> String {
        // Fermé, en un seul trait ou en morceaux « M a L b ».
        let n = pts.len();
        if h.sous(2) == 0 {
            let mut s = format!("M {:.2},{:.2}", pts[0].0, pts[0].1);
            for p in pts.iter().skip(1).chain(std::iter::once(&pts[0])) {
                s += &format!(" L {:.2},{:.2}", p.0, p.1);
            }
            s
        } else {
            (0..n).map(|i| format!("M {:.2},{:.2} L {:.2},{:.2}", pts[i].0, pts[i].1, pts[(i + 1) % n].0, pts[(i + 1) % n].1)).collect::<Vec<_>>().join(" ")
        }
    };
    let k = h.sous(FORMES.len());
    let chemin = match FORMES[k] {
        "line" => {
            let (a, b) = (tourne(0.0, 0.0), tourne(r(&mut h, 5.0, 40.0), 0.0));
            format!("M {:.2},{:.2} L {:.2},{:.2}", a.0, a.1, b.0, b.1)
        }
        "rectangle" => {
            let (w, hh) = (r(&mut h, 5.0, 40.0), r(&mut h, 5.0, 40.0));
            ecrire(&[tourne(0.0, 0.0), tourne(w, 0.0), tourne(w, hh), tourne(0.0, hh)], &mut h)
        }
        "kite" => {
            let (a, c, b) = (r(&mut h, 5.0, 15.0), r(&mut h, 18.0, 40.0), r(&mut h, 5.0, 20.0));
            ecrire(&[tourne(0.0, a), tourne(b, 0.0), tourne(0.0, -c), tourne(-b, 0.0)], &mut h)
        }
        "trapezoid" => {
            let (b1, b2, hh) = (r(&mut h, 15.0, 40.0), r(&mut h, 5.0, 14.0), r(&mut h, 5.0, 30.0));
            let dx = r(&mut h, -5.0, 5.0);
            ecrire(&[tourne(0.0, 0.0), tourne(b1, 0.0), tourne(dx + b2, hh), tourne(dx, hh)], &mut h)
        }
        "circle" | "ellipse" => {
            let rx = r(&mut h, 5.0, 30.0);
            let ry = if FORMES[k] == "circle" { rx } else { rx * r(&mut h, 0.3, 0.8) };
            let (a, b) = ((cx - rx, cy), (cx + rx, cy));
            format!("M {:.2},{:.2} A {rx:.2},{ry:.2} 0.00 1,0 {:.2},{:.2} A {rx:.2},{ry:.2} 0.00 1,0 {:.2},{:.2}", a.0, a.1, b.0, b.1, a.0, a.1)
        }
        "sector" => {
            let rr = r(&mut h, 10.0, 40.0);
            let (t1, t2) = (r(&mut h, 0.0, 3.0), r(&mut h, 0.3, 2.5));
            let p1 = (cx + rr * t1.cos(), cy + rr * t1.sin());
            let p2 = (cx + rr * (t1 + t2).cos(), cy + rr * (t1 + t2).sin());
            format!("M {cx:.2},{cy:.2} L {:.2},{:.2} A {rr:.2},{rr:.2} 0.00 0,1 {:.2},{:.2} L {cx:.2},{cy:.2}", p1.0, p1.1, p2.0, p2.1)
        }
        nom => {
            let n = match nom {
                "triangle" => 3,
                "pentagon" => 5,
                "hexagon" => 6,
                "heptagon" => 7,
                _ => 8,
            };
            let mut ang: Vec<f32> = (0..n).map(|i| (i as f32 + r(&mut h, -0.3, 0.3)) * 6.283 / n as f32).collect();
            ang.sort_by(f32::total_cmp);
            let pts: Vec<(f32, f32)> = ang.iter().map(|&a| {
                let rr = r(&mut h, 10.0, 40.0);
                (cx + rr * a.cos(), cy + rr * a.sin())
            }).collect();
            ecrire(&pts, &mut h)
        }
    };
    (chemin, k)
}

/// La tête des formes livrée, si elle est là.
pub fn tete_formes() -> Option<&'static Tete> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    T.get_or_init(|| tetes_livrees("formes.bin")).as_ref()?.first()
}

// ——— Les suites de nombres ———
//
// La tête « question » (sur l'encodeur de sens) dit si la demande demande le terme suivant d'une suite. La tête
// « famille » propose les familles de suite de la plus probable à la moins probable ; le programme vérifie chacune
// sur tous les termes donnés et rend le terme suivant de la première qui tient. Les deux têtes apprennent sur des
// suites et des phrasés générés, dans la boucle générer-résoudre-vérifier-réapprendre.
pub const FAMILLES_SUITES: usize = 4; // 0 ajout constant, 1 produit constant, 2 somme des deux précédents, 3 écart qui croît régulièrement

/// Les nombres d'un texte, dans l'ordre.
pub fn nombres_de(t: &str) -> Vec<f64> {
    t.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|x| x.trim_matches(['.', '-']).parse::<f64>().ok()).collect()
}

/// Les mesures d'une suite pour la tête « famille ».
pub fn traits_suite(v: &[f64]) -> Vec<f32> {
    let n = v.len();
    let mx = v.iter().fold(1e-9f64, |a, x| a.max(x.abs()));
    let mut f = vec![0.0f32; 24];
    for (i, x) in v.iter().rev().take(6).enumerate() {
        f[i] = (x / mx) as f32;
    }
    for i in 0..(n - 1).min(5) {
        f[6 + i] = ((v[n - 1 - i] - v[n - 2 - i]) / mx) as f32;
    }
    for i in 0..(n - 1).min(5) {
        let a = v[n - 2 - i];
        f[11 + i] = if a.abs() > 1e-9 { (v[n - 1 - i] / a).clamp(-10.0, 10.0) as f32 / 10.0 } else { 0.0 };
    }
    for i in 0..(n - 2).min(4) {
        f[16 + i] = ((v[n - 1 - i] - v[n - 2 - i] - v[n - 3 - i]) / mx) as f32;
    }
    f[20 + (n.min(7) - 3).min(3)] = 1.0;
    f
}

/// Le terme suivant selon une famille, si elle tient sur tous les termes (vérification exacte).
pub fn suivant(v: &[f64], famille: usize) -> Option<f64> {
    let n = v.len();
    let pres = |a: f64, b: f64| (a - b).abs() < 1e-6 * a.abs().max(1.0);
    match famille {
        0 => {
            let d = v[1] - v[0];
            (1..n).all(|i| pres(v[i] - v[i - 1], d)).then(|| v[n - 1] + d)
        }
        1 => {
            if v[0].abs() < 1e-9 {
                return None;
            }
            let r = v[1] / v[0];
            (!pres(r, 1.0) && (1..n).all(|i| pres(v[i], v[i - 1] * r))).then(|| v[n - 1] * r)
        }
        2 => (n >= 4 && (2..n).all(|i| pres(v[i], v[i - 1] + v[i - 2]))).then(|| v[n - 1] + v[n - 2]),
        _ => {
            if n < 4 {
                return None;
            }
            let d2 = v[2] - 2.0 * v[1] + v[0];
            ((2..n).all(|i| pres(v[i] - 2.0 * v[i - 1] + v[i - 2], d2)) && !pres(d2, 0.0)).then(|| 2.0 * v[n - 1] - v[n - 2] + d2)
        }
    }
}

/// Le terme suivant de la suite d'une demande, si la tête « question » y voit une suite.
pub fn resoudre_suite(question: &Tete, famille: &Tete, demande: &str, e: &dyn Fn(&str) -> Vec<f32>) -> Option<f64> {
    let v = nombres_de(demande);
    if v.len() < 3 || v.len() > 12 {
        return None;
    }
    let (k, p) = question.predire(&e(demande));
    if k != 1 || p < 0.9 {
        return None;
    }
    let pr = famille.probas(&traits_suite(&v));
    let mut ordre: Vec<usize> = (0..pr.len()).collect();
    ordre.sort_by(|&a, &b| pr[b].total_cmp(&pr[a]));
    ordre.into_iter().find_map(|f| suivant(&v, f))
}

/// Une suite générée : (termes, famille, suivant).
pub fn suite_generee(graine: u64) -> (Vec<f64>, usize, f64) {
    let mut h = Hasard(graine.wrapping_mul(0x9FB2_1C65_1E98_DF25) | 1);
    let n = 4 + h.sous(4);
    let f = h.sous(FAMILLES_SUITES);
    let mut v: Vec<f64> = Vec::new();
    match f {
        0 => {
            let (a, d) = (h.sous(30) as f64, 1.0 + h.sous(15) as f64);
            let d = if h.sous(5) == 0 { -d } else { d };
            for i in 0..=n {
                v.push(a + d * i as f64);
            }
        }
        1 => {
            let (a, r) = (1.0 + h.sous(5) as f64, 2.0 + h.sous(3) as f64);
            for i in 0..=n {
                v.push(a * r.powi(i as i32));
            }
        }
        2 => {
            let (a, b) = (1.0 + h.sous(4) as f64, 1.0 + h.sous(5) as f64);
            v.push(a);
            v.push(b);
            while v.len() <= n {
                let k = v.len();
                v.push(v[k - 1] + v[k - 2]);
            }
        }
        _ => {
            let (a, b, c) = (h.sous(10) as f64, h.sous(6) as f64, 1.0 + h.sous(3) as f64);
            for i in 0..=n {
                let x = i as f64;
                v.push(a + b * x + c * x * x);
            }
        }
    }
    let suiv = v.pop().unwrap();
    (v, f, suiv)
}

/// Des phrasés de « terme suivant » dans les cinq langues (1), et d'autres demandes avec des nombres (0).
pub fn phrase_suite(v: &[f64], g: usize, suite: bool) -> String {
    let l = v.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(", ");
    let oui = [
        format!("What number comes next in the sequence {l}?"), format!("Continue the series: {l}, …"), format!("Find the next term: {l}"), format!("{l}, ? — what is the missing next number?"),
        format!("Quel est le terme suivant de la suite {l} ?"), format!("Complète la suite : {l}, …"), format!("Trouve le nombre qui suit : {l}"),
        format!("¿Cuál es el siguiente número de la serie {l}?"), format!("Completa la secuencia: {l}, …"),
        format!("Qual è il prossimo numero della serie {l}?"), format!("Completa la sequenza: {l}, …"),
        format!("Wie lautet die nächste Zahl der Folge {l}?"), format!("Setze die Reihe fort: {l}, …"),
    ];
    let a = v.first().copied().unwrap_or(3.0);
    let b = v.get(1).copied().unwrap_or(4.0);
    let non = [
        format!("What is {a} + {b}?"), format!("Combien font {a} × {b} ?"), format!("Calcule {a} - {b}."), format!("Add these numbers: {l}."), format!("Quelle est la somme de {l} ?"),
        format!("What is the average of {l}?"), format!("If today is Monday, what day will it be in {a} days?"), format!("Tom has {a} apples and buys {b} more. How many apples does he have?"),
        format!("¿Cuánto es {a} por {b}?"), format!("Quanto fa {a} più {b}?"), format!("Was ist {a} mal {b}?"), format!("Sort these numbers: {l}."), format!("Quel est le plus grand nombre parmi {l} ?"),
        format!("Les ventes des mois sont {l}. Quelle est la croissance moyenne ?"), format!("Our quarterly revenue was {l} (k€). What is the total for the year?"), format!("Un devis comporte des lignes à {l} €. Calcule le total TTC avec 20 % de TVA."),
        format!("Monthly costs: {l}. Which month had the biggest increase?"), format!("Le stock passe de {a} à {b} unités. Quel est le pourcentage de variation ?"), format!("Employees per team: {l}. What is the median?"),
        format!("Prix unitaires : {l} €. Combien coûtent 3 unités de chaque ?"), format!("Budget lines {l}: by how much do we exceed {b}0?"), format!("Notes de l'élève : {l}. Quelle est sa moyenne ?"), format!("Calcule l'écart-type de {l}."),
        format!("Les délais de livraison sont {l} jours. Lequel est le plus court ?"), format!("Convert {a} km to miles."), format!("A loan of {a}000 € at {b} % for {a} years: what is the monthly payment?"),
        format!("Las ventas fueron {l}. ¿Cuál es el total?"), format!("I costi sono {l}. Qual è la media?"), format!("Die Umsätze waren {l}. Wie hoch ist die Summe?"), format!("Which number is the odd one out: {l}?"), format!("Is {l} sorted in increasing order?"),
    ];
    if suite { oui[g % oui.len()].clone() } else { non[g % non.len()].clone() }
}

/// Les têtes des suites livrées (question, famille), si elles sont là.
pub fn tetes_suites() -> Option<&'static [Tete]> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    T.get_or_init(|| tetes_livrees("suites.bin").filter(|v| v.len() == 2)).as_deref()
}

// ——— Les jours de la semaine (cinq langues) ———
//
// La tête « mot » lit chaque mot de la demande : un jour (7 × 5 langues), un mot de décalage (demain +1,
// après-demain +2, hier −1, avant-hier −2), ou autre. La tête « question » (sur la phrase) dit si l'on demande
// un jour. Le programme exact ajoute le décalage (ou le nombre de jours écrit) et répond dans la langue du jour lu.
pub const JOURS: [[&str; 7]; 5] = [
    ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
    ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
    ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"],
    ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
];
/// Mots de décalage par langue : (mot, jours).
pub const DECALAGES_MOTS: [&[(&str, i64)]; 5] = [
    &[("demain", 1), ("après-demain", 2), ("hier", -1), ("avant-hier", -2)],
    &[("tomorrow", 1), ("yesterday", -1)],
    &[("mañana", 1), ("ayer", -1), ("anteayer", -2)],
    &[("domani", 1), ("dopodomani", 2), ("ieri", -1), ("altroieri", -2)],
    &[("morgen", 1), ("übermorgen", 2), ("gestern", -1), ("vorgestern", -2)],
];
/// Classes de la tête « mot » : 0..35 jour (langue × 7 + jour), 35..39 décalage (+1, +2, −1, −2), 39 autre.
pub const MOTS_JOURS: usize = 40;
pub fn classe_decalage(d: i64) -> usize {
    35 + match d { 1 => 0, 2 => 1, -1 => 2, _ => 3 }
}

/// Le jour demandé, dans la langue du jour lu, si les têtes y voient une question de jour.
pub fn resoudre_jour(question: &Tete, mot: &Tete, demande: &str, e: &dyn Fn(&str) -> Vec<f32>) -> Option<String> {
    let (k, p) = question.predire(&e(demande));
    if k == 0 || p < 0.9 {
        return None;
    }
    let mots: Vec<String> = demande.split(|c: char| c.is_whitespace() || ",.?¿!;:".contains(c)).filter(|m| !m.is_empty()).map(str::to_string).collect();
    let mut jour: Option<(usize, usize)> = None;
    let mut decal = 0i64;
    // Un décalage lu avant le jour cité dit où est ce jour par rapport à aujourd'hui (« si demain est vendredi ») :
    // il compte à rebours ; lu après, il dit le jour demandé.
    for m in &mots {
        let (c, q) = mot.predire(&e(m));
        if q < 0.6 {
            continue;
        }
        if c < 35 {
            jour.get_or_insert((c / 7, c % 7));
        } else if c < 39 {
            let d = [1, 2, -1, -2][c - 35];
            decal += if jour.is_none() { -d } else { d };
        }
    }
    // Le nombre de jours écrit (« dans 3 jours ») s'ajoute.
    // Le nombre de jours écrit s'ajoute vers l'avant, ou vers l'arrière si la tête lit le passé (classe 2).
    let n = nombres_de(demande).first().map_or(0, |x| *x as i64);
    decal += if k == 2 { -n } else { n };
    let (l, j) = jour?;
    Some(format!("{}.", majuscule(JOURS[l][((j as i64 + decal).rem_euclid(7)) as usize])))
}

fn majuscule(m: &str) -> String {
    let mut c = m.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Une question de jour générée (1) ou une autre demande (0), dans une des cinq langues.
pub fn phrase_jour(graine: u64) -> (String, usize, usize, i64) {
    let mut h = Hasard(graine.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1);
    let l = h.sous(5);
    let j = h.sous(7);
    let jo = JOURS[l][j];
    let n = 1 + h.sous(9) as i64;
    let (mot, dm) = DECALAGES_MOTS[l][h.sous(DECALAGES_MOTS[l].len())];
    let oui = h.sous(2) != 0;
    if !oui {
        let autres = [
            format!("Le magasin ouvre le {jo} à {n} heures."), format!("I go swimming every {jo}."), format!("El {jo} tengo {n} clases."), format!("Il {jo} vado al mercato."),
            format!("Am {jo} habe ich {n} Termine."), format!("What is {n} + {n}?"), format!("Quelle heure est-il ?"), format!("¿Cuántos días tiene una semana?"), format!("How many days are in {n} weeks?"),
            format!("Rédige une lettre proposant un rendez-vous {jo} {n} à 10h."), format!("Write an email to move the meeting to {jo} at {n} pm."), format!("La réunion de {jo} est décalée à {mot} matin, préviens l'équipe."),
            format!("Quel temps fera-t-il à Lyon {jo} ?"), format!("What will the weather be like on {jo}?"), format!("Corrige : on se voit {jo} prochain a {n} heure."), format!("Résume : la livraison arrive {jo}, le paiement {mot}."),
            format!("Que sais-tu faire ? • {jo} • {mot} matin"), format!("Ajoute à l'agenda : dentiste {jo} à {n}h."), format!("Scrivi una lettera per fissare un incontro {jo} alle {n}."), format!("Schreib eine E-Mail: Treffen am {jo} um {n} Uhr."),
            format!("Escribe un correo para la reunión del {jo} a las {n}."), format!("Remind me {mot} to call Paul."), format!("Traduis en anglais : je pars {jo}."),
            format!("Corrige l'orthographe : {jo} dernié, nous somme allé au marcher."), format!("Fix the spelling: last {jo} we whent to the shop {n} times."), format!("Il y a {n} jours, {jo}, j'ai vu Paul. Résume ce message."),
            format!("{n} days ago, on {jo}, the server crashed. Write the incident report."),
            format!("Tu préfères {jo} ou {} pour la réunion ?", JOURS[l][(j + 1) % 7]), format!("Which is better for the meeting, {jo} or {}?", JOURS[l][(j + 2) % 7]), format!("On se voit {jo} ou {} ?", JOURS[l][(j + 3) % 7]),
            format!("¿Prefieres el {jo} o el {}?", JOURS[l][(j + 1) % 7]), format!("Meglio {jo} o {}?", JOURS[l][(j + 2) % 7]), format!("Lieber {jo} oder {}?", JOURS[l][(j + 4) % 7]),
            format!("Quel jour est le mieux pour la livraison, {jo} ou {} ?", JOURS[l][(j + 5) % 7]), format!("What day suits you best this week?"),
            format!("What time does the market open on {jo}s?"), format!("Le marché a lieu le {jo}. À quelle heure ouvre-t-il ?"), format!("Is the museum open on {jo}?"), format!("La piscine est-elle ouverte le {jo} ?"),
            format!("¿A qué hora abre la farmacia el {jo}?"), format!("A che ora apre il negozio di {jo}?"), format!("Wann öffnet die Bibliothek am {jo}?"), format!("Which shops are closed on {jo}?"),
            format!("Le cours de yoga a lieu tous les {jo}s à {n}h. Combien de séances en {n} semaines ?"), format!("Every {jo} I run {n} km. How far do I run in a month?"), format!("Les poubelles passent le {jo} ; que faut-il sortir ?"), format!("Hace {n} días, el {jo}, llegó el paquete. Tradúcelo al inglés."), format!("Vor {n} Tagen, am {jo}, war das Treffen. Fasse zusammen."),
        ];
        return (autres[h.sous(autres.len())].clone(), 0, l, 0);
    }
    let avec_nombre = h.sous(2) == 0;
    // Chaînes relatives : « si demain est X, quel jour était-on hier ? »
    if h.sous(4) == 0 {
        let mots = DECALAGES_MOTS[l];
        let (m1, d1) = mots[h.sous(mots.len())];
        let (m2, d2) = mots[h.sous(mots.len())];
        let q = [
            format!("Si {m1} est {jo}, quel jour sera-t-on {m2} ?"), format!("If {m1} is {jo}, what day is {m2}?"), format!("Si {m1} es {jo}, ¿qué día es {m2}?"),
            format!("Se {m1} è {jo}, che giorno è {m2}?"), format!("Wenn {m1} {jo} ist, welcher Tag ist {m2}?"),
        ][l].clone();
        return (q, 1, l, (j as i64 - d1 + d2).rem_euclid(7));
    }
    if avec_nombre && h.sous(2) == 0 {
        let q = [
            format!("Si aujourd'hui est {jo}, quel jour était-on il y a {n} jours ?"), format!("Today is {jo}. What day was it {n} days ago?"), format!("Hoy es {jo}. ¿Qué día era hace {n} días?"),
            format!("Oggi è {jo}. Che giorno era {n} giorni fa?"), format!("Heute ist {jo}. Welcher Tag war vor {n} Tagen?"),
        ][l].clone();
        return (q, 2, l, (j as i64 - n).rem_euclid(7));
    }
    let q = match (l, avec_nombre) {
        (0, true) => format!("Si on est {jo}, quel jour sera-t-on dans {n} jours ?"),
        (0, false) => format!("Si aujourd'hui c'est {jo}, quel jour serons-nous {mot} ?"),
        (1, true) => format!("Today is {jo}. Which day is it {n} days from now?"),
        (1, false) => format!("If today is {jo}, what day was it {mot}?"),
        (2, true) => format!("Hoy es {jo}. ¿Qué día es en {n} días?"),
        (2, false) => format!("Si hoy es {jo}, ¿qué día es {mot}?"),
        (3, true) => format!("Oggi è {jo}. Che giorno sarà tra {n} giorni?"),
        (3, false) => format!("Se oggi è {jo}, che giorno è {mot}?"),
        (4, true) => format!("Heute ist {jo}. Welcher Tag ist in {n} Tagen?"),
        _ => format!("Wenn heute {jo} ist, welcher Tag ist {mot}?"),
    };
    (q, 1, l, if avec_nombre { (j as i64 + n).rem_euclid(7) } else { (j as i64 + dm).rem_euclid(7) })
}

/// Les têtes des jours livrées (question, mot), si elles sont là.
pub fn tetes_jours() -> Option<&'static [Tete]> {
    static T: std::sync::OnceLock<Option<Vec<Tete>>> = std::sync::OnceLock::new();
    T.get_or_init(|| tetes_livrees("jours.bin").filter(|v| v.len() == 2)).as_deref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_expressions_et_les_menteurs() {
        let a = expression("not ( True ) and ( True ) is").unwrap();
        assert!(!a.valeur());
        assert!(expression("True or not False and True and False is").unwrap().valeur());
        assert!(expression("The cat is").is_none());
        let m = menteurs("Question: Vina tells the truth. Helene says Vina lies. Kandi says Helene tells the truth. Jamey says Kandi lies. Ka says Jamey lies. Does Ka tell the truth?").unwrap();
        assert!(!m.valeur());
    }

    #[test]
    fn l_outil_revient_au_depart() {
        assert!(revient(&[(3, 1), (2, 3), (3, 2)]));
        assert!(!revient(&[(0, 10), (0, 7)]));
        assert!(revient(&[(0, 2), (6, 0), (0, 2)]));
        assert_eq!(phrases_de_marche("return to the starting point? Always face forward. Take 1 step right.\nOptions:\n- Yes\n- No").unwrap().len(), 2);
    }

    #[test]
    fn les_dates_se_calculent() {
        assert_eq!(ecrire_date(decaler((1937, 12, 24), (1, 0, 0))), "12/25/1937");
        assert_eq!(ecrire_date(decaler((1987, 1, 2), (0, -1, 0))), "12/02/1986");
        assert_eq!(ecrire_date(decaler((2000, 2, 28), (1, 0, 0))), "02/29/2000");
        assert_eq!(ecrire_date(decaler((1972, 7, 8), (-7, 0, 0))), "07/01/1972");
    }

    #[test]
    fn le_compositeur_apprend_et_relit_ses_octets() {
        let (c, j) = apprendre(60_000, 7);
        assert!(j > 0.9, "justesse {j}");
        let o = crate::coffre::chiffrer(&c.en_octets()).unwrap();
        let r = Compositeur::depuis_octets(&o).unwrap();
        let a = expression("not True or False or ( False ) is").unwrap();
        assert!((r.proba(&a) - c.proba(&a)).abs() < 1e-6);
    }
}
