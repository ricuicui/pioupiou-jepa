// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Un classeur d'intentions appris sur des exemples (« réserve une table » → restaurant) :
//! régression logistique sur les mots, les paires de mots et le sens de la phrase (encodeur
//! pré-entraîné). Pioupiou apprend ainsi une liste d'intentions nouvelle sans réapprendre son
//! aiguilleur (bancs CLINC150, SNIPS, ATIS ; tâches ajoutées par l'utilisateur).
//!
//! Une demande dont la meilleure intention reste sous `seuil` est « hors domaine ».

use crate::preentrainement::{EncodeurSens, Sens};

/// Taille du hachage des mots et paires de mots.
const BITS: u32 = 15;
const H: usize = 1 << BITS;

pub struct ClasseurIntentions {
    pub etiquettes: Vec<String>,
    /// Dimension du sens (0 : sans encodeur).
    pub z: usize,
    /// Poids : `etiquettes.len()` lignes de `H + z + 1` (mots hachés, sens, biais).
    pub w: Vec<f32>,
    /// Au-dessous : hors domaine.
    pub seuil: f32,
}

fn mots(texte: &str) -> Vec<String> {
    texte.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|m| !m.is_empty()).map(String::from).collect()
}

fn hacher(s: &str) -> usize {
    (s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) as usize) & (H - 1)
}

/// Les traits d'une phrase : (indice, valeur), creux pour les mots, dense pour le sens.
fn traits(texte: &str, sens: Option<&EncodeurSens>, z: usize) -> Vec<(usize, f32)> {
    let m = mots(texte);
    let mut t: Vec<(usize, f32)> = Vec::with_capacity(2 * m.len() + z + 1);
    for w in &m {
        t.push((hacher(w), 1.0));
    }
    for p in m.windows(2) {
        t.push((hacher(&format!("{} {}", p[0], p[1])), 1.0));
    }
    let n = (t.len().max(1) as f32).sqrt();
    t.iter_mut().for_each(|x| x.1 /= n);
    // Les groupes de 3 lettres (« ^ma », « ais », « is$ ») : la langue, les fautes, les formes
    // d'un même mot (« rembourse », « remboursement »).
    let mut lettres: Vec<usize> = Vec::new();
    for w in &m {
        let c: Vec<char> = std::iter::once('^').chain(w.chars()).chain(std::iter::once('$')).collect();
        for g in c.windows(3) {
            lettres.push(hacher(&format!("#{}", g.iter().collect::<String>())));
        }
    }
    let nl = (lettres.len().max(1) as f32).sqrt();
    t.extend(lettres.into_iter().map(|i| (i, 1.0 / nl)));
    if let Some(e) = sens {
        // Encodeur double (24/11) : les classeurs d'intentions ont appris sur la 1re partie (256 nombres).
        let v = e.parties().map_or_else(|| e.sens(texte), |(premier, _)| premier.sens(texte));
        let norme = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        for (i, x) in v.iter().take(z).enumerate() {
            t.push((H + i, x / norme));
        }
    }
    t.push((H + z, 1.0));
    t
}

impl ClasseurIntentions {
    fn ligne(&self) -> usize {
        H + self.z + 1
    }

    fn scores(&self, t: &[(usize, f32)]) -> Vec<f32> {
        let l = self.ligne();
        let mut s: Vec<f32> = (0..self.etiquettes.len()).map(|c| t.iter().map(|&(i, v)| self.w[c * l + i] * v).sum()).collect();
        let max = s.iter().cloned().fold(f32::MIN, f32::max);
        let mut somme = 0.0;
        for x in s.iter_mut() {
            *x = (*x - max).exp();
            somme += *x;
        }
        s.iter_mut().for_each(|x| *x /= somme);
        s
    }

    /// L'intention la plus probable et sa probabilité.
    pub fn predire(&self, texte: &str, sens: Option<&EncodeurSens>) -> (String, f32) {
        let p = self.scores(&traits(texte, sens, self.z));
        let (i, &q) = p.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
        (self.etiquettes[i].clone(), q)
    }

    /// L'intention, ou `None` si elle reste sous le seuil (hors domaine).
    pub fn reconnaitre(&self, texte: &str, sens: Option<&EncodeurSens>) -> Option<String> {
        let (e, p) = self.predire(texte, sens);
        (p >= self.seuil).then_some(e)
    }

