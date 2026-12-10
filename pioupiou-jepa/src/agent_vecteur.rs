// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Essai (01/12) : le JEPA agent avec **un vecteur par objet**, sans case fixe ni nom. Rien d'installé.
//!
//! - Un état = une liste d'objets (un chemin, un dossier, un cube, un couple de cubes…), chacun avec
//!   ses propriétés. Le vecteur d'un objet = somme des vecteurs de ses propriétés, communs à tous
//!   les objets : le nom n'y est jamais, le nombre d'objets est libre.
//! - Une action = un genre (« cp ») et les objets qu'elle touche (4 au plus). Le prédicteur lit les
//!   vecteurs de ces objets et prédit leurs vecteurs d'après ; les autres objets ne changent pas.
//! - Les règles exactes vérifient le plan entier. Aucune commande n'est lancée : le shell est imité.
//!
//! Inclus par `banc_agent_vecteur` seulement (pas dans lib.rs). Pas de transformeur.

use pioupiou_jepa::jepa_action::{Alea, DOSSIERS, FICHIERS};
use std::collections::{HashMap, HashSet};

// ——— Propriétés, genres d'objets et d'actions ———

/// Les propriétés, communes à tous les objets d'un genre.
pub const PROPS: [&str; 14] = [
    "existe", "ecrit", "parti", "copie", "montre cat", "montre wc", "montre grep", // chemin
    "dossier", "montre ls", // dossier
    "main_vide", // la main
    "sur_table", "libre", "tenu", // cube
    "sur", // couple de cubes
];
const NP: usize = PROPS.len();
const EXISTE: u16 = 1;
const ECRIT: u16 = 2;
const PARTI: u16 = 4;
const COPIE: u16 = 8;
const DOSSIER: u16 = 128;
const VIDE: u16 = 512;
const TABLE: u16 = 1024;
const LIBRE: u16 = 2048;
const TENU: u16 = 4096;
const SUR: u16 = 8192;

/// Un objet : son genre et de quoi il est fait (jamais lu par le modèle).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Objet {
    Chemin(usize, usize),
    Dossier(usize),
    Main,
    Cube(usize),
    Couple(usize, usize),
}

impl Objet {
    /// Les propriétés possibles de ce genre d'objet.
    pub fn possibles(&self) -> u16 {
        match self {
            Objet::Chemin(..) => 0x7f,
            Objet::Dossier(_) => 0x180,
            Objet::Main => VIDE,
            Objet::Cube(_) => TABLE | LIBRE | TENU,
            Objet::Couple(..) => SUR,
        }
    }
}

/// Un genre d'action : pour chaque objet touché, ce qu'il faut, ce qu'elle rend vrai, rend faux.
pub struct Genre {
    pub nom: &'static str,
    pub roles: &'static [(u16, u16, u16)],
}

pub const GENRES: [Genre; 13] = [
    Genre { nom: "mkdir", roles: &[(0, DOSSIER, 0)] },
    Genre { nom: "ls", roles: &[(DOSSIER, 256, 0)] },
    Genre { nom: "echo", roles: &[(0, EXISTE | ECRIT, PARTI | COPIE), (DOSSIER, 0, 0)] },
    Genre { nom: "cat", roles: &[(EXISTE, 16, 0)] },
    Genre { nom: "wc", roles: &[(EXISTE, 32, 0)] },
    Genre { nom: "grep", roles: &[(EXISTE, 64, 0)] },
    Genre { nom: "rm", roles: &[(EXISTE, PARTI, EXISTE | ECRIT | COPIE)] },
    Genre { nom: "cp", roles: &[(EXISTE, 0, 0), (0, EXISTE | COPIE, ECRIT | PARTI), (DOSSIER, 0, 0)] },
    Genre { nom: "mv", roles: &[(EXISTE, PARTI, EXISTE | ECRIT | COPIE), (0, EXISTE | COPIE, ECRIT | PARTI), (DOSSIER, 0, 0)] },
    Genre { nom: "prendre", roles: &[(LIBRE | TABLE, TENU, TABLE | LIBRE), (VIDE, 0, VIDE)] },
    Genre { nom: "poser", roles: &[(TENU, LIBRE | TABLE, TENU), (0, VIDE, 0)] },
    Genre { nom: "empiler", roles: &[(TENU, LIBRE, TENU), (LIBRE, 0, LIBRE), (0, VIDE, 0), (0, SUR, 0)] },
    Genre { nom: "depiler", roles: &[(LIBRE, TENU, LIBRE), (0, LIBRE, 0), (VIDE, 0, VIDE), (SUR, 0, SUR)] },
];
const ROLES: usize = 4;

