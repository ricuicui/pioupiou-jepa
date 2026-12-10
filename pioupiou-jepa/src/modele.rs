// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Prototype de modèle JEPA pour Pioupiou JEPA, en Rust pur (aucune bibliothèque).
//!
//! - **Encodeur** : une phrase → un vecteur de sens `z` (sac de mots et de trigrammes de
//!   lettres hachés, puis une couche `tanh`). Les chiffres sont ramenés à `0` : le sens
//!   d'une relance ne dépend pas du montant.
//! - **Encodeur cible** : copie de l'encodeur mise à jour par moyenne glissante (EMA),
//!   sans gradient, comme dans I-JEPA : c'est lui qui donne la représentation à prévoir.
//! - **Prédicteur** : à partir du sens de la demande et de la dernière phrase écrite,
//!   prévoit le sens de la phrase suivante. Perte : 1 − cosinus, dans l'espace des
//!   représentations, jamais sur les mots.
//!
//! Mesures : précision « phrase suivante » (choisir la bonne parmi les phrases de la
//! lettre ; hasard = 1/5) et sonde de l'aiguilleur (classifieur linéaire sur `z` gelé).

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

/// Traits hachés.
pub const H: usize = 8192;
/// Bit de poids fort d'une longueur de vecteur : les valeurs qui suivent sont en f16.
const F16: u32 = 1 << 31;
/// Taille du plongement des traits.
pub const E: usize = 64;
/// Taille de la représentation (le « sens »).
/// Essayé à 128 (avec E = 128, P = 256) le 22/11 : moins bien sur les trois bancs
/// (aiguilleur 92,8 % contre 97,6 %, résumés 30 % parfaits) ; on garde 64.
pub const Z: usize = 64;
/// Couche cachée du prédicteur.
pub const P: usize = 128;

const EMA: f32 = 0.996;
const EMA_TOUS: usize = 16;

// ——— Hasard (initialisation, mélange) ———

struct Alea(u64);

impl Alea {
    fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn uniforme(&mut self, borne: f32) -> f32 {
        ((self.suivant() >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0) * borne
    }
    fn melanger<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, (self.suivant() % (i as u64 + 1)) as usize);
        }
    }
}

fn aleatoire(n: usize, borne: f32, a: &mut Alea) -> Vec<f32> {
    (0..n).map(|_| a.uniforme(borne)).collect()
}

// ——— Traits ———

fn hacher(s: &str) -> usize {
    hacher_parties(&[s.as_bytes()])
}

/// FNV-1a de morceaux mis bout à bout, sans assembler de texte (même valeur que `hacher`
/// sur la concaténation).
fn hacher_parties(parties: &[&[u8]]) -> usize {
    hacher_parties_sur(parties, H)
}

/// Le même hachage, rangé sur `cases` cases (un multiple de H : la case `h % cases` retombe sur
/// la case `h % H` ; encodeur à grande table du 09/12).
fn hacher_parties_sur(parties: &[&[u8]], cases: usize) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in parties.iter().flat_map(|p| p.iter()) {
        h = (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    (h % cases as u64) as usize
}

/// Paires de mots dans les traits : essayées le 22/11, elles font baisser l'aiguilleur
/// (80 % contre 86 % sur 1 000 demandes) sans régler la négation ; coupées.
const PAIRES: bool = false;

/// Symboles qui portent du sens (calcul, pourcentage, monnaie, question).
const SYMBOLES: &str = "+-×*/÷=%€$£?";
/// Poids du contenu après les premiers mots (la consigne). Essayé à 0,25 et 0,5 : moins bien
/// que 1 pour l'aiguilleur (79 % et 83 % contre 85 %), on garde donc 1.
const MOTS_CONSIGNE: usize = 8;
const POIDS_CONTENU: f32 = 1.0;

fn sans_accent(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ÿ' => 'y',
        '’' => '\'',
        _ => c,
    }
}

/// Les traits pondérés d'une phrase : mots, trigrammes de lettres et symboles, en
/// minuscules, chiffres → 0 ; poids 1 pour les 8 premiers mots, 0,25 ensuite.
pub fn traits_ponderes(texte: &str) -> Vec<(usize, f32)> {
    traits_groupes(texte).into_iter().flatten().collect()
}

/// Les mêmes traits, groupés par mot (le mot et ses trigrammes ; un symbole seul) : l'abandon
/// de mots entiers à l'apprentissage de l'aiguilleur s'en sert.
pub fn traits_groupes(texte: &str) -> Vec<Vec<(usize, f32)>> {
    traits_groupes_sur(texte, H)
}

/// Les traits pondérés hachés sur `cases` cases (voir `hacher_parties_sur`).
pub fn traits_ponderes_sur(texte: &str, cases: usize) -> Vec<(usize, f32)> {
    traits_groupes_sur(texte, cases).into_iter().flatten().collect()
}

fn traits_groupes_sur(texte: &str, cases: usize) -> Vec<Vec<(usize, f32)>> {
    // Minuscules, chiffres → 0, accents retirés (« écran » et « ecran » se lisent pareil).
    let propre: String = texte.to_lowercase().chars().map(|c| if c.is_ascii_digit() { '0' } else { sans_accent(c) }).collect();
    let mut t: Vec<Vec<(usize, f32)>> = Vec::new();
    let mut rang = 0;
    let mut mot = String::new();
    // Le mot précédent : les paires de mots (« off dark », « mode nuit ») distinguent
    // « turn off dark mode » de « dark mode ».
    let mut precedent = String::new();
    let mut vider = |mot: &mut String, rang: &mut usize, t: &mut Vec<Vec<(usize, f32)>>| {
        if mot.is_empty() {
            return;
        }
        let poids = if *rang < MOTS_CONSIGNE { 1.0 } else { POIDS_CONTENU };
        let mut g = vec![(hacher_parties_sur(&[b"m:", mot.as_bytes()], cases), poids)];
        if PAIRES && !precedent.is_empty() {
            g.push((hacher(&format!("p:{precedent} {mot}")), poids));
        }
        precedent = mot.clone();
        // Trigrammes de « <mot> », hachés depuis les octets UTF-8 de leurs trois lettres.
        let lettres: Vec<char> = std::iter::once('<').chain(mot.chars()).chain(std::iter::once('>')).collect();
        let mut tampon = [0u8; 12];
        for tri in lettres.windows(3) {
            let mut n = 0;
            for c in tri {
                n += c.encode_utf8(&mut tampon[n..]).len();
            }
            g.push((hacher_parties_sur(&[&tampon[..n]], cases), poids));
        }
        t.push(g);
        *rang += 1;
        mot.clear();
    };
    for c in propre.chars() {
        if c.is_alphanumeric() {
            mot.push(c);
        } else {
            vider(&mut mot, &mut rang, &mut t);
            if SYMBOLES.contains(c) {
                let poids = if rang < MOTS_CONSIGNE { 1.0 } else { POIDS_CONTENU };
                let mut tampon = [0u8; 4];
                t.push(vec![(hacher_parties_sur(&[b"s:", c.encode_utf8(&mut tampon).as_bytes()], cases), poids)]);
            }
        }
    }
    vider(&mut mot, &mut rang, &mut t);
    t
}

/// Les traits d'une phrase, sans les poids.
pub fn traits(texte: &str) -> Vec<usize> {
    traits_ponderes(texte).into_iter().map(|(f, _)| f).collect()
}

// ——— Encodeur ———

#[derive(Clone)]
pub struct Encodeur {
    plongements: Vec<f32>,
    a: Vec<f32>,
    b: Vec<f32>,
    /// Nombre de cases de la table des traits : H, ou un multiple de H pour l'encodeur de
    /// jepa.bin à grande table (09/12 : 65 536 cases, cinq langues sans se marcher dessus).
    cases: usize,
}

struct Passe {
    traits: Vec<(usize, f32)>,
    e: Vec<f32>,
    z: Vec<f32>,
}

impl Encodeur {
    fn new(a: &mut Alea) -> Self {
        Encodeur { plongements: aleatoire(H * E, 0.5, a), a: aleatoire(Z * E, (6.0 / (E + Z) as f32).sqrt(), a), b: vec![0.0; Z], cases: H }
    }

    /// Nombre de cases de la table des traits.
    pub fn cases(&self) -> usize {
        self.cases
    }

    /// L'encodeur ramené à H cases (moyenne des cases qui retombent sur la même case `% H`) :
    /// pour un aiguilleur, qui lit les traits hachés sur H cases. Identique si déjà à H cases.
    pub fn replie(&self) -> Encodeur {
        if self.cases == H {
            return self.clone();
        }
        let k = (self.cases / H) as f32;
        let mut pl = vec![0.0f32; H * E];
        for (i, x) in self.plongements.iter().enumerate() {
            pl[(i / E) % H * E + i % E] += x / k;
        }
        Encodeur { plongements: pl, a: self.a.clone(), b: self.b.clone(), cases: H }
    }

    fn passe(&self, texte: &str) -> Passe {
        self.passe_traits(if self.cases == H { traits_ponderes(texte) } else { traits_ponderes_sur(texte, self.cases) })
    }

    fn passe_traits(&self, traits: Vec<(usize, f32)>) -> Passe {
        let s = 1.0 / traits.iter().map(|t| t.1).sum::<f32>().max(1.0).sqrt();
        let mut e = vec![0.0; E];
        for &(f, poids) in &traits {
            for (ej, w) in e.iter_mut().zip(&self.plongements[f * E..(f + 1) * E]) {
                *ej += poids * w;
            }
        }
        e.iter_mut().for_each(|x| *x *= s);
        // tanh(b + Σ a·e) ligne par ligne, les sommes huit lignes à la fois (`sommes_lignes` :
        // mêmes additions dans le même ordre, mêmes nombres au bit près).
        let z = sommes_lignes(&self.a, &e, 0..Z).into_iter().zip(&self.b).map(|(somme, b)| (b + somme).tanh()).collect();
        Passe { traits, e, z }
    }

    /// Le sens d'une phrase.
    pub fn encoder(&self, texte: &str) -> Vec<f32> {
        self.passe(texte).z
    }

    /// Rétropropagation : ajoute aux gradients de `a`, `b` ; met à jour les plongements touchés.
    fn retro(&mut self, p: &Passe, dz: &[f32], ga: &mut [f32], gb: &mut [f32], pas_plongement: f32) {
        let du: Vec<f32> = (0..Z).map(|i| dz[i] * (1.0 - p.z[i] * p.z[i])).collect();
        let mut de = vec![0.0; E];
        for i in 0..Z {
            gb[i] += du[i];
            for j in 0..E {
                ga[i * E + j] += du[i] * p.e[j];
                de[j] += self.a[i * E + j] * du[i];
            }
        }
        let s = 1.0 / p.traits.iter().map(|t| t.1).sum::<f32>().max(1.0).sqrt();
        for &(f, poids) in &p.traits {
            for (w, d) in self.plongements[f * E..(f + 1) * E].iter_mut().zip(&de) {
                *w -= pas_plongement * s * poids * d;
            }
        }
    }
}

// ——— Prédicteur ———

#[derive(Clone)]
pub struct Predicteur {
    w1: Vec<f32>,
    c1: Vec<f32>,
    w2: Vec<f32>,
    c2: Vec<f32>,
}

impl Predicteur {
    fn new(a: &mut Alea) -> Self {
        Predicteur {
            w1: aleatoire(P * 2 * Z, (6.0 / (2 * Z + P) as f32).sqrt(), a),
            c1: vec![0.0; P],
            w2: aleatoire(Z * P, (6.0 / (P + Z) as f32).sqrt(), a),
            c2: vec![0.0; Z],
        }
    }

    fn avant(&self, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let h: Vec<f32> = (0..P).map(|k| (self.c1[k] + (0..2 * Z).map(|m| self.w1[k * 2 * Z + m] * x[m]).sum::<f32>()).max(0.0)).collect();
        let p = (0..Z).map(|i| self.c2[i] + (0..P).map(|k| self.w2[i * P + k] * h[k]).sum::<f32>()).collect();
        (h, p)
    }
}

// ——— Adam ———

struct Adam {
    m: Vec<f32>,
    v: Vec<f32>,
}

impl Adam {
    fn new(n: usize) -> Self {
        Adam { m: vec![0.0; n], v: vec![0.0; n] }
    }
    fn pas(&mut self, w: &mut [f32], g: &[f32], lr: f32, t: i32) {
        let (b1, b2) = (0.9f32, 0.999f32);
        let (c1, c2) = (1.0 - b1.powi(t), 1.0 - b2.powi(t));
        for i in 0..w.len() {
            self.m[i] = b1 * self.m[i] + (1.0 - b1) * g[i];
            self.v[i] = b2 * self.v[i] + (1.0 - b2) * g[i] * g[i];
            w[i] -= lr * (self.m[i] / c1) / ((self.v[i] / c2).sqrt() + 1e-8);
        }
    }
}

fn norme(v: &[f32]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6)
}

pub fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (norme(a) * norme(b))
}

fn moyenne_glissante(cible: &mut [f32], source: &[f32], tau: f32) {
    for (c, s) in cible.iter_mut().zip(source) {
        *c = tau * *c + (1.0 - tau) * s;
    }
}

// ——— Le modèle ———