    /// Apprend sur des exemples (texte, intention) : descente de gradient, `epoques` passes.
    pub fn apprendre(exemples: &[(String, String)], sens: Option<&EncodeurSens>, epoques: usize) -> ClasseurIntentions {
        let mut etiquettes: Vec<String> = exemples.iter().map(|e| e.1.clone()).collect();
        etiquettes.sort();
        etiquettes.dedup();
        let z = sens.map_or(0, |e| e.sens("a").len());
        let mut c = ClasseurIntentions { etiquettes, z, w: Vec::new(), seuil: 0.0 };
        let l = c.ligne();
        c.w = vec![0.0; c.etiquettes.len() * l];
        let donnees: Vec<(Vec<(usize, f32)>, usize)> = exemples.iter().map(|(t, e)| (traits(t, sens, z), c.etiquettes.binary_search(e).unwrap())).collect();
        let mut ordre: Vec<usize> = (0..donnees.len()).collect();
        let mut hasard = 0x9e37_79b9_7f4a_7c15u64;
        for ep in 0..epoques {
            for i in (1..ordre.len()).rev() {
                hasard ^= hasard << 13;
                hasard ^= hasard >> 7;
                hasard ^= hasard << 17;
                ordre.swap(i, (hasard % (i as u64 + 1)) as usize);
            }
            let pas = 0.5 / (1.0 + ep as f32 * 0.3);
            for &k in &ordre {
                let (t, y) = &donnees[k];
                let p = c.scores(t);
                for (cl, &q) in p.iter().enumerate() {
                    let g = q - f32::from(u8::from(cl == *y));
                    if g.abs() < 1e-4 {
                        continue;
                    }
                    for &(i, v) in t {
                        c.w[cl * l + i] -= pas * g * v;
                    }
                }
            }
        }
        c
    }

    /// Choisit le seuil qui classe le mieux un jeu à part : exemples du domaine (texte,
    /// intention) et demandes hors domaine.
    pub fn regler_seuil(&mut self, dans: &[(String, String)], hors: &[String], sens: Option<&EncodeurSens>) {
        let pd: Vec<(bool, f32)> = dans.iter().map(|(t, e)| {
            let (p, q) = self.predire(t, sens);
            (p == *e, q)
        }).collect();
        let ph: Vec<f32> = hors.iter().map(|t| self.predire(t, sens).1).collect();
        // Précision équilibrée : le domaine et le hors-domaine comptent autant, quelle que soit
        // la taille de chaque jeu.
        let mut meilleur = (0.0, f64::MIN);
        for k in 0..100 {
            let s = k as f32 / 100.0;
            let dans_ok = pd.iter().filter(|(ok, q)| *ok && *q >= s).count() as f64 / pd.len().max(1) as f64;
            let hors_ok = ph.iter().filter(|&&q| q < s).count() as f64 / ph.len().max(1) as f64;
            let note = (dans_ok + hors_ok) / 2.0;
            if note > meilleur.1 {
                meilleur = (s, note);
            }
        }
        self.seuil = meilleur.0;
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PINT1".to_vec();
        o.extend((self.etiquettes.len() as u32).to_le_bytes());
        for e in &self.etiquettes {
            o.extend((e.len() as u32).to_le_bytes());
            o.extend(e.as_bytes());
        }
        o.extend((self.z as u32).to_le_bytes());
        o.extend(self.seuil.to_le_bytes());
        for &x in &self.w {
            o.extend(crate::preentrainement::vers_f16(x).to_le_bytes());
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<ClasseurIntentions, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..5) != Some(b"PINT1".as_slice()) {
            return Err("fichier de classeur d'intentions inconnu".into());
        }
        let mut i = 5;
        let u32_ = |i: &mut usize| -> Result<u32, String> {
            let v = o.get(*i..*i + 4).ok_or("fichier tronqué")?;
            *i += 4;
            Ok(u32::from_le_bytes(v.try_into().unwrap()))
        };
        let n = u32_(&mut i)? as usize;
        let mut etiquettes = Vec::with_capacity(n);
        for _ in 0..n {
            let l = u32_(&mut i)? as usize;
            etiquettes.push(String::from_utf8_lossy(o.get(i..i + l).ok_or("fichier tronqué")?).into_owned());
            i += l;
        }
        let z = u32_(&mut i)? as usize;
        let seuil = f32::from_bits(u32_(&mut i)?);
        let w: Vec<f32> = o[i..].chunks_exact(2).map(|c| crate::preentrainement::depuis_f16(u16::from_le_bytes([c[0], c[1]]))).collect();
        if w.len() != n * (H + z + 1) {
            return Err("fichier de classeur d'intentions tronqué".into());
        }
        Ok(ClasseurIntentions { etiquettes, z, w, seuil })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apprend_et_reconnait() {
        let ex: Vec<(String, String)> = [
            ("set an alarm for 7 am", "alarm"), ("wake me up at six", "alarm"), ("alarm at 8 tomorrow", "alarm"),
            ("what's the weather like", "weather"), ("will it rain today", "weather"), ("is it sunny in paris", "weather"),
            ("play some jazz", "music"), ("put on my playlist", "music"), ("play the latest song", "music"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let c = ClasseurIntentions::apprendre(&ex, None, 20);
        assert_eq!(c.predire("will it rain tomorrow", None).0, "weather");
        assert_eq!(c.predire("wake me at seven", None).0, "alarm");
        let o = c.en_octets();
        let d = ClasseurIntentions::depuis_octets(&o).unwrap();
        assert_eq!(d.predire("play some music", None).0, "music");
    }
}
