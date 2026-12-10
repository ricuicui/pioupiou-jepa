// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le JEPA traducteur français ↔ anglais (02/12, étape 1 : encodeur et prédicteur).
//!
//! - L'encodeur donne le sens z d'une phrase (français ou anglais) : traits hachés (mots, paires
//!   de mots, morceaux de 3 lettres ; nombres et noms propres partagés entre les deux langues),
//!   somme de vecteurs appris, une couche dense, puis z normé.
//! - Le prédicteur devine, à partir du sens de la phrase de départ, le sens de sa traduction :
//!   une matrice par sens (fr→en, en→fr), avec un raccourci (p = z + P z, normé).
//! - Apprentissage (`cargo run --release --bin apprendre_jepa_traducteur`) : contrastif sur des
//!   paires de phrases (la bonne traduction contre les autres du lot), uniquement sur le Mac.
//! - Pas de transformeur, pas de LLM. Les poids sont chiffrés par le coffre.
//!
//! Il ne traduit pas encore : les étapes 2 (gabarits et lexique) et 3 (traduire, puis vérifier)
//! viendront après l'accord de Tony.

use std::path::Path;

/// Taille de l'espace des traits hachés.
pub const BITS_TRAITS: u32 = 18;
pub const D: usize = 1 << BITS_TRAITS;
const MASQUE: u32 = (1 << BITS_TRAITS) - 1;

/// Les sortes de traits (rangées dans les 4 bits du haut de l'identifiant) et leur poids.
const POIDS_SORTE: [f32; 7] = [1.0, 0.8, 0.35, 0.2, 1.0, 1.0, 0.6];
const S_MOT: u32 = 0;
const S_PAIRE: u32 = 1;
const S_LETTRES: u32 = 2;
const S_LETTRES_COMMUNES: u32 = 3;
const S_NOMBRE: u32 = 4;
const S_NOM_PROPRE: u32 = 5;
const S_SIGNE: u32 = 6;

fn fnv(octets: &[&[u8]]) -> u32 {
    let mut h: u64 = 0xcbf29ce484222325;
    for o in octets {
        for &b in o.iter() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h ^= 0xff;
        h = h.wrapping_mul(0x100000001b3);
    }
    ((h >> 20) ^ h) as u32 & MASQUE
}

fn trait_(sorte: u32, parts: &[&[u8]]) -> u32 {
    (sorte << 28) | fnv(&[&[sorte as u8], parts.concat().as_slice()])
}

/// Les mots d'une phrase, tels qu'écrits (l'apostrophe reste collée au mot qui la précède : « l' »).
pub fn mots(texte: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    for c in texte.chars() {
        let c = if c == '’' { '\'' } else { c };
        if c.is_alphanumeric() || c == '-' && !cur.is_empty() {
            cur.push(c);
        } else if c == '\'' {
            cur.push(c);
            v.push(std::mem::take(&mut cur));
        } else {
            if !cur.is_empty() {
                v.push(std::mem::take(&mut cur));
            }
            if c == '?' || c == '!' {
                v.push(c.to_string());
            }
        }
    }
    if !cur.is_empty() {
        v.push(cur);
    }
    v
}