/// Une paire JEPA « phrase suivante ».
#[derive(Clone, Debug)]
pub struct Paire {
    pub demande: String,
    pub derniere: String,
    pub cible: String,
    pub lettre: String,
}

/// Les paires « suivante » d'un jeu JEPA (enregistrements de `jepa/*.jsonl`).
pub fn paires(jepa: &[Value]) -> Vec<Paire> {
    jepa.iter()
        .filter(|e| e["tache"] == "suivante")
        .filter_map(|e| {
            let contexte = e["contexte"].as_array()?;
            Some(Paire {
                demande: contexte.first()?.as_str()?.to_string(),
                derniere: contexte.last()?.as_str()?.to_string(),
                cible: e["cible"].as_str()?.to_string(),
                lettre: e["lettre"].as_str()?.to_string(),
            })
        })
        .collect()
}

pub struct Modele {
    pub encodeur: Encodeur,
    pub cible: Encodeur,
    pub predicteur: Predicteur,
    adam: [Adam; 6],
    t: i32,
    alea: Alea,
}

impl Modele {
    pub fn new(graine: u64) -> Self {
        let mut a = Alea(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let encodeur = Encodeur::new(&mut a);
        let predicteur = Predicteur::new(&mut a);
        Modele {
            cible: encodeur.clone(),
            encodeur,
            predicteur,
            adam: [Adam::new(Z * E), Adam::new(Z), Adam::new(P * 2 * Z), Adam::new(P), Adam::new(Z * P), Adam::new(Z)],
            t: 0,
            alea: a,
        }
    }

    /// Prévoit le sens de la phrase suivante.
    pub fn predire(&self, demande: &str, derniere: &str) -> Vec<f32> {
        let mut x = self.encodeur.encoder(demande);
        x.extend(self.encodeur.encoder(derniere));
        self.predicteur.avant(&x).1
    }

    /// Une étape d'apprentissage ; renvoie la perte (1 − cosinus).
    fn etape(&mut self, paire: &Paire, lr: f32, pas_plongement: f32) -> f32 {
        self.etape_avec(paire, lr, pas_plongement, true)
    }

    /// Une étape ; `encodeur_aussi` faux : seul le prédicteur bouge (l'encodeur et la cible restent tels quels).
    fn etape_avec(&mut self, paire: &Paire, lr: f32, pas_plongement: f32, encodeur_aussi: bool) -> f32 {
        let pd = self.encodeur.passe(&paire.demande);
        let pl = self.encodeur.passe(&paire.derniere);
        let mut x = pd.z.clone();
        x.extend_from_slice(&pl.z);
        let (h, p) = self.predicteur.avant(&x);
        let cible = self.cible.encoder(&paire.cible);

        // Perte 1 − cos(p, cible) ; la cible ne reçoit pas de gradient.
        let (np, nc) = (norme(&p), norme(&cible));
        let c = cosinus(&p, &cible);
        let dp: Vec<f32> = (0..Z).map(|i| -(cible[i] / (nc * np) - c * p[i] / (np * np))).collect();

        // Prédicteur.
        let pr = &self.predicteur;
        let mut gw2 = vec![0.0; Z * P];
        let mut dh = vec![0.0; P];
        for i in 0..Z {
            for k in 0..P {
                gw2[i * P + k] = dp[i] * h[k];
                dh[k] += pr.w2[i * P + k] * dp[i];
            }
        }
        let dhp: Vec<f32> = (0..P).map(|k| if h[k] > 0.0 { dh[k] } else { 0.0 }).collect();
        let mut gw1 = vec![0.0; P * 2 * Z];
        let mut dx = vec![0.0; 2 * Z];
        for k in 0..P {
            for m in 0..2 * Z {
                gw1[k * 2 * Z + m] = dhp[k] * x[m];
                dx[m] += pr.w1[k * 2 * Z + m] * dhp[k];
            }
        }

        // Encodeur (deux passes : la demande et la dernière phrase).
        let (mut ga, mut gb) = (vec![0.0; Z * E], vec![0.0; Z]);
        if encodeur_aussi {
            self.encodeur.retro(&pd, &dx[..Z], &mut ga, &mut gb, pas_plongement);
            self.encodeur.retro(&pl, &dx[Z..], &mut ga, &mut gb, pas_plongement);
        }

        self.t += 1;
        let t = self.t;
        let [aa, ab, a1, ac1, a2, ac2] = &mut self.adam;
        if encodeur_aussi {
            aa.pas(&mut self.encodeur.a, &ga, lr, t);
            ab.pas(&mut self.encodeur.b, &gb, lr, t);
        }
        a1.pas(&mut self.predicteur.w1, &gw1, lr, t);
        ac1.pas(&mut self.predicteur.c1, &dhp, lr, t);
        a2.pas(&mut self.predicteur.w2, &gw2, lr, t);
        ac2.pas(&mut self.predicteur.c2, &dp, lr, t);

        if !encodeur_aussi {
            return 1.0 - c;
        }
        // Encodeur cible : moyenne glissante de l'encodeur.
        moyenne_glissante(&mut self.cible.a, &self.encodeur.a, EMA);
        moyenne_glissante(&mut self.cible.b, &self.encodeur.b, EMA);
        if t as usize % EMA_TOUS == 0 && self.encodeur.cases == self.cible.cases {
            moyenne_glissante(&mut self.cible.plongements, &self.encodeur.plongements, EMA.powi(EMA_TOUS as i32));
        }
        1.0 - c
    }

    /// Apprend sur les paires ; renvoie la perte moyenne de chaque époque.
    pub fn apprendre(&mut self, paires: &[Paire], epoques: usize, lr: f32) -> Vec<f32> {
        let mut ordre: Vec<usize> = (0..paires.len()).collect();
        let mut pertes = Vec::new();
        for _ in 0..epoques {
            self.alea.melanger(&mut ordre);
            let total: f32 = ordre.iter().map(|&i| self.etape(&paires[i], lr, lr * 20.0)).sum();
            pertes.push(total / paires.len().max(1) as f32);
        }
        pertes
    }

    /// Réapprend le prédicteur seul (encodeur et cible tels quels) : après un changement de l'encodeur.
    pub fn apprendre_predicteur(&mut self, paires: &[Paire], epoques: usize, lr: f32) -> Vec<f32> {
        let mut ordre: Vec<usize> = (0..paires.len()).collect();
        let mut pertes = Vec::new();
        for _ in 0..epoques {
            self.alea.melanger(&mut ordre);
            let total: f32 = ordre.iter().map(|&i| self.etape_avec(&paires[i], lr, 0.0, false)).sum();
            pertes.push(total / paires.len().max(1) as f32);
        }
        pertes
    }

    /// Écart-type moyen des représentations cibles : proche de 0 = effondrement.
    pub fn dispersion(&self, textes: &[&str]) -> f32 {
        let zs: Vec<Vec<f32>> = textes.iter().map(|t| self.cible.encoder(t)).collect();
        let n = zs.len().max(1) as f32;
        (0..Z)
            .map(|i| {
                let m = zs.iter().map(|z| z[i]).sum::<f32>() / n;
                (zs.iter().map(|z| (z[i] - m).powi(2)).sum::<f32>() / n).sqrt()
            })
            .sum::<f32>()
            / Z as f32
    }

    /// Les poids, à plat (encodeur, encodeur cible, prédicteur), précédés d'un en-tête.
    pub fn en_octets(&self) -> Vec<u8> {
        // PJEPA0 : encodeur à H cases ; PJEPA1 (09/12) : l'encodeur a sa propre taille de table,
        // la cible garde H cases.
        let grand = self.encodeur.cases != H;
        let mut o = if grand { b"PJEPA1".to_vec() } else { b"PJEPA0".to_vec() };
        let dims: &[usize] = if grand { &[self.encodeur.cases, E, Z, P, self.cible.cases] } else { &[H, E, Z, P] };
        for d in dims {
            o.extend((*d as u32).to_le_bytes());
        }
        for v in [
            &self.encodeur.plongements, &self.encodeur.a, &self.encodeur.b,
            &self.cible.plongements, &self.cible.a, &self.cible.b,
            &self.predicteur.w1, &self.predicteur.c1, &self.predicteur.w2, &self.predicteur.c2,
        ] {
            for x in v.iter() {
                o.extend(x.to_le_bytes());
            }
        }
        o
    }

    /// Recharge des poids écrits par `en_octets`.
    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        let grand = match o.get(..6) {
            Some(b"PJEPA0") => false,
            Some(b"PJEPA1") => true,
            _ => return Err("fichier JEPA inconnu".into()),
        };
        let fin = if grand { 26 } else { 22 };
        let dims: Vec<usize> = o.get(6..fin).ok_or("fichier tronqué")?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as usize).collect();
        let mut m = Modele::new(0);
        if grand {
            let cases = dims[0];
            if dims[1..] != [E, Z, P, H] || cases == 0 || cases % H != 0 {
                return Err(format!("dimensions {dims:?}, attendu [k × {H}, {E}, {Z}, {P}, {H}]"));
            }
            m.encodeur.plongements = vec![0.0; cases * E];
            m.encodeur.cases = cases;
        } else if dims != [H, E, Z, P] {
            return Err(format!("dimensions {dims:?}, attendu {:?}", [H, E, Z, P]));
        }
        let mut pos = fin;
        for v in [
            &mut m.encodeur.plongements, &mut m.encodeur.a, &mut m.encodeur.b,
            &mut m.cible.plongements, &mut m.cible.a, &mut m.cible.b,
            &mut m.predicteur.w1, &mut m.predicteur.c1, &mut m.predicteur.w2, &mut m.predicteur.c2,
        ] {
            let octets = o.get(pos..pos + 4 * v.len()).ok_or("fichier tronqué")?;
            for (x, c) in v.iter_mut().zip(octets.chunks_exact(4)) {
                *x = f32::from_le_bytes(c.try_into().unwrap());
            }
            pos += 4 * v.len();
        }
        Ok(m)
    }
}

// ——— Mesures ———

/// Part des paires où la vraie phrase suivante est la plus proche de la prédiction, parmi
/// toutes les phrases de la même lettre (hasard = 1 / nombre de phrases).
pub fn precision_suivante(m: &Modele, paires: &[Paire]) -> f64 {
    let mut par_lettre: HashMap<&str, Vec<&str>> = HashMap::new();
    for p in paires {
        par_lettre.entry(&p.lettre).or_default().push(&p.cible);
    }
    // Les sens des phrases, puis les prédictions : sur tous les cœurs.
    let phrases: Vec<&str> = { let mut v: Vec<&str> = paires.iter().map(|p| p.cible.as_str()).collect(); v.sort(); v.dedup(); v };
    let sens: HashMap<&str, Vec<f32>> = phrases.iter().copied().zip(crate::parallele::en_parallele(&phrases, |c| m.cible.encoder(c))).collect();
    let justes: usize = crate::parallele::en_parallele(paires, |p| {
        let prediction = m.predire(&p.demande, &p.derniere);
        let meilleure = par_lettre[p.lettre.as_str()].iter().map(|&c| (cosinus(&prediction, &sens[c]), c)).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, c)| c);
        usize::from(meilleure == Some(p.cible.as_str()))
    })
    .into_iter()
    .sum();
    justes as f64 / paires.len().max(1) as f64
}

/// L'aiguilleur : une demande → l'une des 51 actions. Une couche softmax posée sur
/// l'encodeur JEPA ; `affiner` laisse aussi l'encodeur apprendre, sinon il reste gelé
/// (la précision mesure alors seulement ce que le JEPA a appris).
/// La tête d'intention du JEPA principal (09/12) : une couche softmax sur le sens z de l'encodeur
/// (fois 2) et sur ses traits hachés sur H cases. Apprise en anglais et en français
/// (`src/bin/apprendre_tete_intention.rs`), encodeur figé. Elle dépend du jepa.bin avec lequel
/// elle a été apprise : à réapprendre (quelques secondes) quand jepa.bin change.
#[derive(Clone)]
pub struct TeteIntention {
    pub classes: Vec<String>,
    w: Vec<f32>,
    b: Vec<f32>,
}

impl TeteIntention {
    const N: usize = Z + H;

    fn traits(enc: &Encodeur, texte: &str) -> Vec<(usize, f32)> {
        let mut v: Vec<(usize, f32)> = enc.encoder(texte).into_iter().enumerate().map(|(i, x)| (i, 2.0 * x)).collect();
        v.extend(traits_ponderes(texte).into_iter().map(|(i, x)| (Z + i, x)));
        v
    }

    fn scores(&self, x: &[(usize, f32)]) -> Vec<f32> {
        let k = self.classes.len();
        let mut s = self.b.clone();
        for &(i, v) in x {
            for (sc, w) in s.iter_mut().zip(&self.w[i * k..(i + 1) * k]) {
                *sc += w * v;
            }
        }
        s
    }

