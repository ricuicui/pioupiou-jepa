// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Repérer les noms propres d'une phrase (personnes, organisations, lieux, divers) : un
//! étiqueteur appris (perceptron moyenné, de gauche à droite) sur des phrases annotées
//! (CoNLL-2003). Traits : le mot, sa forme (majuscules, chiffres), son début et sa fin, les mots
//! voisins et l'étiquette précédente.

use std::collections::HashMap;

/// Les étiquettes (schéma BIO).
pub const ETIQUETTES: [&str; 9] = ["O", "B-PER", "I-PER", "B-ORG", "I-ORG", "B-LOC", "I-LOC", "B-MISC", "I-MISC"];
const K: usize = ETIQUETTES.len();

#[derive(Default)]
pub struct Etiqueteur {
    pub w: HashMap<String, [f32; K]>,
}

fn forme(m: &str) -> String {
    let mut f = String::new();
    for c in m.chars() {
        let x = if c.is_uppercase() { 'X' } else if c.is_lowercase() { 'x' } else if c.is_ascii_digit() { 'd' } else { c };
        if !f.ends_with(x) {
            f.push(x);
        }
    }
    f
}

fn traits(mots: &[String], i: usize, avant: usize, avant2: usize) -> Vec<String> {
    let m = &mots[i];
    let bas = m.to_lowercase();
    let c: Vec<char> = bas.chars().collect();
    let pref = |n: usize| c.iter().take(n).collect::<String>();
    let suff = |n: usize| c.iter().rev().take(n).collect::<Vec<_>>().into_iter().rev().collect::<String>();
    let voisin = |d: isize| -> String {
        let j = i as isize + d;
        if j < 0 { "<d>".into() } else if j as usize >= mots.len() { "<f>".into() } else { mots[j as usize].to_lowercase() }
    };
    let forme_voisin = |d: isize| -> String {
        let j = i as isize + d;
        if j < 0 || j as usize >= mots.len() { "<b>".into() } else { forme(&mots[j as usize]) }
    };
    vec![
        "biais".into(),
        format!("m={bas}"),
        format!("f={}", forme(m)),
        format!("p3={}", pref(3)),
        format!("s3={}", suff(3)),
        format!("s2={}", suff(2)),
        format!("p-1={}", voisin(-1)),
        format!("p+1={}", voisin(1)),
        format!("p-2={}", voisin(-2)),
        format!("p+2={}", voisin(2)),
        format!("f-1={}", forme_voisin(-1)),
        format!("f+1={}", forme_voisin(1)),
        format!("e-1={}", ETIQUETTES[avant]),
        format!("e-2e-1={}{}", ETIQUETTES[avant2], ETIQUETTES[avant]),
        format!("e-1m={}{bas}", ETIQUETTES[avant]),
        format!("debut={}", u8::from(i == 0)),
        format!("maj_debut={}{}", u8::from(i == 0), u8::from(m.chars().next().is_some_and(char::is_uppercase))),
        format!("m-1m={} {bas}", voisin(-1)),
    ]
}

impl Etiqueteur {
    fn noter(&self, t: &[String]) -> [f32; K] {
        let mut s = [0f32; K];
        for x in t {
            if let Some(w) = self.w.get(x) {
                for k in 0..K {
                    s[k] += w[k];
                }
            }
        }
        s
    }

    /// Les étiquettes d'une phrase (mots séparés).
    pub fn etiqueter(&self, mots: &[String]) -> Vec<usize> {
        let mut e = Vec::with_capacity(mots.len());
        for i in 0..mots.len() {
            let (a, a2) = (if i > 0 { e[i - 1] } else { 0 }, if i > 1 { e[i - 2] } else { 0 });
            let s = self.noter(&traits(mots, i, a, a2));
            let mut k = (0..K).max_by(|&x, &y| s[x].total_cmp(&s[y])).unwrap();
            // Un I- sans B- ou I- du même type avant devient un B-.
            if ETIQUETTES[k].starts_with("I-") && !(i > 0 && e[i - 1] != 0 && ETIQUETTES[e[i - 1]][2..] == ETIQUETTES[k][2..]) {
                k -= 1;
            }
            e.push(k);
        }
        e
    }

    /// Les noms d'une phrase : (type, texte), « PER », « ORG », « LOC », « MISC ».
    pub fn noms(&self, phrase: &str) -> Vec<(String, String)> {
        let mots: Vec<String> = phrase.split_whitespace().map(String::from).collect();
        let e = self.etiqueter(&mots);
        let mut r: Vec<(String, String)> = Vec::new();
        for (i, &k) in e.iter().enumerate() {
            let t = ETIQUETTES[k];
            if let Some(ty) = t.strip_prefix("B-") {
                r.push((ty.to_string(), mots[i].clone()));
            } else if t.starts_with("I-")
                && let Some(d) = r.last_mut()
            {
                d.1.push(' ');
                d.1.push_str(&mots[i]);
            }
        }
        r
    }