/// Les traits d'une phrase : identifiants (sorte dans les 4 bits du haut, case dans les 18 du bas).
pub fn traits(texte: &str, fr: bool) -> Vec<u32> {
    let l: &[u8] = if fr { b"f" } else { b"e" };
    let brut = mots(texte);
    let bas: Vec<String> = brut.iter().map(|m| m.to_lowercase()).collect();
    let mut t = Vec::with_capacity(bas.len() * 8);
    for (i, m) in bas.iter().enumerate() {
        if m == "?" || m == "!" {
            t.push(trait_(S_SIGNE, &[m.as_bytes()]));
            continue;
        }
        t.push(trait_(S_MOT, &[l, m.as_bytes()]));
        if m.chars().all(|c| c.is_ascii_digit()) {
            t.push(trait_(S_NOMBRE, &[m.as_bytes()]));
        } else if i > 0 && brut[i].chars().next().is_some_and(|c| c.is_uppercase()) {
            t.push(trait_(S_NOM_PROPRE, &[m.as_bytes()]));
        }
        let c: Vec<char> = format!("#{m}#").chars().collect();
        if c.len() >= 5 {
            for w in c.windows(3) {
                let s: String = w.iter().collect();
                t.push(trait_(S_LETTRES, &[l, s.as_bytes()]));
                t.push(trait_(S_LETTRES_COMMUNES, &[s.as_bytes()]));
            }
        }
    }
    let mut prec = "<d>".to_string();
    for m in bas.iter().chain(std::iter::once(&"<f>".to_string())) {
        t.push(trait_(S_PAIRE, &[l, prec.as_bytes(), b" ", m.as_bytes()]));
        prec = m.clone();
    }
    t
}

fn poids(id: u32) -> f32 {
    POIDS_SORTE[(id >> 28) as usize]
}

/// Les poids appris : encodeur (vecteurs des traits, couche dense) et prédicteurs.
pub struct Modele {
    pub e: usize,
    pub z: usize,
    /// D × e
    pub emb: Vec<f32>,
    /// z × e
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    /// pred[0] : fr → en, pred[1] : en → fr ; z × z chacun.
    pub pred: [Vec<f32>; 2],
}

/// Ce que garde le passage avant, pour le gradient.
pub struct Trace {
    pub traits: Vec<u32>,
    pub norme_n: f32,
    pub a: Vec<f32>,
    pub u_norme: f32,
    pub z: Vec<f32>,
}

fn normer(v: &mut [f32]) -> f32 {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    v.iter_mut().for_each(|x| *x /= n);
    n
}