    /// Apprend sur des exemples (texte, intention), l'encodeur restant tel quel.
    pub fn apprendre(enc: &Encodeur, exemples: &[(String, String)], epoques: usize) -> Self {
        let mut classes: Vec<String> = exemples.iter().map(|(_, c)| c.clone()).collect();
        classes.sort();
        classes.dedup();
        let k = classes.len();
        let indice: HashMap<&str, usize> = classes.iter().enumerate().map(|(i, c)| (c.as_str(), i)).collect();
        let ex: Vec<(Vec<(usize, f32)>, usize)> = exemples.iter().map(|(t, c)| (Self::traits(enc, t), indice[c.as_str()])).collect();
        let mut t = TeteIntention { classes: classes.clone(), w: vec![0.0; Self::N * k], b: vec![0.0; k] };
        let mut ordre: Vec<usize> = (0..ex.len()).collect();
        let mut a = Alea(0x1234_5679);
        for ep in 0..epoques {
            a.melanger(&mut ordre);
            let lr = 0.2 / (1.0 + ep as f32 * 0.2);
            for &n in &ordre {
                let (x, cible) = &ex[n];
                let s = t.scores(x);
                let mx = s.iter().cloned().fold(f32::MIN, f32::max);
                let e: Vec<f32> = s.iter().map(|v| (v - mx).exp()).collect();
                let somme: f32 = e.iter().sum();
                for c in 0..k {
                    let g = e[c] / somme - if c == *cible { 1.0 } else { 0.0 };
                    if g.abs() < 1e-4 {
                        continue;
                    }
                    t.b[c] -= lr * g;
                    for &(i, v) in x {
                        t.w[i * k + c] -= lr * g * v;
                    }
                }
            }
        }
        t
    }

    /// Les `n` intentions les plus probables, de la plus sûre à la moins sûre.
    pub fn classement(&self, enc: &Encodeur, texte: &str, n: usize) -> Vec<(String, f32)> {
        let s = self.scores(&Self::traits(enc, texte));
        let mx = s.iter().cloned().fold(f32::MIN, f32::max);
        let e: Vec<f32> = s.iter().map(|v| (v - mx).exp()).collect();
        let somme: f32 = e.iter().sum();
        let mut v: Vec<(String, f32)> = self.classes.iter().cloned().zip(e.into_iter().map(|x| x / somme)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.truncate(n);
        v
    }

    /// L'intention choisie et sa probabilité.
    pub fn choisir(&self, enc: &Encodeur, texte: &str) -> (String, f32) {
        self.classement(enc, texte, 1).into_iter().next().unwrap_or_default()
    }

    /// Format « PTINT1 » : k, puis les noms (longueur u32 + octets), puis w et b en f32 (petit-boutiste).
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PTINT1".to_vec();
        o.extend((self.classes.len() as u32).to_le_bytes());
        for c in &self.classes {
            o.extend((c.len() as u32).to_le_bytes());
            o.extend(c.as_bytes());
        }
        for x in self.w.iter().chain(&self.b) {
            o.extend(x.to_le_bytes());
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        let o = o.strip_prefix(b"PTINT1").ok_or("pas une tête d'intention (PTINT1)")?;
        let mut pos = 0;
        let mut u32_ = |pos: &mut usize| -> Result<usize, String> {
            let v = o.get(*pos..*pos + 4).ok_or("tête d'intention tronquée")?;
            *pos += 4;
            Ok(u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as usize)
        };
        let k = u32_(&mut pos)?;
        let mut classes = Vec::with_capacity(k);
        for _ in 0..k {
            let n = u32_(&mut pos)?;
            let s = o.get(pos..pos + n).ok_or("tête d'intention tronquée")?;
            classes.push(String::from_utf8(s.to_vec()).map_err(|e| e.to_string())?);
            pos += n;
        }
        let reste = &o[pos..];
        if reste.len() != (Self::N * k + k) * 4 {
            return Err(format!("tête d'intention : {} octets au lieu de {}", reste.len(), (Self::N * k + k) * 4));
        }
        let f: Vec<f32> = reste.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        Ok(TeteIntention { classes, w: f[..Self::N * k].to_vec(), b: f[Self::N * k..].to_vec() })
    }
}

#[derive(Clone)]
pub struct Aiguilleur {
    pub encodeur: Encodeur,
    pub classes: Vec<String>,
    w: Vec<f32>,
    b: Vec<f32>,
}

impl Aiguilleur {
    pub fn apprendre(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, affiner: bool) -> Self {
        Self::apprendre_avec_graine(enc, exemples, epoques, affiner, 7)
    }

    /// Comme `apprendre`, avec une graine pour l'ordre des exemples (pour un vote à plusieurs).
    pub fn apprendre_avec_graine(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, affiner: bool, graine: u64) -> Self {
        let mut classes: Vec<String> = exemples.iter().map(|(_, c)| c.clone()).collect();
        classes.sort();
        classes.dedup();
        let k = classes.len();
        let indice: HashMap<&str, usize> = classes.iter().enumerate().map(|(i, c)| (c.as_str(), i)).collect();
        let cibles: Vec<usize> = exemples.iter().map(|(_, c)| indice[c.as_str()]).collect();
        let mut ai = Aiguilleur { encodeur: enc.replie(), classes: classes.clone(), w: vec![0.0; k * Z], b: vec![0.0; k] };
        let mut a = Alea(graine | 1);
        let mut ordre: Vec<usize> = (0..exemples.len()).collect();
        let lr = 0.1;
        for _ in 0..epoques {
            a.melanger(&mut ordre);
            for &n in &ordre {
                let passe = ai.encodeur.passe(&exemples[n].0);
                let proba = ai.probabilites(&passe.z);
                let mut dz = vec![0.0; Z];
                for c in 0..k {
                    let g = proba[c] - if c == cibles[n] { 1.0 } else { 0.0 };
                    ai.b[c] -= lr * g;
                    for i in 0..Z {
                        dz[i] += ai.w[c * Z + i] * g;
                        ai.w[c * Z + i] -= lr * g * passe.z[i];
                    }
                }
                if affiner {
                    let (mut ga, mut gb) = (vec![0.0; Z * E], vec![0.0; Z]);
                    ai.encodeur.retro(&passe, &dz, &mut ga, &mut gb, lr);
                    ai.encodeur.a.iter_mut().zip(&ga).for_each(|(w, g)| *w -= 0.01 * g);
                    ai.encodeur.b.iter_mut().zip(&gb).for_each(|(w, g)| *w -= 0.01 * g);
                }
            }
        }
        ai
    }

    fn probabilites(&self, z: &[f32]) -> Vec<f32> {
        let k = self.classes.len();
        let s: Vec<f32> = (0..k).map(|c| self.b[c] + (0..Z).map(|i| self.w[c * Z + i] * z[i]).sum::<f32>()).collect();
        let max = s.iter().cloned().fold(f32::MIN, f32::max);
        let ex: Vec<f32> = s.iter().map(|x| (x - max).exp()).collect();
        let somme: f32 = ex.iter().sum();
        ex.into_iter().map(|x| x / somme).collect()
    }

    /// L'action choisie et sa probabilité.
    pub fn choisir(&self, demande: &str) -> (&str, f32) {
        let p = self.probabilites(&self.encodeur.encoder(demande));
        let i = (0..p.len()).max_by(|&i, &j| p[i].total_cmp(&p[j])).unwrap_or(0);
        (&self.classes[i], p[i])
    }

    /// Les `n` actions les plus probables, de la plus sûre à la moins sûre.
    pub fn classement(&self, demande: &str, n: usize) -> Vec<(String, f32)> {
        let p = self.probabilites(&self.encodeur.encoder(demande));
        let mut v: Vec<(String, f32)> = self.classes.iter().cloned().zip(p).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.truncate(n);
        v
    }

    /// Précision globale et, par action, (justes, total).
    pub fn precision(&self, exemples: &[(String, String)]) -> (f64, BTreeMap<String, (usize, usize)>) {
        let mut par_action: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        let mut justes = 0;
        let choix = crate::parallele::en_parallele(exemples, |(d, _)| self.choisir(d).0.to_string());
        for ((_, c), choisi) in exemples.iter().zip(choix) {
            let ok = &choisi == c;
            let e = par_action.entry(c.clone()).or_default();
            e.1 += 1;
            if ok {
                e.0 += 1;
                justes += 1;
            }
        }
        (justes as f64 / exemples.len().max(1) as f64, par_action)
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PAIG0".to_vec();
        let ecrire = |o: &mut Vec<u8>, v: &[f32]| {
            o.extend((v.len() as u32).to_le_bytes());
            v.iter().for_each(|x| o.extend(x.to_le_bytes()));
        };
        let classes = self.classes.join("\n");
        o.extend((classes.len() as u32).to_le_bytes());
        o.extend(classes.as_bytes());
        for v in [&self.encodeur.plongements, &self.encodeur.a, &self.encodeur.b, &self.w, &self.b] {
            ecrire(&mut o, v);
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        let mut pos = 5;
        if o.get(..5) != Some(b"PAIG0".as_slice()) {
            return Err("fichier d'aiguilleur inconnu".into());
        }
        let lire_u32 = |pos: &mut usize| -> Result<usize, String> {
            let b = o.get(*pos..*pos + 4).ok_or("fichier tronqué")?;
            *pos += 4;
            Ok(u32::from_le_bytes(b.try_into().unwrap()) as usize)
        };
        let n = lire_u32(&mut pos)?;
        let classes = String::from_utf8(o.get(pos..pos + n).ok_or("fichier tronqué")?.to_vec()).map_err(|e| e.to_string())?;
        pos += n;
        let mut vecteurs = Vec::new();
        for _ in 0..5 {
            let n = lire_u32(&mut pos)?;
            let octets = o.get(pos..pos + 4 * n).ok_or("fichier tronqué")?;
            vecteurs.push(octets.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<f32>>());
            pos += 4 * n;
        }
        let [plongements, a, b, w, bc]: [Vec<f32>; 5] = vecteurs.try_into().unwrap();
        if plongements.len() != H * E || a.len() != Z * E || b.len() != Z {
            return Err("dimensions inattendues".into());
        }
        Ok(Aiguilleur { encodeur: Encodeur { plongements, a, b, cases: H }, classes: classes.split('\n').map(String::from).collect(), w, b: bc })
    }
}

/// Ce qui classe une demande parmi les actions : un aiguilleur seul ou un vote.
pub trait Classeur {
    /// Les `n` actions les plus probables, de la plus sûre à la moins sûre.
    fn classement(&self, demande: &str, n: usize) -> Vec<(String, f32)>;
    /// La famille la plus probable (premier étage) et sa probabilité, si le classeur en a.
    fn famille(&self, _demande: &str) -> Option<(String, f32)> {
        None
    }
    /// La confiance prudente du premier choix `action` (vote prudent), si le classeur en a une.
    fn prudence(&self, _demande: &str, _action: &str) -> Option<f32> {
        None
    }
}

impl Classeur for Aiguilleur {
    fn classement(&self, demande: &str, n: usize) -> Vec<(String, f32)> {
        Aiguilleur::classement(self, demande, n)
    }
}

fn softmax(s: &mut [f32]) {
    let max = s.iter().cloned().fold(f32::MIN, f32::max);
    s.iter_mut().for_each(|x| *x = (*x - max).exp());
    let somme: f32 = s.iter().sum();
    s.iter_mut().for_each(|x| *x /= somme);
}

/// Famille d'une action pour l'apprentissage : celle de `taches/NN-famille.txt`.
fn famille_apprise(action: &str) -> String {
    match crate::jeu::famille_de(action) {
        "" => "autre".into(),
        f => f.into(),
    }
}

/// Part des traits cachés à chaque exemple pendant l'apprentissage de l'aiguilleur à deux
/// étages. Essayé le 23/11 avec 93 tâches (vote de 4, graine 7) : 0 → 96,9 % au banc,
/// 0,05 → 97,5, 0,1 → 98,0, 0,15 → 98,2, 0,2 → 97,8, 0,35 → 95,8 ; 0,1 et 0,15 font jeu
/// égal sur 3 graines, 0,1 garde plus de commandes exécutées.
const ABANDON: f32 = 0.1;

/// Les réglages d'apprentissage de l'aiguilleur à deux étages.
#[derive(Clone, Copy, Debug)]
pub struct Reglage {
    /// Part des traits (mots, trigrammes) cachés un à un à chaque passage.
    pub abandon_traits: f32,
    /// Part des mots entiers (le mot et tous ses trigrammes) cachés à chaque passage.
    pub abandon_mots: f32,
    /// Partie « large » du premier étage : 2^bits poids (trait, tâche) hachés, 0 = aucune.
    pub large_bits: u32,
    /// Pas d'apprentissage de la partie large.
    pub pas_large: f32,
    /// Traits de la partie large (somme de bits) : 1 = ceux de l'encodeur (mots, trigrammes),
    /// 2 = racines (5 premières lettres des mots longs), 4 = paires de mots voisins.
    pub traits_large: u8,
    /// Graine mélangée (sinon g et g + 1 donnent le même hasard, `Alea(g | 1)`).
    pub graine_melangee: bool,
}

impl Default for Reglage {
    /// Les réglages d'avant le 23/11 (aiguilleur de la session apprentissage).
    fn default() -> Self {
        Reglage { abandon_traits: ABANDON, abandon_mots: 0.0, large_bits: 0, pas_large: 0.1, traits_large: 1, graine_melangee: false }
    }
}

impl Reglage {
    /// Les réglages retenus le 23/11 (session aiguilleur) : partie large de 2^18 poids sur les
    /// racines et paires de mots, graine mélangée. Banc général sur 10 graines, vote de 4 :
    /// 98,94 % → 99,14 % (8 membres : 99,19 %, aucune faute au-dessus de 0,8), 0 exécution à tort.
    pub fn recommande() -> Self {
        Reglage { large_bits: 18, traits_large: 6, graine_melangee: true, ..Reglage::default() }
    }