/// Une action d'un monde : son genre, ses objets.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Acte {
    pub genre: usize,
    pub objets: Vec<usize>,
}

/// Un monde de taille choisie. Un état : les propriétés de chaque objet.
pub struct Monde {
    pub objets: Vec<Objet>,
    pub actes: Vec<Acte>,
    pub cubes: usize,
    pub fichiers: usize,
    pub dossiers: usize,
    index: HashMap<Objet, usize>,
}

pub type Etat = Vec<u16>;

fn nom_dossier(d: usize) -> String {
    DOSSIERS.get(d).map_or_else(|| format!("dossier{d}"), |s| s.to_string())
}
fn nom_fichier(f: usize) -> String {
    FICHIERS.get(f).map_or_else(|| format!("fichier{f}.txt"), |s| s.to_string())
}
fn nom_chemin(d: usize, f: usize) -> String {
    if d == 0 { nom_fichier(f) } else { format!("{}/{}", nom_dossier(d), nom_fichier(f)) }
}
fn lettre(x: usize) -> char {
    (b'a' + x as u8) as char
}

impl Monde {
    fn vide() -> Self {
        Monde { objets: vec![], actes: vec![], cubes: 0, fichiers: 0, dossiers: 0, index: HashMap::new() }
    }
    fn obj(&mut self, o: Objet) {
        self.index.insert(o, self.objets.len());
        self.objets.push(o);
    }
    fn acte(&mut self, nom: &str, objets: &[Objet]) {
        let genre = GENRES.iter().position(|g| g.nom == nom).unwrap();
        let objets: Vec<usize> = objets.iter().map(|o| self.index[o]).collect();
        assert_eq!(objets.len(), GENRES[genre].roles.len());
        self.actes.push(Acte { genre, objets });
    }

    /// Un shell imité : `nf` fichiers, `nd` sous-dossiers (le dossier 0 est le courant).
    pub fn shell(nf: usize, nd: usize) -> Self {
        use Objet::*;
        let mut m = Monde { fichiers: nf, dossiers: nd, ..Monde::vide() };
        for d in 0..=nd {
            m.obj(Dossier(d));
            for f in 0..nf {
                m.obj(Chemin(d, f));
            }
        }
        for d in 0..=nd {
            if d > 0 {
                m.acte("mkdir", &[Dossier(d)]);
            }
            m.acte("ls", &[Dossier(d)]);
            for f in 0..nf {
                m.acte("echo", &[Chemin(d, f), Dossier(d)]);
                for g in ["cat", "wc", "grep", "rm"] {
                    m.acte(g, &[Chemin(d, f)]);
                }
                for d2 in (0..=nd).filter(|&x| x != d) {
                    for g in ["cp", "mv"] {
                        m.acte(g, &[Chemin(d, f), Chemin(d2, f), Dossier(d2)]);
                    }
                }
            }
        }
        m
    }

    /// Le monde de `k` cubes.
    pub fn cubes(k: usize) -> Self {
        use Objet::*;
        let mut m = Monde { cubes: k, ..Monde::vide() };
        m.obj(Main);
        for x in 0..k {
            m.obj(Cube(x));
            for y in (0..k).filter(|&y| y != x) {
                m.obj(Couple(x, y));
            }
        }
        for x in 0..k {
            m.acte("prendre", &[Cube(x), Main]);
            m.acte("poser", &[Cube(x), Main]);
            for y in (0..k).filter(|&y| y != x) {
                for g in ["empiler", "depiler"] {
                    m.acte(g, &[Cube(x), Cube(y), Main, Couple(x, y)]);
                }
            }
        }
        m
    }

    pub fn possible(&self, e: &[u16], a: &Acte) -> bool {
        a.objets.iter().zip(GENRES[a.genre].roles).all(|(&o, r)| e[o] & r.0 == r.0)
    }

    /// L'état d'après (règles exactes), ou `None`.
    pub fn appliquer(&self, e: &[u16], a: &Acte) -> Option<Etat> {
        if !self.possible(e, a) {
            return None;
        }
        let mut s = e.to_vec();
        for (&o, r) in a.objets.iter().zip(GENRES[a.genre].roles) {
            s[o] = (s[o] & !r.2) | r.1;
        }
        Some(s)
    }