impl Modele {
    pub fn nouveau(e: usize, z: usize, graine: u64) -> Modele {
        let mut s = graine | 1;
        let mut alea = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f32 / (1u64 << 53) as f32 * 2.0 - 1.0
        };
        let emb = (0..D * e).map(|_| alea() * 0.1).collect();
        let k = (3.0 / e as f32).sqrt();
        let w = (0..z * e).map(|_| alea() * k).collect();
        let pred = [(0..z * z).map(|_| alea() * 0.01).collect(), (0..z * z).map(|_| alea() * 0.01).collect()];
        Modele { e, z, emb, w, b: vec![0.0; z], pred }
    }

    /// Le sens d'une phrase, avec ce qu'il faut garder pour apprendre.
    pub fn encoder_traits(&self, traits: Vec<u32>) -> Trace {
        let (e, z) = (self.e, self.z);
        let somme: f32 = traits.iter().map(|&f| poids(f) * poids(f)).sum();
        let norme_n = somme.sqrt().max(1.0);
        let mut h = vec![0.0f32; e];
        for &f in &traits {
            let p = poids(f) / norme_n;
            let r = &self.emb[(f & MASQUE) as usize * e..][..e];
            h.iter_mut().zip(r).for_each(|(x, y)| *x += p * y);
        }
        let a: Vec<f32> = h.iter().map(|x| x.tanh()).collect();
        let mut u = self.b.clone();
        for (i, ui) in u.iter_mut().enumerate().take(z) {
            *ui += self.w[i * e..][..e].iter().zip(&a).map(|(x, y)| x * y).sum::<f32>();
        }
        let u_norme = normer(&mut u);
        Trace { traits, norme_n, a, u_norme, z: u }
    }

    pub fn sens(&self, phrase: &str, fr: bool) -> Vec<f32> {
        self.encoder_traits(traits(phrase, fr)).z
    }

    /// Le sens deviné de la traduction (sens 0 : fr → en, 1 : en → fr), normé, et la norme avant.
    pub fn predire(&self, zs: &[f32], sens: usize) -> (Vec<f32>, f32) {
        let z = self.z;
        let p = &self.pred[sens];
        let mut r: Vec<f32> = zs.to_vec();
        for (i, ri) in r.iter_mut().enumerate() {
            *ri += p[i * z..][..z].iter().zip(zs).map(|(x, y)| x * y).sum::<f32>();
        }
        let n = normer(&mut r);
        (r, n)
    }

    /// Le sens deviné de la traduction d'une phrase.
    pub fn sens_traduit(&self, phrase: &str, fr: bool) -> Vec<f32> {
        self.predire(&self.sens(phrase, fr), if fr { 0 } else { 1 }).0
    }

    // ——— Enregistrer, charger (toujours chiffré) ———

    pub fn octets(&self) -> Vec<u8> {
        let mut o = Vec::with_capacity(16 + 2 * (self.emb.len() + self.w.len() + 2 * self.z * self.z) + 4 * self.z);
        o.extend_from_slice(b"PJTRAD01");
        o.extend_from_slice(&(self.e as u32).to_le_bytes());
        o.extend_from_slice(&(self.z as u32).to_le_bytes());
        // Les vecteurs des traits en demi-précision, le reste en f32.
        for &x in &self.emb {
            o.extend_from_slice(&f32_vers_f16(x).to_le_bytes());
        }
        for v in [&self.w, &self.b, &self.pred[0], &self.pred[1]] {
            for &x in v.iter() {
                o.extend_from_slice(&x.to_le_bytes());
            }
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Option<Modele> {
        if o.len() < 16 || &o[..8] != b"PJTRAD01" {
            return None;
        }
        let e = u32::from_le_bytes(o[8..12].try_into().ok()?) as usize;
        let z = u32::from_le_bytes(o[12..16].try_into().ok()?) as usize;
        let mut p = 16;
        if o.len() != 16 + 2 * D * e + 4 * (z * e + z + 2 * z * z) {
            return None;
        }
        let emb = o[p..p + 2 * D * e].chunks_exact(2).map(|c| f16_vers_f32(u16::from_le_bytes([c[0], c[1]]))).collect();
        p += 2 * D * e;
        let mut lire = |n: usize| {
            let v: Vec<f32> = o[p..p + 4 * n].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
            p += 4 * n;
            v
        };
        let w = lire(z * e);
        let b = lire(z);
        let p0 = lire(z * z);
        let p1 = lire(z * z);
        Some(Modele { e, z, emb, w, b, pred: [p0, p1] })
    }

    pub fn enregistrer(&self, chemin: &Path) -> Result<(), String> {
        let chiffre = crate::coffre::chiffrer(&self.octets())?;
        std::fs::write(chemin, chiffre).map_err(|e| e.to_string())
    }

    pub fn charger(chemin: &Path) -> Option<Modele> {
        let o = std::fs::read(chemin).ok()?;
        Modele::depuis_octets(&crate::coffre::ouvrir(&o).ok()?)
    }
}

pub fn f32_vers_f16(x: f32) -> u16 {
    let b = x.to_bits();
    let signe = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let man = b & 0x7f_ffff;
    if exp <= 0 {
        if exp < -10 {
            return signe;
        }
        let m = (man | 0x80_0000) >> (1 - exp);
        return signe | ((m + 0x1000) >> 13) as u16;
    }
    if exp >= 31 {
        return signe | 0x7c00;
    }
    let v = ((exp as u32) << 10) | (man >> 13);
    signe | (v + ((man >> 12) & 1)) as u16
}

pub fn f16_vers_f32(h: u16) -> f32 {
    let signe = ((h & 0x8000) as u32) << 16;
    let exp = ((h >> 10) & 0x1f) as u32;
    let man = (h & 0x3ff) as u32;
    let b = if exp == 0 {
        if man == 0 {
            signe
        } else {
            let mut e = 127 - 15 + 1;
            let mut m = man;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            signe | ((e as u32) << 23) | ((m & 0x3ff) << 13)
        }
    } else if exp == 31 {
        signe | 0x7f80_0000 | (man << 13)
    } else {
        signe | ((exp + 127 - 15) << 23) | (man << 13)
    };
    f32::from_bits(b)
}

// ——— Apprentissage ———

/// Le gradient d'un lot : parties denses à plat, vecteurs des traits en liste creuse.
pub struct Gradient {
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    pub pred: [Vec<f32>; 2],
    /// (trait, gradient de h divisé par la norme, poids du trait)
    pub creux: Vec<(u32, f32, usize)>,
    pub dh: Vec<f32>,
}

impl Gradient {
    pub fn vide(m: &Modele) -> Gradient {
        Gradient { w: vec![0.0; m.z * m.e], b: vec![0.0; m.z], pred: [vec![0.0; m.z * m.z], vec![0.0; m.z * m.z]], creux: Vec::new(), dh: Vec::new() }
    }

    /// Ajoute le gradient d'un sens z (dz donné) en remontant l'encodeur.
    pub fn encodeur(&mut self, m: &Modele, t: &Trace, dz: &[f32]) {
        let (e, z) = (m.e, m.z);
        let zd: f32 = t.z.iter().zip(dz).map(|(a, b)| a * b).sum();
        let du: Vec<f32> = t.z.iter().zip(dz).map(|(zi, d)| (d - zi * zd) / t.u_norme).collect();
        let mut da = vec![0.0f32; e];
        for i in 0..z {
            if du[i] == 0.0 {
                continue;
            }
            self.b[i] += du[i];
            let wr = &m.w[i * e..][..e];
            let gr = &mut self.w[i * e..][..e];
            for k in 0..e {
                gr[k] += du[i] * t.a[k];
                da[k] += du[i] * wr[k];
            }
        }
        let debut = self.dh.len();
        self.dh.extend(da.iter().zip(&t.a).map(|(d, a)| d * (1.0 - a * a) / t.norme_n));
        for &f in &t.traits {
            self.creux.push((f, poids(f), debut));
        }
    }

    /// Le gradient du prédicteur ; renvoie dz de la source.
    pub fn predicteur(&mut self, m: &Modele, sens: usize, zs: &[f32], q: &[f32], n: f32, dq: &[f32]) -> Vec<f32> {
        let z = m.z;
        let qd: f32 = q.iter().zip(dq).map(|(a, b)| a * b).sum();
        let dr: Vec<f32> = q.iter().zip(dq).map(|(qi, d)| (d - qi * qd) / n).collect();
        let mut dz = dr.clone();
        let p = &m.pred[sens];
        let g = &mut self.pred[sens];
        for i in 0..z {
            let pr = &p[i * z..][..z];
            let gr = &mut g[i * z..][..z];
            for k in 0..z {
                gr[k] += dr[i] * zs[k];
                dz[k] += dr[i] * pr[k];
            }
        }
        dz
    }

    pub fn ajouter(&mut self, autre: Gradient) {
        for (a, b) in self.w.iter_mut().zip(&autre.w) {
            *a += b;
        }
        for (a, b) in self.b.iter_mut().zip(&autre.b) {
            *a += b;
        }
        for s in 0..2 {
            for (a, b) in self.pred[s].iter_mut().zip(&autre.pred[s]) {
                *a += b;
            }
        }
        let decal = self.dh.len();
        self.dh.extend_from_slice(&autre.dh);
        self.creux.extend(autre.creux.into_iter().map(|(f, p, d)| (f, p, d + decal)));
    }
}

/// Adagrad : une somme des carrés par poids.
pub struct Optimiseur {
    pub pas: f32,
    emb: Vec<f32>,
    w: Vec<f32>,
    b: Vec<f32>,
    pred: [Vec<f32>; 2],
}

impl Optimiseur {
    pub fn nouveau(m: &Modele, pas: f32) -> Optimiseur {
        Optimiseur { pas, emb: vec![0.0; D * m.e], w: vec![0.0; m.w.len()], b: vec![0.0; m.z], pred: [vec![0.0; m.z * m.z], vec![0.0; m.z * m.z]] }
    }

    fn pas_dense(pas: f32, p: &mut [f32], g: &[f32], acc: &mut [f32]) {
        for ((x, gi), a) in p.iter_mut().zip(g).zip(acc.iter_mut()) {
            *a += gi * gi;
            *x -= pas * gi / (a.sqrt() + 1e-8);
        }
    }

    pub fn appliquer(&mut self, m: &mut Modele, mut g: Gradient) {
        let e = m.e;
        Self::pas_dense(self.pas, &mut m.w, &g.w, &mut self.w);
        Self::pas_dense(self.pas, &mut m.b, &g.b, &mut self.b);
        for s in 0..2 {
            Self::pas_dense(self.pas, &mut m.pred[s], &g.pred[s], &mut self.pred[s]);
        }
        // Les vecteurs des traits : gradients d'un même trait additionnés, puis un pas.
        g.creux.sort_unstable_by_key(|x| x.0 & MASQUE);
        let mut somme = vec![0.0f32; e];
        let mut i = 0;
        while i < g.creux.len() {
            let f = g.creux[i].0 & MASQUE;
            somme.iter_mut().for_each(|x| *x = 0.0);
            while i < g.creux.len() && g.creux[i].0 & MASQUE == f {
                let (_, p, d) = g.creux[i];
                somme.iter_mut().zip(&g.dh[d..d + e]).for_each(|(s, h)| *s += p * h);
                i += 1;
            }
            let o = f as usize * e;
            Self::pas_dense(self.pas, &mut m.emb[o..o + e], &somme, &mut self.emb[o..o + e]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mots_et_traits() {
        assert_eq!(mots("L'homme est-il là ?"), vec!["L'", "homme", "est-il", "là", "?"]);
        let t = traits("Paul arrive à 8 heures.", true);
        assert!(t.iter().any(|&f| f >> 28 == S_NOMBRE));
        assert!(!t.is_empty());
    }

    #[test]
    fn demi_precision() {
        for x in [0.0f32, 1.0, -0.5, 0.0123, 3.75, -1e-5] {
            assert!((f16_vers_f32(f32_vers_f16(x)) - x).abs() <= x.abs() * 1e-3 + 1e-6, "{x}");
        }
    }
}

/// Le JEPA traducteur installé (`poids-preentraines/jepa-traducteur/encodeur.bin`), chargé une fois ;
/// `None` s'il n'est pas là. Le traducteur s'en sert pour départager ses candidats (`Poids::jepa_traducteur`).
pub fn installe() -> Option<&'static Modele> {
    static M: std::sync::OnceLock<Option<Modele>> = std::sync::OnceLock::new();
    M.get_or_init(|| Modele::charger(&crate::dossier_poids().join("poids-preentraines/jepa-traducteur/encodeur.bin"))).as_ref()
}

/// L'interrupteur du JEPA traducteur (02/12) : branché par défaut ; `PIOUPIOU_DEBRANCHER=traducteur` au
/// lancement, ou [`brancher`] à chaud, le coupe. Coupé, le traducteur choisit sans lui.
static DEBRANCHE: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();

fn interrupteur() -> &'static std::sync::atomic::AtomicBool {
    DEBRANCHE.get_or_init(|| {
        let lu = std::env::var("PIOUPIOU_DEBRANCHER").unwrap_or_default().to_lowercase();
        std::sync::atomic::AtomicBool::new(lu.split([',', ' ']).any(|x| x.trim() == "traducteur"))
    })
}

/// Branche (`true`) ou coupe (`false`) le JEPA traducteur, à chaud.
pub fn brancher(oui: bool) {
    interrupteur().store(!oui, std::sync::atomic::Ordering::Relaxed);
}

/// Le JEPA traducteur est-il branché ?
pub fn est_branche() -> bool {
    !interrupteur().load(std::sync::atomic::Ordering::Relaxed)
}