    /// Lit « mots=0.2,traits=0.1,large=18,pas=0.1,melange » (clés absentes : valeurs par défaut).
    pub fn lire(texte: &str) -> Result<Self, String> {
        let mut r = Reglage::default();
        for morceau in texte.split(',').map(str::trim).filter(|m| !m.is_empty()) {
            let (cle, valeur) = morceau.split_once('=').unwrap_or((morceau, ""));
            let nombre = || valeur.parse::<f32>().map_err(|_| format!("nombre attendu : {morceau}"));
            match cle {
                "mots" => r.abandon_mots = nombre()?,
                "traits" => r.abandon_traits = nombre()?,
                "large" => r.large_bits = nombre()? as u32,
                "pas" => r.pas_large = nombre()?,
                "tl" => r.traits_large = nombre()? as u8,
                "melange" => r.graine_melangee = true,
                autre => return Err(format!("réglage inconnu : {autre}")),
            }
        }
        Ok(r)
    }
}

/// Le facteur des traits dans la partie large (comme dans l'encodeur : 1 / √ somme des poids).
fn echelle(traits: &[(u64, f32)]) -> f32 {
    1.0 / traits.iter().map(|t| t.1).sum::<f32>().max(1.0).sqrt()
}

/// Les traits de la partie large d'une demande (voir `Reglage::traits_large`), hachés sur 64 bits.
pub fn traits_large(texte: &str, mode: u8) -> Vec<(u64, f32)> {
    if mode & 1 != 0 { traits_large_avec(texte, mode, &traits_ponderes(texte)) } else { traits_large_avec(texte, mode, &[]) }
}

/// Comme `traits_large`, avec les traits pondérés de la demande déjà calculés.
fn traits_large_avec(texte: &str, mode: u8, ponderes: &[(usize, f32)]) -> Vec<(u64, f32)> {
    let empreinte = |s: &str| s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    let mut t: Vec<(u64, f32)> = Vec::new();
    if mode & 1 != 0 {
        t.extend(ponderes.iter().map(|&(f, p)| (f as u64, p)));
    }
    if mode & 6 != 0 {
        let propre: String = texte.to_lowercase().chars().map(|c| if c.is_ascii_digit() { '0' } else { sans_accent(c) }).collect();
        let mots: Vec<&str> = propre.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
        if mode & 2 != 0 {
            for m in &mots {
                if m.chars().count() > 5 {
                    t.push((empreinte(&format!("r:{}", m.chars().take(5).collect::<String>())), 1.0));
                }
            }
        }
        if mode & 4 != 0 {
            for p in mots.windows(2) {
                t.push((empreinte(&format!("p:{} {}", p[0], p[1])), 1.0));
            }
        }
    }
    t
}

/// La case d'un poids (trait, tâche) dans la partie large.
fn case_large(f: u64, c: usize, masque: usize) -> usize {
    let h = f.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (c as u64 + 1).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    ((h ^ (h >> 29)) as usize) & masque
}

/// L'aiguilleur à deux étages : d'abord la famille de la demande (« ecrire », « page »,
/// « reglages »…), puis la tâche dans cette famille. P(tâche) = P(famille) × P(tâche |
/// famille) : le classement reste une liste de tâches avec leur probabilité, comme pour
/// l'aiguilleur à un étage.
///
/// Premier étage : une couche softmax sur toutes les tâches, dont on additionne les
/// probabilités par famille (essayé le 23/11 : une couche softmax directe sur les familles
/// perd 3 points, car une famille réunit des demandes très différentes, « imprimer » et
/// « appeler »). Second étage : une couche par famille, apprise seulement entre les tâches
/// de la famille, qui se spécialise sur leurs différences. Les deux couches partagent
/// l'encodeur JEPA, affiné par les deux pertes.
///
/// Partie large (facultative) : au premier étage s'ajoute, pour chaque tâche, la somme de
/// poids appris directement sur les traits de la demande (régression logistique sur traits
/// hachés). Elle retient les mots rares qui désignent une tâche, que les 64 nombres de sens
/// diluent quand les tâches sont nombreuses.
#[derive(Clone)]
pub struct DeuxEtages {
    pub encodeur: Encodeur,
    pub familles: Vec<String>,
    pub classes: Vec<String>,
    /// Famille de chaque tâche (indice dans `familles`).
    famille: Vec<usize>,
    /// Tâches de chaque famille (indices dans `classes`).
    membres: Vec<Vec<usize>>,
    /// Premier étage : une sortie par tâche, additionnées par famille.
    wf: Vec<f32>,
    bf: Vec<f32>,
    /// Second étage : une sortie par tâche, softmax dans la famille seulement.
    w: Vec<f32>,
    b: Vec<f32>,
    /// Partie large du premier étage (vide : aucune), taille puissance de deux.
    large: Vec<f32>,
    /// Ses traits (`Reglage::traits_large`).
    mode_large: u8,
    /// Sens externe (facultatif) : un encodeur pré-entraîné gelé (`preentrainement::EncodeurSens`),
    /// partagé par les membres, dont le sens normalisé s'ajoute aux 64 nombres affinés.
    sens: Option<SourceSens>,
    /// Sa taille (0 : aucun) et ses poids aux deux étages (une ligne par tâche).
    zx: usize,
    wfx: Vec<f32>,
    wx: Vec<f32>,
    /// Empreinte de l'encodeur de sens avec lequel il a appris (vérifiée au chargement).
    empreinte_sens: u64,
    /// Copie transposée des couches (une ligne par nombre d'entrée, une colonne par tâche) pour
    /// le calcul rapide, faite par `Vote::de` une fois les poids définitifs (appris ou lus).
    /// `None` pendant l'apprentissage : les poids changent encore.
    transposees: Option<std::sync::Arc<Transposees>>,
}

/// Les couches d'un aiguilleur à deux étages, transposées : `wf[i * k + c]` = poids (tâche c,
/// entrée i). Les sommes d'une tâche gardent leur ordre (i croissant) mais les tâches avancent
/// ensemble, ce que le processeur fait 4 ou 8 à la fois.
struct Transposees {
    wf: Vec<f32>,
    w: Vec<f32>,
    wfx: Vec<f32>,
    wx: Vec<f32>,
}

fn transposer(w: &[f32], k: usize, n: usize) -> Vec<f32> {
    let mut t = vec![0.0; w.len()];
    for c in 0..k {
        for i in 0..n {
            t[i * k + c] = w[c * n + i];
        }
    }
    t
}

/// Σ_i t[i, c] · x[i] pour chaque tâche c (i croissant, départ à −0 comme `Iterator::sum`) :
/// pour chaque tâche, les mêmes additions dans le même ordre que `sommes_lignes`.
fn sommes_transposees(t: &[f32], x: &[f32], k: usize) -> Vec<f32> {
    // Par paquets de 32 tâches : leurs sommes restent dans les registres pendant toute la
    // traversée des entrées (au lieu d'aller et venir en mémoire à chaque entrée).
    const PAQUET: usize = 32;
    let mut acc = vec![-0.0f32; k];
    for debut in (0..k).step_by(PAQUET) {
        let fin = (debut + PAQUET).min(k);
        let mut a = [-0.0f32; PAQUET];
        if fin - debut == PAQUET {
            for (ligne, &xi) in t.chunks_exact(k).zip(x) {
                let seg: &[f32; PAQUET] = ligne[debut..fin].try_into().unwrap();
                for j in 0..PAQUET {
                    a[j] += seg[j] * xi;
                }
            }
        } else {
            for (ligne, &xi) in t.chunks_exact(k).zip(x) {
                for (aj, &w) in a.iter_mut().zip(&ligne[debut..fin]) {
                    *aj += w * xi;
                }
            }
        }
        acc[debut..fin].copy_from_slice(&a[..fin - debut]);
    }
    acc
}

/// L'encodeur de sens partagé par tous les aiguilleurs (PAIG4) et son empreinte.
static SENS_PARTAGE: std::sync::OnceLock<(std::sync::Arc<crate::preentrainement::EncodeurSens>, u64)> = std::sync::OnceLock::new();

/// L'encodeur de sens déjà installé (par Ricuicui ou un banc), s'il y en a un.
pub fn sens_installe() -> Option<std::sync::Arc<crate::preentrainement::EncodeurSens>> {
    SENS_PARTAGE.get().map(|(e, _)| e.clone())
}

/// Empreinte d'un encodeur de sens (FNV-1a sur ses poids).
/// Vitesse (09/12) : pour l'encodeur installé, l'empreinte calculée à l'installation (il ne change
/// plus) ; la recalculer sérialisait tous ses poids à chaque contrôle de sécurité.
pub fn empreinte_sens(e: &crate::preentrainement::EncodeurSens) -> u64 {
    if let Some((_, h)) = SENS_PARTAGE.get().filter(|(p, _)| std::ptr::eq(&**p, e)) {
        return *h;
    }
    e.en_octets().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Installe l'encodeur de sens pré-entraîné (`poids-preentraines/leger/encodeur.bin`, chiffré ou
/// non) avant de charger un aiguilleur PAIG4 : il est lu une fois et partagé par tous les membres.
/// Un second appel avec d'autres poids est refusé.
pub fn installer_sens(octets: &[u8]) -> Result<std::sync::Arc<crate::preentrainement::EncodeurSens>, String> {
    // La signature du fichier reçu (taille, début et fin) : un second appel avec un autre
    // fichier est refusé au lieu de rendre en silence l'encodeur déjà installé.
    static SIGNATURE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let bout = 4096.min(octets.len());
    let signature = [&(octets.len() as u64).to_le_bytes()[..], &octets[..bout], &octets[octets.len() - bout..]]
        .iter()
        .flat_map(|p| p.iter())
        .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    if let Some((e, _)) = SENS_PARTAGE.get() {
        return if SIGNATURE.get() == Some(&signature) { Ok(e.clone()) } else { Err("un autre encodeur de sens est déjà installé".into()) };
    }
    let e = std::sync::Arc::new(crate::preentrainement::EncodeurSens::depuis_octets(octets)?);
    let empreinte = empreinte_sens(&e);
    let installe = SENS_PARTAGE.get_or_init(|| (e, empreinte)).0.clone();
    let _ = SIGNATURE.set(signature);
    if SIGNATURE.get() != Some(&signature) {
        return Err("un autre encodeur de sens est déjà installé".into());
    }
    Ok(installe)
}

/// Norme donnée au sens externe (256 nombres de l'encodeur pré-entraîné) : du même ordre que
/// les 64 nombres `tanh` de l'encodeur affiné.
const NORME_SENS: f32 = 4.0;

/// Le sens externe d'une demande, normalisé.
fn sens_externe(e: &crate::preentrainement::EncodeurSens, demande: &str) -> Vec<f32> {
    normaliser_sens(e.encoder(demande))
}

/// La norme du sens externe ; `PIOUPIOU_NORME_SENS` la change pour les essais du banc (lue une fois).
fn norme_sens() -> f32 {
    static N: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("PIOUPIOU_NORME_SENS").ok().and_then(|v| v.parse().ok()).unwrap_or(NORME_SENS))
}

fn normaliser_sens(mut z: Vec<f32>) -> Vec<f32> {
    let n = z.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    let cible = norme_sens();
    z.iter_mut().for_each(|x| *x *= cible / n);
    z
}

/// D'où vient le sens externe : l'encodeur pré-entraîné léger (enregistrable, PAIG4), ou une table
/// phrase → sens calculée à part (banc : encodeur contextuel `ia-generative`, trop gros pour l'appli).
#[derive(Clone)]
pub enum SourceSens {
    Encodeur(std::sync::Arc<crate::preentrainement::EncodeurSens>),
    /// Les sens déjà calculés et leur taille ; une phrase absente a un sens nul.
    Table(std::sync::Arc<HashMap<String, Vec<f32>>>, usize),
}

impl SourceSens {
    fn taille(&self) -> usize {
        match self {
            SourceSens::Encodeur(e) => e.dims.z,
            SourceSens::Table(_, z) => *z,
        }
    }
    fn vecteur(&self, demande: &str) -> Vec<f32> {
        match self {
            SourceSens::Encodeur(e) => sens_externe(e, demande),
            SourceSens::Table(t, z) => t.get(demande).map_or_else(|| vec![0.0; *z], |v| normaliser_sens(v.clone())),
        }
    }
}

fn produit(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Lignes traitées ensemble par `sommes_lignes`.
const BLOC: usize = 8;

/// Pour chaque ligne `c` de `lignes`, le produit de la ligne `c` de `w` (lignes de longueur
/// `x.len()`) par `x` : Σ w[c, i] · x[i], i croissant, en partant de −0 comme `Iterator::sum`.
/// Huit lignes avancent ensemble (huit chaînes d'additions indépendantes au lieu d'une) :
/// chaque somme garde ses additions dans le même ordre, donc le même nombre au bit près.
fn sommes_lignes(w: &[f32], x: &[f32], lignes: impl ExactSizeIterator<Item = usize>) -> Vec<f32> {
    let n = x.len();
    let lignes: Vec<usize> = lignes.collect();
    let mut r = Vec::with_capacity(lignes.len());
    for bloc in lignes.chunks(BLOC) {
        let mut acc = [-0.0f32; BLOC];
        let mut rangs: [&[f32]; BLOC] = [&[]; BLOC];
        for (j, &c) in bloc.iter().enumerate() {
            rangs[j] = &w[c * n..(c + 1) * n];
        }
        if bloc.len() == BLOC {
            for (i, &xi) in x.iter().enumerate() {
                for j in 0..BLOC {
                    acc[j] += rangs[j][i] * xi;
                }
            }
        } else {
            for (i, &xi) in x.iter().enumerate() {
                for j in 0..bloc.len() {
                    acc[j] += rangs[j][i] * xi;
                }
            }
        }
        r.extend_from_slice(&acc[..bloc.len()]);
    }
    r
}

impl DeuxEtages {
    pub fn apprendre(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, graine: u64) -> Self {
        Self::apprendre_avec(enc, exemples, epoques, graine, famille_apprise)
    }

    /// Comme `apprendre`, avec la fonction qui donne la famille de chaque tâche.
    pub fn apprendre_avec(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, graine: u64, famille_de: impl Fn(&str) -> String) -> Self {
        Self::apprendre_regle(enc, exemples, epoques, graine, famille_de, Reglage::default())
    }

    /// Comme `apprendre_avec`, avec des réglages.
    pub fn apprendre_regle(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, graine: u64, famille_de: impl Fn(&str) -> String, r: Reglage) -> Self {
        Self::apprendre_sens(enc, exemples, epoques, graine, famille_de, r, None)
    }

    /// Comme `apprendre_regle`, avec un sens externe gelé et ses vecteurs déjà calculés pour
    /// chaque exemple (dans l'ordre de `exemples`).
    pub fn apprendre_sens(
        enc: &Encodeur, exemples: &[(String, String)], epoques: usize, graine: u64, famille_de: impl Fn(&str) -> String, r: Reglage,
        sens: Option<(&SourceSens, &[Vec<f32>])>,
    ) -> Self {
        let mut classes: Vec<String> = exemples.iter().map(|(_, c)| c.clone()).collect();
        classes.sort();
        classes.dedup();
        let noms: Vec<String> = classes.iter().map(|c| famille_de(c)).collect();
        let mut familles = noms.clone();
        familles.sort();
        familles.dedup();
        let famille: Vec<usize> = noms.iter().map(|f| familles.binary_search(f).unwrap()).collect();
        let mut ai = DeuxEtages::vide(enc.replie(), familles, classes, famille);
        if r.large_bits > 0 {
            ai.large = vec![0.0; 1 << r.large_bits];
            ai.mode_large = r.traits_large;
        }
        let externes: &[Vec<f32>] = match sens {
            Some((src, v)) => {
                ai.sens = Some(src.clone());
                if let SourceSens::Encodeur(e) = src {
                    ai.empreinte_sens = SENS_PARTAGE.get().filter(|(p, _)| std::sync::Arc::ptr_eq(p, e)).map_or_else(|| empreinte_sens(e), |(_, h)| *h);
                }
                ai.zx = src.taille();
                ai.wfx = vec![0.0; ai.classes.len() * ai.zx];
                ai.wx = vec![0.0; ai.classes.len() * ai.zx];
                v
            }
            None => &[],
        };
        let zx = ai.zx;
        let larges: Vec<Vec<(u64, f32)>> = if ai.large.is_empty() { Vec::new() } else { exemples.iter().map(|(d, _)| traits_large(d, ai.mode_large)).collect() };
        let masque = ai.large.len().wrapping_sub(1);
        let indice: HashMap<&str, usize> = ai.classes.iter().enumerate().map(|(i, c)| (c.as_str(), i)).collect();
        let cibles: Vec<usize> = exemples.iter().map(|(_, c)| indice[c.as_str()]).collect();
        let (k, lr) = (ai.classes.len(), 0.1);
        let mut a = Alea(if r.graine_melangee { graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1 } else { graine | 1 });
        let groupes: Vec<Vec<Vec<(usize, f32)>>> = exemples.iter().map(|(d, _)| traits_groupes(d)).collect();
        let mut ordre: Vec<usize> = (0..exemples.len()).collect();
        for _ in 0..epoques {
            a.melanger(&mut ordre);
            for &n in &ordre {
                // Abandon : une part des mots, puis des traits, est cachée à chaque passage,
                // pour que la décision s'appuie sur plusieurs indices (tournures jamais vues).
                let tous = || groupes[n].iter().flatten().copied().collect::<Vec<_>>();
                let mut traits: Vec<(usize, f32)> = if r.abandon_mots > 0.0 && groupes[n].len() > 1 {
                    groupes[n].iter().filter(|_| a.suivant() as f32 / u64::MAX as f32 >= r.abandon_mots).flatten().copied().collect()
                } else {
                    tous()
                };
                if r.abandon_traits > 0.0 && traits.len() > 2 {
                    traits.retain(|_| a.suivant() as f32 / u64::MAX as f32 >= r.abandon_traits);
                }
                if traits.is_empty() {
                    traits = tous();
                }
                let passe = ai.encodeur.passe_traits(traits);
                let mut large: Vec<(u64, f32)> = larges.get(n).cloned().unwrap_or_default();
                if r.abandon_traits > 0.0 && large.len() > 2 {
                    large.retain(|_| a.suivant() as f32 / u64::MAX as f32 >= r.abandon_traits);
                }
                let z = &passe.z;
                let (cible, fc) = (cibles[n], ai.famille[cibles[n]]);
                let mut dz = vec![0.0; Z];
                // Premier étage : toutes les tâches (la famille en est la somme).
                let ext: &[f32] = externes.get(n).map_or(&[], |v| v.as_slice());
                let mut p1 = ai.scores_premier(&passe, &large, ext);
                softmax(&mut p1);
                let s = echelle(&large);
                for c in 0..k {
                    let g = p1[c] - if c == cible { 1.0 } else { 0.0 };
                    ai.bf[c] -= lr * g;
                    for (w, x) in ai.wfx[c * zx..(c + 1) * zx].iter_mut().zip(ext) {
                        *w -= lr * g * x;
                    }
                    for i in 0..Z {
                        dz[i] += ai.wf[c * Z + i] * g;
                        ai.wf[c * Z + i] -= lr * g * z[i];
                    }
                    // Partie large : seulement les tâches qui comptent (gradient non négligeable).
                    if !ai.large.is_empty() && g.abs() > 1e-4 {
                        for &(f, poids) in &large {
                            ai.large[case_large(f, c, masque)] -= r.pas_large * g * poids * s;
                        }
                    }
                }
                // Second étage : la tâche, parmi celles de sa famille.
                let membres = &ai.membres[fc];
                let mut q: Vec<f32> = membres.iter().map(|&c| ai.b[c] + (0..Z).map(|i| ai.w[c * Z + i] * z[i]).sum::<f32>() + produit(&ai.wx[c * zx..(c + 1) * zx], ext)).collect();
                softmax(&mut q);
                for (k, &c) in membres.iter().enumerate() {
                    let g = q[k] - if c == cible { 1.0 } else { 0.0 };
                    ai.b[c] -= lr * g;
                    for (w, x) in ai.wx[c * zx..(c + 1) * zx].iter_mut().zip(ext) {
                        *w -= lr * g * x;
                    }
                    for i in 0..Z {
                        dz[i] += ai.w[c * Z + i] * g;
                        ai.w[c * Z + i] -= lr * g * z[i];
                    }
                }
                let (mut ga, mut gb) = (vec![0.0; Z * E], vec![0.0; Z]);
                ai.encodeur.retro(&passe, &dz, &mut ga, &mut gb, lr);
                ai.encodeur.a.iter_mut().zip(&ga).for_each(|(w, g)| *w -= 0.01 * g);
                ai.encodeur.b.iter_mut().zip(&gb).for_each(|(w, g)| *w -= 0.01 * g);
            }
        }
        ai
    }

    fn vide(encodeur: Encodeur, familles: Vec<String>, classes: Vec<String>, famille: Vec<usize>) -> Self {
        let (nf, k) = (familles.len(), classes.len());
        let membres = (0..nf).map(|f| (0..k).filter(|&c| famille[c] == f).collect()).collect();
        DeuxEtages { encodeur, familles, classes, famille, membres, wf: vec![0.0; k * Z], bf: vec![0.0; k], w: vec![0.0; k * Z], b: vec![0.0; k], large: Vec::new(), mode_large: 0, sens: None, zx: 0, wfx: Vec::new(), wx: Vec::new(), empreinte_sens: 0, transposees: None }
    }

    /// Prépare le calcul rapide (copie transposée des couches). Seulement quand les poids ne
    /// changent plus : `Vote::de` l'appelle.
    fn preparer_calcul(&mut self) {
        let (k, zx) = (self.classes.len(), self.zx);
        self.transposees = Some(std::sync::Arc::new(Transposees {
            wf: transposer(&self.wf, k, Z),
            w: transposer(&self.w, k, Z),
            wfx: if zx > 0 { transposer(&self.wfx, k, zx) } else { Vec::new() },
            wx: if zx > 0 { transposer(&self.wx, k, zx) } else { Vec::new() },
        }));
    }

    /// Scores (avant softmax) du premier étage : couche sur le sens + partie large.
    fn scores_premier(&self, passe: &Passe, large: &[(u64, f32)], ext: &[f32]) -> Vec<f32> {
        let z = &passe.z;
        let (k, zx) = (self.classes.len(), self.zx);
        // Mêmes nombres que les sommes tâche par tâche (`sommes_lignes`) : bf + Σ wf·z, puis
        // + Σ wfx·ext, puis + s · Σ poids·large, chaque somme dans l'ordre d'origine.
        let t = self.transposees.as_deref();
        let sz = t.map_or_else(|| sommes_lignes(&self.wf, &z[..Z], 0..k), |t| sommes_transposees(&t.wf, &z[..Z], k));
        let mut p1: Vec<f32> = sz.into_iter().enumerate().map(|(c, x)| self.bf[c] + x).collect();
        if !ext.is_empty() {
            debug_assert_eq!(ext.len(), zx);
            let se = t.map_or_else(|| sommes_lignes(&self.wfx, ext, 0..k), |t| sommes_transposees(&t.wfx, ext, k));
            p1.iter_mut().zip(se).for_each(|(x, e)| *x += e);
        }
        if !self.large.is_empty() {
            let (s, masque) = (echelle(large), self.large.len() - 1);
            for debut in (0..k).step_by(BLOC) {
                let fin = (debut + BLOC).min(k);
                let mut acc = [-0.0f32; BLOC];
                for &(f, poids) in large {
                    for c in debut..fin {
                        acc[c - debut] += poids * self.large[case_large(f, c, masque)];
                    }
                }
                for c in debut..fin {
                    p1[c] += s * acc[c - debut];
                }
            }
        }
        p1
    }

    /// Probabilités des familles et des tâches (P(famille) × P(tâche | famille)).
    fn probabilites(&self, demande: &str) -> (Vec<f32>, Vec<f32>) {
        let traits = traits_ponderes(demande);
        let large = if self.large.is_empty() { Vec::new() } else { traits_large_avec(demande, self.mode_large, &traits) };
        let ext = self.sens.as_ref().map(|e| e.vecteur(demande)).unwrap_or_default();
        self.probabilites_avec(&traits, &large, &ext)
    }

    /// Comme `probabilites`, avec les traits pondérés et les traits larges (vides sans partie
    /// large) déjà calculés : le vote les calcule une fois pour tous ses membres.
    fn probabilites_avec(&self, traits: &[(usize, f32)], large: &[(u64, f32)], ext: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let passe = self.encodeur.passe_traits(traits.to_vec());
        let (z, k) = (&passe.z, self.classes.len());
        let mut p1 = self.scores_premier(&passe, large, ext);
        softmax(&mut p1);
        let mut pf = vec![0.0; self.familles.len()];
        (0..k).for_each(|c| pf[self.famille[c]] += p1[c]);
        let mut p = vec![0.0; k];
        // Second étage : b + Σ w·z + (Σ wx·ext ou 0) pour chaque tâche (chaque somme ne dépend
        // que de sa tâche : calculées toutes ensemble, puis lues famille par famille).
        let (sw, sx) = match self.transposees.as_deref() {
            Some(t) => (sommes_transposees(&t.w, &z[..Z], k), if ext.is_empty() { Vec::new() } else { sommes_transposees(&t.wx, ext, k) }),
            None => (sommes_lignes(&self.w, &z[..Z], 0..k), if ext.is_empty() { Vec::new() } else { sommes_lignes(&self.wx, ext, 0..k) }),
        };
        for (f, membres) in self.membres.iter().enumerate() {
            let mut q: Vec<f32> = membres.iter().map(|&c| self.b[c] + sw[c] + if ext.is_empty() { 0.0 } else { sx[c] }).collect();
            softmax(&mut q);
            for (k, &c) in membres.iter().enumerate() {
                p[c] = pf[f] * q[k];
            }
        }
        (pf, p)
    }

    /// Toutes les tâches avec leur probabilité, dans l'ordre de `classes`.
    pub fn toutes(&self, demande: &str) -> Vec<f32> {
        self.probabilites(demande).1
    }

    /// Toutes les familles avec leur probabilité, dans l'ordre de `familles`.
    pub fn toutes_familles(&self, demande: &str) -> Vec<f32> {
        self.probabilites(demande).0
    }

    /// Format PAIG2 (sans partie large, lu par les anciennes versions), PAIG3 (avec) ou PAIG4
    /// (avec sens externe : PAIG3 + empreinte de l'encodeur de sens + ses poids aux deux étages ;
    /// l'encodeur lui-même n'y est pas, voir `installer_sens`).
    pub fn en_octets(&self) -> Vec<u8> {
        assert!(!matches!(self.sens, Some(SourceSens::Table(..))), "sens tiré d'une table : pas enregistrable");
        let mut o = if self.zx > 0 {
            [b"PAIG4".as_slice(), &[self.mode_large], &self.empreinte_sens.to_le_bytes()].concat()
        } else if self.large.is_empty() {
            b"PAIG2".to_vec()
        } else {
            [b"PAIG3".as_slice(), &[self.mode_large]].concat()
        };
        let texte = |o: &mut Vec<u8>, t: &str| {
            o.extend((t.len() as u32).to_le_bytes());
            o.extend(t.as_bytes());
        };
        texte(&mut o, &self.familles.join("\n"));
        texte(&mut o, &self.classes.join("\n"));
        self.famille.iter().for_each(|&f| o.extend((f as u32).to_le_bytes()));
        let mut vecteurs = vec![&self.encodeur.plongements, &self.encodeur.a, &self.encodeur.b, &self.wf, &self.bf, &self.w, &self.b];
        if !self.large.is_empty() || self.zx > 0 {
            vecteurs.push(&self.large);
        }
        if self.zx > 0 {
            vecteurs.push(&self.wfx);
            vecteurs.push(&self.wx);
        }
        // Les poids en f16 (moitié moins de place, 24/11) : le bit de poids fort de la longueur
        // le signale. Les fichiers en f32 (sans ce bit) se relisent toujours.
        for v in vecteurs {
            o.extend((v.len() as u32 | F16).to_le_bytes());
            v.iter().for_each(|&x| o.extend(crate::preentrainement::vers_f16(x).to_le_bytes()));
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        let (avec_large, avec_sens) = match o.get(..5) {
            Some(b"PAIG2") => (false, false),
            Some(b"PAIG3") => (true, false),
            Some(b"PAIG4") => (true, true),
            _ => return Err("fichier d'aiguilleur à deux étages inconnu".into()),
        };
        let mode_large = if avec_large { *o.get(5).ok_or("fichier tronqué")? } else { 0 };
        let mut p = if avec_large { 6 } else { 5 };
        let mut empreinte = 0u64;
        if avec_sens {
            empreinte = u64::from_le_bytes(o.get(6..14).ok_or("fichier tronqué")?.try_into().unwrap());
            p = 14;
        }
        let lire = |p: &mut usize| -> Result<usize, String> {
            let b = o.get(*p..*p + 4).ok_or("fichier tronqué")?;
            *p += 4;
            Ok(u32::from_le_bytes(b.try_into().unwrap()) as usize)
        };
        let lire_texte = |p: &mut usize| -> Result<Vec<String>, String> {
            let n = lire(p)?;
            let t = String::from_utf8(o.get(*p..*p + n).ok_or("fichier tronqué")?.to_vec()).map_err(|e| e.to_string())?;
            *p += n;
            Ok(t.split('\n').map(String::from).collect())
        };
        let familles = lire_texte(&mut p)?;
        let classes = lire_texte(&mut p)?;
        let famille: Vec<usize> = (0..classes.len()).map(|_| lire(&mut p)).collect::<Result<_, _>>()?;
        if famille.iter().any(|&f| f >= familles.len()) {
            return Err("famille hors limites".into());
        }
        let mut vecteurs = Vec::new();
        for _ in 0..(if avec_sens { 10 } else if avec_large { 8 } else { 7 }) {
            let n = lire(&mut p)?;
            if n as u32 & F16 != 0 {
                let n = (n as u32 & !F16) as usize;
                let octets = o.get(p..p + 2 * n).ok_or("fichier tronqué")?;
                vecteurs.push(octets.chunks_exact(2).map(|c| crate::preentrainement::depuis_f16(u16::from_le_bytes([c[0], c[1]]))).collect::<Vec<f32>>());
                p += 2 * n;
            } else {
                let octets = o.get(p..p + 4 * n).ok_or("fichier tronqué")?;
                vecteurs.push(octets.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<f32>>());
                p += 4 * n;
            }
        }
        let (wx, wfx) = if avec_sens { (vecteurs.pop().unwrap(), vecteurs.pop().unwrap()) } else { (Vec::new(), Vec::new()) };
        let large = if avec_large { vecteurs.pop().unwrap() } else { Vec::new() };
        let [plongements, a, b, wf, bf, w, bc]: [Vec<f32>; 7] = vecteurs.try_into().unwrap();
        let k = classes.len();
        if plongements.len() != H * E || a.len() != Z * E || b.len() != Z || wf.len() != k * Z || bf.len() != k || w.len() != k * Z || bc.len() != k {
            return Err("dimensions inattendues".into());
        }
        if !large.is_empty() && !large.len().is_power_of_two() {
            return Err("partie large : taille inattendue".into());
        }
        let mut ai = DeuxEtages::vide(Encodeur { plongements, a, b, cases: H }, familles, classes, famille);
        (ai.wf, ai.bf, ai.w, ai.b, ai.large, ai.mode_large) = (wf, bf, w, bc, large, mode_large);
        if avec_sens {
            // Personne ne l'a installé (bancs, essayer, perf…) : l'encodeur du dépôt, s'il est là.
            // Ricuicui installe le sien avant (src/commandes.rs).
            if SENS_PARTAGE.get().is_none()
                && let Some(o) = crate::figes::sens_du_depot()
            {
                let _ = installer_sens(&o);
            }
            let (e, h) = SENS_PARTAGE.get().ok_or("cet aiguilleur a besoin de l'encodeur de sens : appeler modele::installer_sens d'abord")?;
            if *h != empreinte {
                return Err("encodeur de sens différent de celui de l'apprentissage".into());
            }
            if wfx.len() != k * e.dims.z || wx.len() != k * e.dims.z {
                return Err("sens externe : dimensions inattendues".into());
            }
            (ai.sens, ai.zx, ai.wfx, ai.wx, ai.empreinte_sens) = (Some(SourceSens::Encodeur(e.clone())), e.dims.z, wfx, wx, empreinte);
        }
        Ok(ai)
    }
}

fn trier(mut v: Vec<(String, f32)>, n: usize) -> Vec<(String, f32)> {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(n);
    v
}

impl Classeur for DeuxEtages {
    fn classement(&self, demande: &str, n: usize) -> Vec<(String, f32)> {
        trier(self.classes.iter().cloned().zip(self.toutes(demande)).collect(), n)
    }
    fn famille(&self, demande: &str) -> Option<(String, f32)> {
        trier(self.familles.iter().cloned().zip(self.toutes_familles(demande)).collect(), 1).pop()
    }
}

/// Un membre du vote : un aiguilleur à un étage (anciens poids) ou à deux étages.
#[derive(Clone)]
pub enum Membre {
    UnEtage(Aiguilleur),
    DeuxEtages(DeuxEtages),
}

impl Membre {
    fn classes(&self) -> &[String] {
        match self {
            Membre::UnEtage(a) => &a.classes,
            Membre::DeuxEtages(a) => &a.classes,
        }
    }
    #[cfg(test)]
    fn toutes(&self, demande: &str) -> Vec<f32> {
        match self {
            Membre::UnEtage(a) => a.probabilites(&a.encodeur.encoder(demande)),
            Membre::DeuxEtages(a) => a.toutes(demande),
        }
    }
    /// Comme `toutes`, avec les traits pondérés de la demande déjà calculés. `larges` garde
    /// les traits larges déjà calculés, un par mode (les membres d'un même mode les partagent).
    fn toutes_avec(&self, demande: &str, traits: &[(usize, f32)], larges: &mut Vec<(u8, Vec<(u64, f32)>)>, ext: &mut Option<Vec<f32>>) -> Vec<f32> {
        match self {
            Membre::UnEtage(a) => a.probabilites(&a.encodeur.passe_traits(traits.to_vec()).z),
            Membre::DeuxEtages(a) if a.sens.is_some() => {
                // Sens externe : calculé une fois par demande pour tous les membres (même encodeur partagé).
                let large = if a.large.is_empty() { Vec::new() } else { traits_large_avec(demande, a.mode_large, traits) };
                let z = ext.get_or_insert_with(|| a.sens.as_ref().unwrap().vecteur(demande));
                a.probabilites_avec(traits, &large, z).1
            }
            Membre::DeuxEtages(a) if a.large.is_empty() => a.probabilites_avec(traits, &[], &[]).1,
            Membre::DeuxEtages(a) => {
                let i = larges.iter().position(|(m, _)| *m == a.mode_large).unwrap_or_else(|| {
                    larges.push((a.mode_large, traits_large_avec(demande, a.mode_large, traits)));
                    larges.len() - 1
                });
                a.probabilites_avec(traits, &larges[i].1, &[]).1
            }
        }
    }
    fn en_octets(&self) -> Vec<u8> {
        match self {
            Membre::UnEtage(a) => a.en_octets(),
            Membre::DeuxEtages(a) => a.en_octets(),
        }
    }
    fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        let clair = crate::coffre::ouvrir(o)?;
        if clair.starts_with(b"PAIG2") || clair.starts_with(b"PAIG3") || clair.starts_with(b"PAIG4") { Ok(Membre::DeuxEtages(DeuxEtages::depuis_octets(&clair)?)) } else { Ok(Membre::UnEtage(Aiguilleur::depuis_octets(&clair)?)) }
    }
}

/// Plusieurs aiguilleurs, appris en parallèle (un par cœur, graines différentes), qui
/// votent : la moyenne de leurs probabilités. Plus juste qu'un seul (96,8 % contre 95,0 %
/// avec 4, le 22/11). Depuis le 23/11, chaque membre est à deux étages (famille puis tâche) ;
/// les anciens poids (membres à un étage) se rechargent toujours.
pub struct Vote {
    pub membres: Vec<Membre>,
    /// Identifiant unique (mémo des classements), donné à chaque construction.
    id: u64,
    /// Toutes les tâches des membres, sans doublon, par ordre alphabétique.
    noms: Vec<String>,
    /// Pour chaque membre, l'indice dans `noms` de chacune de ses tâches.
    indices: Vec<Vec<usize>>,
}

/// Les `n` membres d'un vote, appris en parallèle par paquets d'au plus `parallele::coeurs()`
/// fils (`PIOUPIOU_COEURS=2` pour ne pas charger la machine) ; résultat dans l'ordre.
fn membres_en_parallele(n: usize, f: impl Fn(usize) -> Membre + Sync) -> Vec<Membre> {
    let indices: Vec<usize> = (0..n.max(1)).collect();
    let mut membres = Vec::new();
    for paquet in indices.chunks(crate::parallele::coeurs()) {
        let f = &f;
        membres.extend(std::thread::scope(|s| {
            let fils: Vec<_> = paquet.iter().map(|&k| s.spawn(move || f(k))).collect();
            fils.into_iter().map(|h| h.join().expect("aiguilleur")).collect::<Vec<_>>()
        }));
    }
    membres
}

static PROCHAIN_VOTE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Vote {
    fn de(mut membres: Vec<Membre>) -> Self {
        // Les poids sont définitifs : copie transposée pour le calcul rapide.
        for m in &mut membres {
            if let Membre::DeuxEtages(a) = m {
                a.preparer_calcul();
            }
        }
        let mut noms: Vec<String> = membres.iter().flat_map(|m| m.classes().iter().cloned()).collect();
        noms.sort();
        noms.dedup();
        let indices = membres.iter().map(|m| m.classes().iter().map(|c| noms.binary_search(c).expect("tâche connue")).collect()).collect();
        Vote { membres, id: PROCHAIN_VOTE.fetch_add(1, std::sync::atomic::Ordering::Relaxed), noms, indices }
    }

    /// Un vote de `n` aiguilleurs à deux étages.
    pub fn apprendre(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, n: usize) -> Self {
        Self::apprendre_avec(enc, exemples, epoques, n, 7, true)
    }

    /// Comme `apprendre`, avec la graine du premier membre et le choix un / deux étages.
    pub fn apprendre_avec(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, n: usize, graine: u64, deux_etages: bool) -> Self {
        Vote::de(membres_en_parallele(n, |k| {
            let g = graine + 1000 * k as u64;
            if deux_etages {
                Membre::DeuxEtages(DeuxEtages::apprendre_regle(enc, exemples, epoques, g, famille_apprise, Reglage::recommande()))
            } else {
                Membre::UnEtage(Aiguilleur::apprendre_avec_graine(enc, exemples, epoques, true, g))
            }
        }))
    }

    /// Un vote d'une variante (banc de l'aiguilleur) : « base » (deux étages, `Reglage::recommande`),
    /// « ancien » (deux étages d'avant le 23/11), « un » (un étage), ou des réglages
    /// « mots=0.2,traits=0.1,large=18,pas=0.1,tl=6,melange » (le reste comme « ancien »).
    pub fn apprendre_variante(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, n: usize, graine: u64, variante: &str) -> Result<Self, String> {
        match variante {
            "base" => return Ok(Self::apprendre_avec(enc, exemples, epoques, n, graine, true)),
            "un" => return Ok(Self::apprendre_avec(enc, exemples, epoques, n, graine, false)),
            "ancien" => return Ok(Self::apprendre_regle(enc, exemples, epoques, n, graine, Reglage::default())),
            _ => {}
        }
        Ok(Self::apprendre_regle(enc, exemples, epoques, n, graine, Reglage::lire(variante)?))
    }

    /// Un vote de `n` aiguilleurs à deux étages, avec des réglages.
    pub fn apprendre_regle(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, n: usize, graine: u64, r: Reglage) -> Self {
        Self::apprendre_familles(enc, exemples, epoques, n, graine, r, famille_apprise)
    }

    /// Comme `apprendre_regle`, avec la fonction qui donne la famille de chaque tâche (banc synthétique).
    pub fn apprendre_familles(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, n: usize, graine: u64, r: Reglage, famille_de: fn(&str) -> String) -> Self {
        Vote::de(membres_en_parallele(n, |k| Membre::DeuxEtages(DeuxEtages::apprendre_regle(enc, exemples, epoques, graine + 1000 * k as u64, famille_de, r))))
    }

    /// Un vote dont chaque membre ajoute le sens d'un encodeur pré-entraîné gelé (expérimental :
    /// pas encore enregistré dans les poids).
    pub fn apprendre_sens(enc: &Encodeur, exemples: &[(String, String)], epoques: usize, n: usize, graine: u64, r: Reglage, sens: std::sync::Arc<crate::preentrainement::EncodeurSens>) -> Self {
        Self::apprendre_sens_groupes(enc, exemples, epoques, n, graine, r, sens, famille_apprise)
    }

    /// Comme `apprendre_sens`, avec la fonction qui donne le groupe (premier étage) de chaque tâche :
    /// familles des fichiers, ou sous-familles calculées (tâches voisines par le sens).
    #[allow(clippy::too_many_arguments)]
    pub fn apprendre_sens_groupes(
        enc: &Encodeur, exemples: &[(String, String)], epoques: usize, n: usize, graine: u64, r: Reglage, sens: std::sync::Arc<crate::preentrainement::EncodeurSens>,
        famille_de: fn(&str) -> String,
    ) -> Self {
        Self::apprendre_source(enc, exemples, epoques, n, graine, r, SourceSens::Encodeur(sens), famille_de)
    }

    /// Comme `apprendre_sens_groupes`, pour toute source de sens (dont une table calculée à part).
    #[allow(clippy::too_many_arguments)]
    pub fn apprendre_source(
        enc: &Encodeur, exemples: &[(String, String)], epoques: usize, n: usize, graine: u64, r: Reglage, src: SourceSens, famille_de: fn(&str) -> String,
    ) -> Self {
        let externes: Vec<Vec<f32>> = crate::parallele::en_parallele(exemples, |(d, _)| src.vecteur(d));
        Vote::de(membres_en_parallele(n, |k| Membre::DeuxEtages(DeuxEtages::apprendre_sens(enc, exemples, epoques, graine + 1000 * k as u64, famille_de, r, Some((&src, &externes))))))
    }

    /// L'action choisie et sa probabilité (moyenne du vote).
    pub fn choisir(&self, demande: &str) -> (String, f32) {
        self.classement(demande, 1).into_iter().next().unwrap_or_default()
    }

    /// Précision globale et, par action, (justes, total).
    pub fn precision(&self, exemples: &[(String, String)]) -> (f64, BTreeMap<String, (usize, usize)>) {
        let choix = crate::parallele::en_parallele(exemples, |(d, _)| self.choisir(d).0);
        let mut par_action: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        let mut justes = 0;
        for ((_, c), choisi) in exemples.iter().zip(choix) {
            let e = par_action.entry(c.clone()).or_default();
            e.1 += 1;
            if &choisi == c {
                e.0 += 1;
                justes += 1;
            }
        }
        (justes as f64 / exemples.len().max(1) as f64, par_action)
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PVOT0".to_vec();
        o.extend((self.membres.len() as u32).to_le_bytes());
        for m in &self.membres {
            let b = m.en_octets();
            o.extend((b.len() as u32).to_le_bytes());
            o.extend(b);
        }
        o
    }

    /// Recharge un vote (`PVOT0`, membres `PAIG0` ou `PAIG2`) ou un aiguilleur seul.
    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.starts_with(b"PAIG0") || o.starts_with(b"PAIG2") || o.starts_with(b"PAIG3") || o.starts_with(b"PAIG4") {
            return Ok(Vote::de(vec![Membre::depuis_octets(o)?]));
        }
        if !o.starts_with(b"PVOT0") {
            return Err("fichier d'aiguilleur inconnu".into());
        }
        let lire = |p: usize| -> Result<usize, String> { Ok(u32::from_le_bytes(o.get(p..p + 4).ok_or("fichier tronqué")?.try_into().unwrap()) as usize) };
        let n = lire(5)?;
        let mut pos = 9;
        let mut membres = Vec::new();
        for _ in 0..n {
            let t = lire(pos)?;
            membres.push(Membre::depuis_octets(o.get(pos + 4..pos + 4 + t).ok_or("fichier tronqué")?)?);
            pos += 4 + t;
        }
        Ok(Vote::de(membres))
    }
}

/// Vote prudent : la confiance du premier choix est la moyenne des avis de ce nombre de
/// membres, les moins sûrs (2 sur 8 ; 1 était plus strict : 78,7 % de demandes sûres).
const PRUDENTS: usize = 2;

thread_local! {
    /// Le dernier avis prudent calculé : (vote, demande, premier choix, confiance prudente).
    static PRUDENT: std::cell::RefCell<Option<(u64, String, String, f32)>> = const { std::cell::RefCell::new(None) };
}

impl Classeur for Vote {
    fn classement(&self, demande: &str, n: usize) -> Vec<(String, f32)> {
        // Mémo (proposé par la session performance) : la même demande est classée 3 à 5 fois
        // de suite (commandes, assistant, outils de page). Le dernier classement complet est
        // gardé, un par fil ; tronquer la liste complète triée donne le même résultat.
        //
        // Les traits de la demande sont hachés une fois pour tous les membres, et les votes
        // s'additionnent par indice de tâche (dans `noms`, rangés comme les clés d'un
        // BTreeMap) : mêmes additions dans le même ordre, mêmes nombres au bit près.
        thread_local! {
            static DERNIER: std::cell::RefCell<Option<(u64, String, Vec<(usize, f32)>)>> = const { std::cell::RefCell::new(None) };
        }
        let noms = |v: &[(usize, f32)]| v[..n.min(v.len())].iter().map(|&(i, p)| (self.noms[i].clone(), p)).collect::<Vec<_>>();
        if let Some(v) = DERNIER.with_borrow(|d| match d {
            Some((id, t, v)) if *id == self.id && t == demande => Some(noms(v)),
            _ => None,
        }) {
            return v;
        }
        let traits = traits_ponderes(demande);
        let mut larges = Vec::new();
        let mut ext = None;
        let mut somme = vec![0.0f32; self.noms.len()];
        let part = 1.0 / self.membres.len().max(1) as f32;
        let mut par_membre: Vec<Vec<f32>> = Vec::with_capacity(self.membres.len());
        for (m, indices) in self.membres.iter().zip(&self.indices) {
            let mut v = vec![0.0f32; self.noms.len()];
            for (&i, p) in indices.iter().zip(m.toutes_avec(demande, &traits, &mut larges, &mut ext)) {
                somme[i] += p * part;
                v[i] = p;
            }
            par_membre.push(v);
        }
        let mut complet: Vec<(usize, f32)> = somme.into_iter().enumerate().collect();
        complet.sort_by(|a, b| b.1.total_cmp(&a.1));
        // Vote prudent : l'avis des membres les moins sûrs sur le premier choix, gardé pour
        // `prudence` (le classement, lui, reste la moyenne, au bit près).
        if let Some(t) = complet.first() {
            let mut avis: Vec<f32> = par_membre.iter().map(|v| v[t.0]).collect();
            avis.sort_by(|a, b| a.total_cmp(b));
            let k = avis.len().min(PRUDENTS);
            let p = if k > 0 { avis[..k].iter().sum::<f32>() / k as f32 } else { t.1 };
            PRUDENT.with_borrow_mut(|d| *d = Some((self.id, demande.to_string(), self.noms[t.0].clone(), p)));
        }
        let r = noms(&complet);
        DERNIER.with_borrow_mut(|d| *d = Some((self.id, demande.to_string(), complet)));
        r
    }