    pub fn possibles(&self, e: &[u16]) -> Vec<usize> {
        (0..self.actes.len()).filter(|&i| self.possible(e, &self.actes[i])).collect()
    }

    /// Vérifie un plan entier : chaque action possible, but atteint.
    pub fn verifier(&self, depart: &[u16], plan: &[usize], but: &[(usize, u16)]) -> bool {
        let mut e = depart.to_vec();
        for &i in plan {
            match self.appliquer(&e, &self.actes[i]) {
                Some(s) => e = s,
                None => return false,
            }
        }
        atteint(&e, but)
    }

    /// Le nom du fait dans le monde du JEPA action installé (pour les témoins et les empreintes).
    pub fn nom_fait(&self, o: usize, prop: u16) -> String {
        let p = PROPS[prop.trailing_zeros() as usize];
        match self.objets[o] {
            Objet::Chemin(d, f) => format!("shell:{p} {}", nom_chemin(d, f)),
            Objet::Dossier(d) => format!("shell:{p} {}", nom_dossier(d)),
            Objet::Main => "cubes:main_vide".into(),
            Objet::Cube(x) => format!("cubes:{p} {}", lettre(x)),
            Objet::Couple(x, y) => format!("cubes:sur {} {}", lettre(x), lettre(y)),
        }
    }

    /// Les faits vrais, triés (le dossier courant existe toujours : ce n'est pas un fait).
    pub fn noms(&self, e: &[u16]) -> Vec<String> {
        let mut v = vec![];
        for (o, &m) in e.iter().enumerate() {
            for b in (0..NP).map(|b| 1u16 << b).filter(|b| m & b != 0) {
                if !(self.objets[o] == Objet::Dossier(0) && b == DOSSIER) {
                    v.push(self.nom_fait(o, b));
                }
            }
        }
        v.sort();
        v
    }

    /// Un départ au hasard (mêmes tirages que `jepa_action::depart_au_hasard`, taille libre).
    pub fn depart(&self, a: &mut Alea) -> Etat {
        let mut e = vec![0u16; self.objets.len()];
        if self.cubes > 0 {
            let mut c: Vec<usize> = (0..self.cubes).collect();
            for i in (1..c.len()).rev() {
                c.swap(i, a.borne(i + 1));
            }
            e[self.index[&Objet::Main]] = VIDE;
            let mut dessous = None;
            let mut sous = HashSet::new();
            for &x in &c {
                match dessous {
                    Some(y) if a.borne(2) == 0 => {
                        e[self.index[&Objet::Couple(x, y)]] |= SUR;
                        sous.insert(y);
                    }
                    _ => e[self.index[&Objet::Cube(x)]] |= TABLE,
                }
                dessous = Some(x);
            }
            for x in c.into_iter().filter(|x| !sous.contains(x)) {
                e[self.index[&Objet::Cube(x)]] |= LIBRE;
            }
            return e;
        }
        loop {
            e.iter_mut().for_each(|x| *x = 0);
            let mut la = vec![0];
            for d in 0..=self.dossiers {
                if d == 0 || a.borne(2) == 0 {
                    e[self.index[&Objet::Dossier(d)]] |= DOSSIER;
                    if d > 0 {
                        la.push(d);
                    }
                }
            }
            let mut un = false;
            for f in 0..self.fichiers {
                if a.borne(2) == 0 {
                    e[self.index[&Objet::Chemin(la[a.borne(la.len())], f)]] |= EXISTE;
                    un = true;
                }
            }
            if un {
                return e;
            }
        }
    }