    /// Apprend sur des phrases annotées (mots, étiquettes) : perceptron moyenné.
    pub fn apprendre(phrases: &[(Vec<String>, Vec<usize>)], epoques: usize, afficher: &dyn Fn(&str)) -> Etiqueteur {
        let mut et = Etiqueteur::default();
        let mut somme: HashMap<String, [f32; K]> = HashMap::new();
        let mut c = 1f32;
        let mut ordre: Vec<usize> = (0..phrases.len()).collect();
        let mut hasard = 0x2545_f491_4f6c_dd1du64;
        for ep in 0..epoques {
            for i in (1..ordre.len()).rev() {
                hasard ^= hasard << 13;
                hasard ^= hasard >> 7;
                hasard ^= hasard << 17;
                ordre.swap(i, (hasard % (i as u64 + 1)) as usize);
            }
            let (mut justes, mut total) = (0, 0);
            for &p in &ordre {
                let (mots, vraies) = &phrases[p];
                let mut predites: Vec<usize> = Vec::with_capacity(mots.len());
                for i in 0..mots.len() {
                    // Le contexte : les étiquettes prédites (comme à l'usage).
                    let (a, a2) = (if i > 0 { predites[i - 1] } else { 0 }, if i > 1 { predites[i - 2] } else { 0 });
                    let t = traits(mots, i, a, a2);
                    let s = et.noter(&t);
                    let k = (0..K).max_by(|&x, &y| s[x].total_cmp(&s[y])).unwrap();
                    let y = vraies[i];
                    if k != y {
                        for x in &t {
                            let w = et.w.entry(x.clone()).or_insert([0.0; K]);
                            w[y] += 1.0;
                            w[k] -= 1.0;
                            let sm = somme.entry(x.clone()).or_insert([0.0; K]);
                            sm[y] += c;
                            sm[k] -= c;
                        }
                    } else {
                        justes += 1;
                    }
                    total += 1;
                    predites.push(k);
                    c += 1.0;
                }
            }
            afficher(&format!("  époque {} : {:.1} % des mots bien étiquetés", ep + 1, 100.0 * justes as f64 / total as f64));
        }
        for (x, w) in et.w.iter_mut() {
            if let Some(sm) = somme.get(x) {
                for k in 0..K {
                    w[k] -= sm[k] / c;
                }
            }
        }
        et.w.retain(|_, w| w.iter().any(|x| x.abs() > 1e-3));
        et
    }

    /// Les poids en octets (f16) : « PNOM1 », nombre de traits, puis chaque trait et ses 9 poids.
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PNOM1".to_vec();
        o.extend((self.w.len() as u32).to_le_bytes());
        for (x, w) in &self.w {
            o.extend((x.len() as u16).to_le_bytes());
            o.extend(x.as_bytes());
            for &v in w {
                o.extend(crate::preentrainement::vers_f16(v).to_le_bytes());
            }
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Etiqueteur, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..5) != Some(b"PNOM1".as_slice()) {
            return Err("fichier d'étiqueteur inconnu".into());
        }
        let n = u32::from_le_bytes(o.get(5..9).ok_or("tronqué")?.try_into().unwrap()) as usize;
        let mut i = 9;
        let mut w = HashMap::with_capacity(n);
        for _ in 0..n {
            let l = u16::from_le_bytes(o.get(i..i + 2).ok_or("tronqué")?.try_into().unwrap()) as usize;
            i += 2;
            let x = String::from_utf8_lossy(o.get(i..i + l).ok_or("tronqué")?).into_owned();
            i += l;
            let mut v = [0f32; K];
            for (k, vk) in v.iter_mut().enumerate() {
                let b = o.get(i + 2 * k..i + 2 * k + 2).ok_or("tronqué")?;
                *vk = crate::preentrainement::depuis_f16(u16::from_le_bytes([b[0], b[1]]));
            }
            i += 2 * K;
            w.insert(x, v);
        }
        Ok(Etiqueteur { w })
    }
}

/// L'étiqueteur appris (`poids-preentraines/noms.bin`), s'il existe.
pub fn etiqueteur() -> Option<&'static Etiqueteur> {
    static E: std::sync::OnceLock<Option<Etiqueteur>> = std::sync::OnceLock::new();
    E.get_or_init(|| std::fs::read(crate::dossier_poids().join("poids-preentraines/noms.bin")).ok().and_then(|o| Etiqueteur::depuis_octets(&o).ok())).as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apprend_des_noms() {
        let p = |m: &str, e: &[usize]| (m.split_whitespace().map(String::from).collect::<Vec<_>>(), e.to_vec());
        let phrases: Vec<(Vec<String>, Vec<usize>)> = (0..30)
            .flat_map(|_| {
                [
                    p("Peter Blackburn visited Paris .", &[1, 2, 0, 5, 0]),
                    p("The EU met in Brussels .", &[0, 3, 0, 0, 5, 0]),
                    p("Marie Curie lives in Lyon .", &[1, 2, 0, 0, 5, 0]),
                ]
            })
            .collect();
        let e = Etiqueteur::apprendre(&phrases, 5, &|_| {});
        let n = e.noms("Peter Blackburn visited Lyon .");
        assert!(n.contains(&("PER".into(), "Peter Blackburn".into())), "{n:?}");
        let r = Etiqueteur::depuis_octets(&e.en_octets()).unwrap();
        assert_eq!(r.noms("Marie Curie lives in Paris ."), e.noms("Marie Curie lives in Paris ."));
    }
}