    /// Vote prudent (25/11) : la confiance du premier choix selon les `PRUDENTS` membres les
    /// moins sûrs. Quand les membres ne sont pas d'accord, Pioupiou n'est plus sûr : il
    /// s'abstient au lieu de se tromper. Mesuré (banc_aiguilleur, 8 membres, graines 7, 8, 9) :
    /// à 218 tâches, 0 sûre fausse et 80,5 % de demandes sûres (85,5 % avant) ; avec 15 tâches
    /// de plus, 8 sûres fausses → 0. `None` si `action` n'est pas le premier choix.
    fn prudence(&self, demande: &str, action: &str) -> Option<f32> {
        let lu = |d: &Option<(u64, String, String, f32)>| match d {
            Some((id, t, a, p)) if *id == self.id && t == demande && a == action => Some(*p),
            _ => None,
        };
        // Le classement (mémorisé ou non) laisse son avis prudent dans PRUDENT, sur le même fil.
        let _ = self.classement(demande, 1);
        PRUDENT.with_borrow(lu)
    }

    /// La famille la plus probable (moyenne des membres à deux étages).
    fn famille(&self, demande: &str) -> Option<(String, f32)> {
        let mut somme: BTreeMap<&str, f32> = BTreeMap::new();
        let etages: Vec<&DeuxEtages> = self.membres.iter().filter_map(|m| if let Membre::DeuxEtages(a) = m { Some(a) } else { None }).collect();
        for a in &etages {
            for (f, p) in a.familles.iter().zip(a.toutes_familles(demande)) {
                *somme.entry(f.as_str()).or_default() += p / etages.len() as f32;
            }
        }
        trier(somme.into_iter().map(|(f, p)| (f.to_string(), p)).collect(), 1).pop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jeu::{Options, generer};

    /// Le classement d'origine (traits hachés par chaque membre, somme dans un BTreeMap par
    /// nom) : le vote rapide doit donner exactement les mêmes nombres.
    fn classement_d_origine(v: &Vote, demande: &str, n: usize) -> Vec<(String, f32)> {
        let mut somme: BTreeMap<&str, f32> = BTreeMap::new();
        let part = 1.0 / v.membres.len().max(1) as f32;
        for m in &v.membres {
            for (a, p) in m.classes().iter().zip(m.toutes(demande)) {
                *somme.entry(a.as_str()).or_default() += p * part;
            }
        }
        trier(somme.into_iter().map(|(a, p)| (a.to_string(), p)).collect(), n)
    }

    /// `traits_groupes` d'origine (textes assemblés avec format!), pour vérifier le hachage rapide.
    fn traits_groupes_d_origine(texte: &str) -> Vec<Vec<(usize, f32)>> {
        let propre: String = texte.to_lowercase().chars().map(|c| if c.is_ascii_digit() { '0' } else { sans_accent(c) }).collect();
        let mut t: Vec<Vec<(usize, f32)>> = Vec::new();
        let mut rang = 0;
        let mut mot = String::new();
        let vider = |mot: &mut String, rang: &mut usize, t: &mut Vec<Vec<(usize, f32)>>| {
            if mot.is_empty() {
                return;
            }
            let poids = if *rang < MOTS_CONSIGNE { 1.0 } else { POIDS_CONTENU };
            let mut g = vec![(hacher(&format!("m:{mot}")), poids)];
            let lettres: Vec<char> = format!("<{mot}>").chars().collect();
            for tri in lettres.windows(3) {
                g.push((hacher(&tri.iter().collect::<String>()), poids));
            }
            t.push(g);
            *rang += 1;
            mot.clear();
        };
        for c in propre.chars() {
            if c.is_alphanumeric() {
                mot.push(c);
            } else {
                vider(&mut mot, &mut rang, &mut t);
                if SYMBOLES.contains(c) {
                    let poids = if rang < MOTS_CONSIGNE { 1.0 } else { POIDS_CONTENU };
                    t.push(vec![(hacher(&format!("s:{c}")), poids)]);
                }
            }
        }
        vider(&mut mot, &mut rang, &mut t);
        t
    }

    /// Premier étage et probabilités d'origine (sommes tâche par tâche), pour vérifier les
    /// sommes par blocs de huit tâches.
    fn probabilites_d_origine(a: &DeuxEtages, traits: &[(usize, f32)], large: &[(u64, f32)], ext: &[f32]) -> Vec<f32> {
        let passe = a.encodeur.passe_traits(traits.to_vec());
        let (z, k, zx) = (&passe.z, a.classes.len(), a.zx);
        let mut p1: Vec<f32> = (0..k).map(|c| a.bf[c] + (0..Z).map(|i| a.wf[c * Z + i] * z[i]).sum::<f32>()).collect();
        if !ext.is_empty() {
            p1.iter_mut().enumerate().for_each(|(c, x)| *x += produit(&a.wfx[c * zx..(c + 1) * zx], ext));
        }
        if !a.large.is_empty() {
            let (s, masque) = (echelle(large), a.large.len() - 1);
            for (c, x) in p1.iter_mut().enumerate() {
                *x += s * large.iter().map(|&(f, poids)| poids * a.large[case_large(f, c, masque)]).sum::<f32>();
            }
        }
        softmax(&mut p1);
        let mut pf = vec![0.0; a.familles.len()];
        (0..k).for_each(|c| pf[a.famille[c]] += p1[c]);
        let mut p = vec![0.0; k];
        for (f, membres) in a.membres.iter().enumerate() {
            let mut q: Vec<f32> = membres.iter().map(|&c| a.b[c] + (0..Z).map(|i| a.w[c * Z + i] * z[i]).sum::<f32>() + if ext.is_empty() { 0.0 } else { produit(&a.wx[c * zx..(c + 1) * zx], ext) }).collect();
            softmax(&mut q);
            for (j, &c) in membres.iter().enumerate() {
                p[c] = pf[f] * q[j];
            }
        }
        p.extend(pf);
        p
    }

    /// L'encodeur (sommes huit lignes à la fois) = le calcul d'origine ligne par ligne.
    #[test]
    fn encodeur_par_blocs_identique_a_l_origine() {
        let m = Modele::new(3);
        for t in ["Passe en mode sombre", "Écris à Zoé : 12 € ?", "", "relance la facture F-118 de 1 240 € du 3 octobre"] {
            let p = m.encodeur.passe(t);
            let attendu: Vec<u32> = (0..Z).map(|i| (m.encodeur.b[i] + (0..E).map(|j| m.encodeur.a[i * E + j] * p.e[j]).sum::<f32>()).tanh().to_bits()).collect();
            assert_eq!(p.z.iter().map(|x| x.to_bits()).collect::<Vec<_>>(), attendu, "{t}");
        }
        // Durée comparée (cargo test --release -- --nocapture encodeur_par_blocs).
        let p = m.encodeur.passe("relance la facture F-118 de 1 240 € du 3 octobre");
        let (n, mut x) = (20_000, 0.0f32);
        let debut = std::time::Instant::now();
        for _ in 0..n {
            x += (0..Z).map(|i| (m.encodeur.b[i] + (0..E).map(|j| m.encodeur.a[i * E + j] * p.e[j]).sum::<f32>()).tanh()).sum::<f32>();
        }
        let origine = debut.elapsed();
        let debut = std::time::Instant::now();
        for _ in 0..n {
            x += sommes_lignes(&m.encodeur.a, &p.e, 0..Z).into_iter().zip(&m.encodeur.b).map(|(s, b)| (b + s).tanh()).sum::<f32>();
        }
        println!("couche de l'encodeur : origine {:?}, par blocs {:?} ({x})", origine / n, debut.elapsed() / n);
    }

    #[test]
    fn sommes_par_blocs_identiques_a_l_origine() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("poids/aiguilleur.bin");
        let Ok(o) = std::fs::read(d) else { return };
        let Ok(v) = Vote::depuis_octets(&o) else { return };
        let jeu = generer(&Options { par_action: 2, par_modele: 5, par_prudence: 1, ..Options::default() });
        let mut n = 0;
        for t in jeu.aiguilleur.iter().flatten().filter_map(|e| e["demande"].as_str()).take(600) {
            let traits = traits_ponderes(t);
            for m in &v.membres {
                let Membre::DeuxEtages(a) = m else { continue };
                let large = if a.large.is_empty() { Vec::new() } else { traits_large_avec(t, a.mode_large, &traits) };
                let ext = a.sens.as_ref().map(|e| e.vecteur(t)).unwrap_or_default();
                let (pf, mut p) = a.probabilites_avec(&traits, &large, &ext);
                p.extend(pf);
                let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                assert_eq!(bits(&p), bits(&probabilites_d_origine(a, &traits, &large, &ext)), "{t}");
                n += 1;
            }
        }
        assert!(n >= 600, "{n} comparaisons");
        // Les lignes incomplètes (moins de huit) et un départ à −0 comme `sum`.
        let w: Vec<f32> = (0..33).map(|i| (i as f32 * 0.37).sin()).collect();
        let x = [0.5f32, -1.25, 3.0];
        let attendu: Vec<u32> = (0..11).map(|c| (0..3).map(|i| w[c * 3 + i] * x[i]).sum::<f32>().to_bits()).collect();
        assert_eq!(sommes_lignes(&w, &x, 0..11).iter().map(|v| v.to_bits()).collect::<Vec<_>>(), attendu);
        assert!(sommes_lignes(&[-0.0], &[1.0], 0..1)[0].is_sign_negative());
    }