    /// Un but au hasard, atteignable, pas encore atteint (mêmes règles que `but_au_hasard`).
    pub fn but(&self, depart: &[u16], a: &mut Alea) -> Option<Vec<(usize, u16)>> {
        for _ in 0..20 {
            let mut e = depart.to_vec();
            let pas = if self.cubes > 0 { 10 + a.borne(30) } else { 1 + a.borne(5) };
            for _ in 0..pas {
                let p = self.possibles(&e);
                e = self.appliquer(&e, &self.actes[p[a.borne(p.len())]]).unwrap();
            }
            if self.cubes > 0 {
                if let Some(x) = e.iter().position(|m| m & TENU != 0) {
                    let p = self.actes.iter().find(|y| GENRES[y.genre].nom == "poser" && y.objets[0] == x).unwrap();
                    e = self.appliquer(&e, p).unwrap();
                }
            }
            let faits: Vec<(usize, u16)> = e.iter().enumerate().flat_map(|(o, &m)| (0..NP).map(move |b| (o, 1u16 << b)).filter(move |f| m & f.1 != 0))
                .filter(|&(o, b)| !(self.objets[o] == Objet::Dossier(0) && b == DOSSIER)).collect();
            let but: Vec<(usize, u16)> = if self.cubes > 0 {
                faits.into_iter().filter(|f| f.1 == SUR).collect()
            } else {
                let nouveaux: Vec<_> = faits.iter().copied().filter(|f| depart[f.0] & f.1 == 0).collect();
                if nouveaux.is_empty() {
                    continue;
                }
                let choisi = nouveaux[a.borne(nouveaux.len())];
                faits.into_iter().filter(|f| *f == choisi || a.borne(3) == 0).collect()
            };
            if !but.is_empty() && !atteint(depart, &but) {
                return Some(but);
            }
        }
        None
    }

    /// Les actions essayées pour ce but : cubes, toutes ; shell, celles dont les fichiers sont nommés par le but.
    pub fn utiles(&self, but: &[(usize, u16)]) -> Vec<usize> {
        if self.cubes > 0 {
            return (0..self.actes.len()).collect();
        }
        let f: HashSet<usize> = but.iter().filter_map(|b| match self.objets[b.0] { Objet::Chemin(_, f) => Some(f), _ => None }).collect();
        (0..self.actes.len()).filter(|&i| self.actes[i].objets.iter().all(|&o| match self.objets[o] { Objet::Chemin(_, x) => f.contains(&x), _ => true })).collect()
    }
}

pub fn atteint(e: &[u16], but: &[(usize, u16)]) -> bool {
    but.iter().all(|&(o, p)| e[o] & p != 0)
}