    #[test]
    fn vote_rapide_identique_a_l_origine() {
        // Hachage sans texte assemblé = hachage du texte assemblé.
        for texte in ["Passe en mode sombre !", "Écris à Zoé : 12 € ?", "ÇA œuvre ß 3×4 % İ", ""] {
            let propre: String = texte.to_lowercase().chars().map(|c| if c.is_ascii_digit() { '0' } else { sans_accent(c) }).collect();
            let mut attendu = Vec::new();
            for mot in propre.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()) {
                attendu.push(hacher(&format!("m:{mot}")));
                let l: Vec<char> = format!("<{mot}>").chars().collect();
                attendu.extend(l.windows(3).map(|t| hacher(&t.iter().collect::<String>())));
            }
            let mots: Vec<usize> = traits(texte).into_iter().filter(|f| !SYMBOLES.chars().any(|c| hacher(&format!("s:{c}")) == *f)).collect();
            assert_eq!(mots, attendu, "{texte}");
        }
        assert_eq!(traits(" + € ?"), [hacher("s:+"), hacher("s:€"), hacher("s:?")]);
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("poids/aiguilleur.bin");
        let Ok(o) = std::fs::read(d) else { return };
        let v = Vote::depuis_octets(&o).unwrap();
        let jeu = generer(&Options { par_action: 3, par_modele: 5, par_prudence: 1, ..Options::default() });
        let demandes: Vec<&str> = jeu.aiguilleur.iter().flatten().filter_map(|e| e["demande"].as_str()).take(1500).collect();
        assert!(demandes.len() >= 500, "{} demandes seulement", demandes.len());
        for t in jeu.aiguilleur.iter().flatten().chain(jeu.extracteur.iter().flatten()).filter_map(|e| e["demande"].as_str().or(e["texte"].as_str())) {
            assert_eq!(traits_groupes(t), traits_groupes_d_origine(t), "{t}");
        }
        for t in demandes {
            let bits = |c: Vec<(String, f32)>| c.into_iter().map(|(a, p)| (a, p.to_bits())).collect::<Vec<_>>();
            assert_eq!(bits(v.classement(t, 200)), bits(classement_d_origine(&v, t, 200)), "{t}");
            assert_eq!(bits(v.classement(t, 4)), bits(classement_d_origine(&v, t, 4)), "{t} (mémo)");
        }
    }

    #[test]
    fn traits_sans_chiffres() {
        assert_eq!(traits("Facture F-118 de 1 240 €"), traits("Facture F-907 de 3 512 €"));
        assert_ne!(traits("Bonjour"), traits("Cordialement"));
        assert_ne!(traits("125 + 8"), traits("125 % 8"));
        assert_eq!(traits("Passe en grand écran"), traits("passe en grand ecran"));
        if PAIRES {
            let (a, b) = (traits("turn off dark mode"), traits("turn on dark mode"));
            assert!(a.iter().any(|f| !b.contains(f)), "les paires de mots distinguent off et on");
        }
        let p = traits_ponderes("un deux trois quatre cinq six sept huit neuf");
        assert_eq!(p.first().unwrap().1, 1.0);
        assert_eq!(p.last().unwrap().1, POIDS_CONTENU);
    }

    #[test]
    fn le_jepa_apprend_la_phrase_suivante() {
        let jeu = generer(&Options { par_action: 5, par_modele: 30, par_prudence: 2, ..Options::default() });
        let app = paires(&jeu.jepa[0]);
        assert!(!app.is_empty());
        let mut m = Modele::new(1);
        let avant = precision_suivante(&m, &app);
        let pertes = m.apprendre(&app, 4, 3e-3);
        assert!(pertes.last().unwrap() < pertes.first().unwrap(), "{pertes:?}");
        let apres = precision_suivante(&m, &app);
        assert!(apres > 0.5 && apres > avant, "avant {avant}, après {apres}");
        let cibles: Vec<&str> = app.iter().map(|p| p.cible.as_str()).collect();
        assert!(m.dispersion(&cibles) > 0.01, "effondrement");
    }