/// FNV-1a sur des textes.
pub fn empreinte(noms: &[String]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for n in noms {
        for b in n.bytes().chain([0]) {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    h ^ (h >> 29)
}

/// Ce que le modèle voit d'un passage : le genre, les propriétés des objets touchés avant et après,
/// et quelques objets non touchés (pour la sonde).
#[derive(Clone, Debug)]
pub struct Passage {
    pub genre: usize,
    pub avant: Vec<u16>,
    pub apres: Vec<u16>,
    pub possibles: Vec<u16>,
    pub autres: Vec<(u16, u16)>,
}

// ——— Le modèle ———

pub const D: usize = 32;
pub const H: usize = 128;
const E: usize = ROLES * D + D;

#[derive(Clone)]
pub struct Modele {
    pub p: Vec<f32>,
}

const EF: usize = 0; // NP × D : vecteur de chaque propriété
const BE: usize = EF + NP * D; // D
const EA: usize = BE + D; // genres × D
const W1: usize = EA + GENRES.len() * D; // H × E
const B1: usize = W1 + H * E;
const W2: usize = B1 + H; // (ROLES·D) × H
const B2: usize = W2 + ROLES * D * H;
const DW: usize = B2 + ROLES * D; // NP × D : sonde
const DB: usize = DW + NP * D;
pub const FIN: usize = DB + NP;

fn sigmoide(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

impl Modele {
    pub fn neuf(graine: u64) -> Self {
        let mut a = Alea::new(graine);
        let mut p = vec![0.0f32; FIN];
        for (de, n, ech) in [(EF, NP * D, 0.3), (EA, GENRES.len() * D, 0.3), (W1, H * E, (6.0 / (E + H) as f32).sqrt()), (W2, ROLES * D * H, 0.1 * (6.0 / (H + ROLES * D) as f32).sqrt()), (DW, NP * D, 0.1)] {
            for v in &mut p[de..de + n] {
                *v = (a.reel() * 2.0 - 1.0) * ech;
            }
        }
        Modele { p }
    }

    /// Le vecteur d'un objet, d'après ses propriétés.
    pub fn encoder(&self, m: u16) -> Vec<f32> {
        let mut z = self.p[BE..BE + D].to_vec();
        for b in (0..NP).filter(|b| m >> b & 1 == 1) {
            for i in 0..D {
                z[i] += self.p[EF + b * D + i];
            }
        }
        z
    }

    fn passe(&self, genre: usize, zs: &[&[f32]]) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let mut x = vec![0.0f32; E];
        for (k, z) in zs.iter().enumerate() {
            x[k * D..(k + 1) * D].copy_from_slice(z);
        }
        x[ROLES * D..].copy_from_slice(&self.p[EA + genre * D..EA + (genre + 1) * D]);
        let h: Vec<f32> = (0..H).map(|j| (self.p[B1 + j] + self.p[W1 + j * E..W1 + (j + 1) * E].iter().zip(&x).map(|(a, b)| a * b).sum::<f32>()).max(0.0)).collect();
        let sortie = (0..zs.len() * D).map(|i| x[i] + self.p[B2 + i] + self.p[W2 + i * H..W2 + (i + 1) * H].iter().zip(&h).map(|(a, b)| a * b).sum::<f32>()).collect();
        (x, h, sortie)
    }

    /// Les vecteurs prédits des objets touchés.
    pub fn predire(&self, genre: usize, zs: &[&[f32]]) -> Vec<f32> {
        self.passe(genre, zs).2
    }

    /// La probabilité de chaque propriété.
    pub fn probas(&self, z: &[f32]) -> [f32; NP] {
        std::array::from_fn(|b| sigmoide(self.p[DB + b] + self.p[DW + b * D..DW + (b + 1) * D].iter().zip(z).map(|(a, b)| a * b).sum::<f32>()))
    }

    /// Les propriétés lues (parmi les possibles).
    pub fn lire(&self, z: &[f32], possibles: u16) -> u16 {
        self.probas(z).iter().enumerate().filter(|&(b, &p)| p >= 0.5 && possibles >> b & 1 == 1).map(|(b, _)| 1u16 << b).sum()
    }

    /// Un passage prédit exactement ?
    pub fn juste(&self, q: &Passage) -> bool {
        let z: Vec<Vec<f32>> = q.avant.iter().map(|&m| self.encoder(m)).collect();
        let s = self.predire(q.genre, &z.iter().map(|v| v.as_slice()).collect::<Vec<_>>());
        (0..q.avant.len()).all(|k| self.lire(&s[k * D..(k + 1) * D], q.possibles[k]) == q.apres[k])
    }

    fn sonde(&self, z: &[f32], vrai: u16, possibles: u16, dz: &mut [f32], g: &mut [f32]) -> f32 {
        let mut perte = 0.0;
        for b in (0..NP).filter(|b| possibles >> b & 1 == 1) {
            let o = DW + b * D;
            let l = self.p[DB + b] + self.p[o..o + D].iter().zip(z).map(|(a, b)| a * b).sum::<f32>();
            let y = (vrai >> b & 1) as f32;
            perte += l.max(0.0) - l * y + (1.0 + (-l.abs()).exp()).ln();
            let d = sigmoide(l) - y;
            g[DB + b] += d;
            for i in 0..D {
                g[o + i] += d * z[i];
                dz[i] += d * self.p[o + i];
            }
        }
        perte
    }

    fn retour_encodeur(&self, m: u16, dz: &[f32], g: &mut [f32]) {
        for i in 0..D {
            g[BE + i] += dz[i];
        }
        for b in (0..NP).filter(|b| m >> b & 1 == 1) {
            for i in 0..D {
                g[EF + b * D + i] += dz[i];
            }
        }
    }

    /// Ajoute le gradient d'un passage ; rend (perte de prédiction, perte de la sonde).
    /// `cibles` : les vecteurs d'après, tenus fixes (sans gradient pour la prédiction).
    fn gradient(&self, q: &Passage, cibles: &[Vec<f32>], g: &mut [f32]) -> (f32, f32) {
        let n = q.avant.len();
        let z: Vec<Vec<f32>> = q.avant.iter().map(|&m| self.encoder(m)).collect();
        let (x, h, s) = self.passe(q.genre, &z.iter().map(|v| v.as_slice()).collect::<Vec<_>>());
        let (mut perte, mut ps) = (0.0, 0.0);
        let mut dh = vec![0.0f32; H];
        let mut dx = vec![0.0f32; E];
        for i in 0..n * D {
            let e = s[i] - cibles[i / D][i % D];
            perte += e * e;
            let d = 2.0 * e;
            dx[i] += d;
            g[B2 + i] += d;
            let o = W2 + i * H;
            for j in 0..H {
                g[o + j] += d * h[j];
                dh[j] += d * self.p[o + j];
            }
        }
        for j in (0..H).filter(|&j| h[j] > 0.0) {
            g[B1 + j] += dh[j];
            let o = W1 + j * E;
            for i in 0..E {
                g[o + i] += dh[j] * x[i];
                dx[i] += dh[j] * self.p[o + i];
            }
        }
        for i in 0..D {
            g[EA + q.genre * D + i] += dx[ROLES * D + i];
        }
        for k in 0..n {
            let mut dz = dx[k * D..(k + 1) * D].to_vec();
            ps += self.sonde(&z[k], q.avant[k], q.possibles[k], &mut dz, g);
            self.retour_encodeur(q.avant[k], &dz, g);
        }
        for (m, pos) in q.apres.iter().copied().zip(q.possibles.iter().copied()).chain(q.autres.iter().copied()) {
            let mut dz = vec![0.0; D];
            ps += self.sonde(&self.encoder(m), m, pos, &mut dz, g);
            self.retour_encodeur(m, &dz, g);
        }
        (perte, ps)
    }

    /// Apprend (Adam, un cœur). Rend la perte de prédiction par époque.
    pub fn apprendre(&mut self, donnees: &[Passage], epoques: usize, graine: u64) -> Vec<f32> {
        let (mut m, mut v, mut g) = (vec![0.0f32; FIN], vec![0.0f32; FIN], vec![0.0f32; FIN]);
        let mut ordre: Vec<usize> = (0..donnees.len()).collect();
        let mut a = Alea::new(graine ^ 0xA5A5);
        let (mut t, mut pertes) = (0, vec![]);
        for _ in 0..epoques {
            for i in (1..ordre.len()).rev() {
                ordre.swap(i, a.borne(i + 1));
            }
            let mut somme = 0.0;
            for lot in ordre.chunks(32) {
                g.iter_mut().for_each(|x| *x = 0.0);
                for &k in lot {
                    let cibles: Vec<Vec<f32>> = donnees[k].apres.iter().map(|&m| self.encoder(m)).collect();
                    somme += self.gradient(&donnees[k], &cibles, &mut g).0;
                }
                t += 1;
                let (c1, c2) = (1.0 - 0.9f32.powi(t), 1.0 - 0.999f32.powi(t));
                for i in 0..FIN {
                    let gi = g[i] / lot.len() as f32;
                    m[i] = 0.9 * m[i] + 0.1 * gi;
                    v[i] = 0.999 * v[i] + 0.001 * gi * gi;
                    self.p[i] -= 2e-3 * (m[i] / c1) / ((v[i] / c2).sqrt() + 1e-8);
                }
            }
            pertes.push(somme / donnees.len() as f32);
        }
        pertes
    }

    pub fn en_octets(&self) -> Vec<u8> {
        b"POBJ1".iter().copied().chain(self.p.iter().flat_map(|v| v.to_le_bytes())).collect()
    }
}

// ——— La recherche (commune au modèle et au témoin exact) ———

/// Prédit l'effet d'une action sur les objets touchés. Un vecteur d'objet est un numéro.
pub trait Effet {
    fn depart(&mut self, m: u16) -> u32;
    fn apres(&mut self, genre: usize, ids: &[u32]) -> Vec<u32>;
    /// Propriétés lues, et le log de la probabilité de chacune.
    fn lu(&mut self, id: u32, possibles: u16) -> u16;
    fn note(&self, id: u32, prop: u16) -> f32;
}

/// Le modèle, avec mémoire des vecteurs déjà prédits (même objets, même action : même résultat).
pub struct Predit<'a> {
    modele: &'a Modele,
    vecteurs: Vec<(Vec<f32>, [f32; NP])>,
    departs: HashMap<u16, u32>,
    memoire: HashMap<(usize, Vec<u32>), Vec<u32>>,
}

impl<'a> Predit<'a> {
    pub fn nouveau(modele: &'a Modele) -> Self {
        Predit { modele, vecteurs: vec![], departs: HashMap::new(), memoire: HashMap::new() }
    }
    fn garder(&mut self, z: Vec<f32>) -> u32 {
        let p = self.modele.probas(&z);
        self.vecteurs.push((z, p));
        self.vecteurs.len() as u32 - 1
    }
}

impl Effet for Predit<'_> {
    fn depart(&mut self, m: u16) -> u32 {
        if let Some(&i) = self.departs.get(&m) {
            return i;
        }
        let i = self.garder(self.modele.encoder(m));
        self.departs.insert(m, i);
        i
    }
    fn apres(&mut self, genre: usize, ids: &[u32]) -> Vec<u32> {
        let cle = (genre, ids.to_vec());
        if let Some(v) = self.memoire.get(&cle) {
            return v.clone();
        }
        let s = self.modele.predire(genre, &ids.iter().map(|&i| self.vecteurs[i as usize].0.as_slice()).collect::<Vec<_>>());
        let v: Vec<u32> = s.chunks(D).map(|z| self.garder(z.to_vec())).collect();
        self.memoire.insert(cle, v.clone());
        v
    }
    fn lu(&mut self, id: u32, possibles: u16) -> u16 {
        self.vecteurs[id as usize].1.iter().enumerate().filter(|&(b, &p)| p >= 0.5 && possibles >> b & 1 == 1).map(|(b, _)| 1u16 << b).sum()
    }
    fn note(&self, id: u32, prop: u16) -> f32 {
        self.vecteurs[id as usize].1[prop.trailing_zeros() as usize].max(1e-6).ln()
    }
}

/// Le témoin : les règles exactes, sans modèle (numéro = propriétés).
pub struct Exact;

impl Effet for Exact {
    fn depart(&mut self, m: u16) -> u32 {
        m as u32
    }
    fn apres(&mut self, genre: usize, ids: &[u32]) -> Vec<u32> {
        ids.iter().zip(GENRES[genre].roles).map(|(&m, r)| ((m as u16 & !r.2) | r.1) as u32).collect()
    }
    fn lu(&mut self, id: u32, _: u16) -> u16 {
        id as u16
    }
    fn note(&self, id: u32, prop: u16) -> f32 {
        if id as u16 & prop != 0 { 0.0 } else { 1e-6f32.ln() }
    }
}

pub enum Decision {
    Plan(Vec<usize>),
    PasDePlan,
    PlansFaux,
}

/// Faisceau dans les vecteurs prédits, puis plan entier vérifié par les règles exactes.
/// Rend aussi le nombre de plans prédits refusés.
pub fn decider(w: &Monde, eff: &mut dyn Effet, depart: &[u16], but: &[(usize, u16)], faisceau: usize, horizon: usize) -> (Decision, usize) {
    struct Noeud {
        z: Vec<u32>,
        m: Etat,
        h: u64,
        plan: Vec<usize>,
        note: f32,
    }
    let cle = |o: usize, m: u16| Alea::new(((o as u64) << 16) | m as u64).suivant();
    let utiles = w.utiles(but);
    let z: Vec<u32> = depart.iter().map(|&m| eff.depart(m)).collect();
    let m: Etat = z.iter().enumerate().map(|(o, &i)| eff.lu(i, w.objets[o].possibles())).collect();
    let h = m.iter().enumerate().fold(0, |h, (o, &x)| h ^ cle(o, x));
    let note = but.iter().map(|&(o, p)| eff.note(z[o], p)).sum();
    let mut vus = HashSet::from([h]);
    let mut front = vec![Noeud { z, m, h, plan: vec![], note }];
    let mut trouves: Vec<Vec<usize>> = vec![];
    'fin: for _ in 0..horizon {
        // (note, nœud d'avant, action, nouveaux vecteurs, empreinte)
        let mut cand: Vec<(f32, usize, usize, Vec<u32>, u64)> = vec![];
        for (k, nd) in front.iter().enumerate() {
            for &i in &utiles {
                let a = &w.actes[i];
                if !w.possible(&nd.m, a) {
                    continue;
                }
                let ids: Vec<u32> = a.objets.iter().map(|&o| nd.z[o]).collect();
                let s = eff.apres(a.genre, &ids);
                let mut h = nd.h;
                let mut reste = true;
                for (&o, &id) in a.objets.iter().zip(&s) {
                    h ^= cle(o, nd.m[o]) ^ cle(o, eff.lu(id, w.objets[o].possibles()));
                }
                if !vus.insert(h) {
                    continue;
                }
                let mut note = nd.note;
                for &(o, p) in but {
                    let id = match a.objets.iter().position(|&x| x == o) {
                        Some(r) => {
                            note += eff.note(s[r], p) - eff.note(nd.z[o], p);
                            eff.lu(s[r], w.objets[o].possibles()) & p != 0
                        }
                        None => nd.m[o] & p != 0,
                    };
                    reste &= id;
                }
                if reste {
                    let mut plan = nd.plan.clone();
                    plan.push(i);
                    trouves.push(plan);
                    if trouves.len() >= 8 {
                        break 'fin;
                    }
                    continue;
                }
                cand.push((note, k, i, s, h));
            }
        }
        if cand.is_empty() {
            break;
        }
        // Un plan prédit (donc déjà trouvé au plus court) : on essaie avant d'aller plus loin.
        cand.sort_by(|a, b| b.0.total_cmp(&a.0));
        cand.truncate(faisceau);
        front = cand.into_iter().map(|(note, k, i, s, h)| {
            let nd = &front[k];
            let (mut z, mut m, mut plan) = (nd.z.clone(), nd.m.clone(), nd.plan.clone());
            for (&o, &id) in w.actes[i].objets.iter().zip(&s) {
                z[o] = id;
                m[o] = eff.lu(id, w.objets[o].possibles());
            }
            plan.push(i);
            Noeud { z, m, h, plan, note }
        }).collect();
        if trouves.iter().any(|p| w.verifier(depart, p, but)) {
            break;
        }
    }
    let mut refuses = 0;
    for p in trouves {
        if w.verifier(depart, &p, but) {
            return (Decision::Plan(p), refuses);
        }
        refuses += 1;
    }
    (if refuses == 0 { Decision::PasDePlan } else { Decision::PlansFaux }, refuses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pioupiou_jepa::jepa_action::{CUBES, SHELL, Univers};

    /// Les règles écrites ici donnent les mêmes états que l'univers du JEPA action installé.
    #[test]
    fn memes_regles_que_le_jepa_action() {
        let u = Univers::nouveau();
        let mut a = Alea::new(1);
        for (w, monde) in [(Monde::shell(4, 2), SHELL), (Monde::cubes(5), CUBES)] {
            let en_u = |e: &Etat| -> std::collections::BTreeSet<u16> { w.noms(e).iter().map(|n| u.numero(n).unwrap()).collect() };
            for _ in 0..200 {
                let mut e = w.depart(&mut a);
                for _ in 0..8 {
                    let p = w.possibles(&e);
                    let eu = en_u(&e);
                    let mut ici: Vec<_> = p.iter().map(|&i| en_u(&w.appliquer(&e, &w.actes[i]).unwrap())).collect();
                    let mut la: Vec<_> = u.possibles(monde, &eu).iter().map(|&i| u.appliquer(&eu, i).unwrap()).collect();
                    ici.sort();
                    la.sort();
                    assert_eq!(ici, la);
                    e = w.appliquer(&e, &w.actes[p[a.borne(p.len())]]).unwrap();
                }
            }
        }
    }

    /// Le gradient est celui des différences finies (cibles fixes).
    #[test]
    fn gradient_juste() {
        let m = Modele::neuf(3);
        let g7 = GENRES.iter().position(|g| g.nom == "mv").unwrap();
        let q = Passage { genre: g7, avant: vec![3, 4, 128], apres: vec![4, 9, 128], possibles: vec![0x7f, 0x7f, 0x180], autres: vec![(1024, 7168)] };
        let cibles: Vec<Vec<f32>> = q.apres.iter().map(|&x| m.encoder(x)).collect();
        let mut g = vec![0.0; FIN];
        m.gradient(&q, &cibles, &mut g);
        let perte = |m: &Modele| { let (a, b) = m.gradient(&q, &cibles, &mut vec![0.0; FIN]); (a + b) as f64 };
        for i in [EF + 1, EF + D + 2, BE + 3, EA + g7 * D + 4, W1 + 7, W1 + 3 * E + 130, W2 + 40 * H + 5, B2 + 3, B1 + 9, DW + 5, DB + 2] {
            let (mut p, mut n) = (m.clone(), m.clone());
            p.p[i] += 5e-3;
            n.p[i] -= 5e-3;
            let d = (perte(&p) - perte(&n)) / 1e-2;
            assert!((d - g[i] as f64).abs() < 0.02 + 0.03 * d.abs(), "{i} : {d} {}", g[i]);
        }
    }

    /// La recherche exacte ne rend que des plans vérifiés.
    #[test]
    fn plans_verifies() {
        let mut a = Alea::new(9);
        for w in [Monde::shell(8, 4), Monde::cubes(6)] {
            for _ in 0..10 {
                let e = w.depart(&mut a);
                let Some(b) = w.but(&e, &mut a) else { continue };
                if let Decision::Plan(p) = decider(&w, &mut Exact, &e, &b, 64, 24).0 {
                    assert!(w.verifier(&e, &p, &b));
                }
            }
        }
    }
}