    #[test]
    fn l_aiguilleur_reconnait_toutes_les_actions_et_se_recharge() {
        let jeu = generer(&Options { par_action: 30, par_modele: 10, par_prudence: 2, ..Options::default() });
        let ex = |p: usize| -> Vec<(String, String)> {
            jeu.aiguilleur[p].iter().map(|e| (e["demande"].as_str().unwrap().into(), e["action"].as_str().unwrap().into())).collect()
        };
        let ai = Aiguilleur::apprendre(&Modele::new(1).encodeur, &ex(0), 8, true);
        assert_eq!(ai.classes.len(), crate::jeu::ACTIONS.len());
        let (precision, _) = ai.precision(&ex(2));
        assert!(precision > 0.6, "précision test {precision}");
        let recharge = Aiguilleur::depuis_octets(&ai.en_octets()).unwrap();
        assert_eq!(recharge.choisir("Quelle heure est-il ?").0, ai.choisir("Quelle heure est-il ?").0);
        assert_eq!(ai.choisir("Donne-moi l'heure.").0, "heure");
    }

    #[test]
    fn deux_etages_avec_partie_large_se_recharge() {
        let ex: Vec<(String, String)> = [("Quelle heure est-il ?", "heure"), ("Donne-moi l'heure", "heure"), ("Mets le mode sombre", "apparence.sombre"), ("Passe en thème sombre", "apparence.sombre"), ("Zoome sur la page", "zoom.agrandir")]
            .iter()
            .map(|(d, a)| (d.to_string(), a.to_string()))
            .collect();
        let r = Reglage { large_bits: 10, ..Reglage::recommande() };
        let ai = DeuxEtages::apprendre_regle(&Modele::new(1).encodeur, &ex, 20, 3, famille_apprise, r);
        let o = ai.en_octets();
        assert_eq!(&o[..5], b"PAIG3");
        let v = Vote::depuis_octets(&o).unwrap();
        // Poids relus en f16 : mêmes actions dans le même ordre, probabilités à 1 % près.
        proches(&v.classement("Quelle heure est-il ?", 3), &ai.classement("Quelle heure est-il ?", 3));
        assert_eq!(v.choisir("Quelle heure est-il ?").0, "heure");
        assert_eq!(&DeuxEtages::apprendre(&Modele::new(1).encodeur, &ex, 2, 3).en_octets()[..5], b"PAIG2", "sans partie large : ancien format");
        assert!(Reglage::lire("large=18,tl=6,melange").is_ok() && Reglage::lire("inconnu=1").is_err());
    }

    /// Deux classements : mêmes actions dans le même ordre, probabilités à 0,01 près (f16).
    fn proches(a: &[(String, f32)], b: &[(String, f32)]) {
        assert_eq!(a.iter().map(|x| &x.0).collect::<Vec<_>>(), b.iter().map(|x| &x.0).collect::<Vec<_>>());
        assert!(a.iter().zip(b).all(|(x, y)| (x.1 - y.1).abs() < 0.01), "{a:?} / {b:?}");
    }

    #[test]
    fn aiguilleur_avec_sens_externe_se_recharge() {
        // L'encodeur du dépôt : l'encodeur de sens est unique dans le programme, et les tests de
        // l'assistant (même programme de tests) en ont besoin.
        let Some(octets) = crate::figes::sens_du_depot() else { return };
        let e = installer_sens(&octets).unwrap();
        let ex: Vec<(String, String)> = [("Quelle heure est-il ?", "heure"), ("Donne-moi l'heure", "heure"), ("Mets le mode sombre", "apparence.sombre"), ("Zoome sur la page", "zoom.agrandir")]
            .iter()
            .map(|(d, a)| (d.to_string(), a.to_string()))
            .collect();
        let v = Vote::apprendre_sens(&Modele::new(1).encodeur, &ex, 10, 2, 5, Reglage { large_bits: 10, ..Reglage::recommande() }, e);
        let o = v.en_octets();
        let relu = Vote::depuis_octets(&o).unwrap();
        for (d, _) in &ex {
            proches(&relu.classement(d, 3), &v.classement(d, 3));
        }
        assert!(matches!(&relu.membres[0], Membre::DeuxEtages(a) if a.zx > 0));
    }

    #[test]
    fn poids_avec_en_tete() {
        let o = Modele::new(1).en_octets();
        assert_eq!(&o[..6], b"PJEPA0");
        let mut m = Modele::new(5);
        m.apprendre(&[Paire { demande: "a".into(), derniere: "b".into(), cible: "c".into(), lettre: "l".into() }], 1, 1e-2);
        let r = Modele::depuis_octets(&m.en_octets()).unwrap();
        assert_eq!(r.predire("Relance", "Bonjour"), m.predire("Relance", "Bonjour"));
        assert_eq!(o.len(), 6 + 16 + 4 * (2 * (H * E + Z * E + Z) + P * 2 * Z + P + Z * P + Z));
    }
}
