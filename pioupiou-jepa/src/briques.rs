// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Briques communes aux JEPA (reprises de l'ancien JEPA graine, absent de la version open source) :
//! découpe en jetons, minuscules sans accents, hachage, classeur linéaire, sens de mots, cosinus,
//! poids creux, petit hasard reproductible. Le JEPA sécurité s'en sert.

/// Taille du sens.
pub const Z: usize = 64;


/// Le petit générateur de hasard (xorshift), pour des exemples reproductibles.
pub struct Alea(pub u64);

impl Alea {
    pub fn suivant(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn sous(&mut self, n: usize) -> usize {
        (self.suivant() % n.max(1) as u64) as usize
    }
    pub fn choisir<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.sous(v.len())]
    }
    pub fn reel(&mut self) -> f32 {
        (self.suivant() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// La part : l'apprentissage ou le contrôle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Apprentissage,
    Controle,
}


// ——— Les jetons ———

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Mot,
    Nombre,
    Signe,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Jeton {
    pub texte: String,
    pub genre: Genre,
}

/// Coupe l'idée en mots (« d' » et « l' » à part, « e-mail » entier), nombres (« 1,08 ») et signes.
pub fn jetons(texte: &str) -> Vec<Jeton> {
    let c: Vec<char> = texte.chars().collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let x = c[i];
        if x.is_whitespace() {
            i += 1;
        } else if x.is_alphabetic() {
            let mut j = i + 1;
            while j < c.len() {
                if c[j].is_alphanumeric() {
                    j += 1;
                } else if c[j] == '-' && j + 1 < c.len() && c[j + 1].is_alphabetic() {
                    j += 2;
                } else if (c[j] == '\'' || c[j] == '’') && j + 1 < c.len() && c[j + 1].is_alphabetic() && j - i <= 2 {
                    // « l'idée » → « l' » + « idée » ; « aujourd'hui » reste entier plus bas.
                    j += 1;
                    break;
                } else {
                    break;
                }
            }
            v.push(Jeton { texte: c[i..j].iter().collect::<String>().replace('’', "'"), genre: Genre::Mot });
            i = j;
        } else if x.is_ascii_digit() {
            let mut j = i + 1;
            while j < c.len() && (c[j].is_ascii_digit() || ((c[j] == ',' || c[j] == '.') && j + 1 < c.len() && c[j + 1].is_ascii_digit())) {
                j += 1;
            }
            v.push(Jeton { texte: c[i..j].iter().collect(), genre: Genre::Nombre });
            i = j;
        } else {
            v.push(Jeton { texte: x.to_string(), genre: Genre::Signe });
            i += 1;
        }
    }
    v
}

/// Minuscules, sans accents : « Télé » → « tele ».
pub fn plat(t: &str) -> String {
    t.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            '’' => '\'',
            c => c,
        })
        .collect()
}

pub(crate) fn hacher(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

// ——— Le classeur linéaire (traits hachés) ———

/// Un classeur linéaire sur des traits hachés : un poids par trait et par classe.
#[derive(Clone)]
pub struct Classeur {
    pub d: usize,
    pub c: usize,
    pub w: Vec<f32>,
}

impl Classeur {
    pub fn nouveau(d: usize, c: usize) -> Self {
        Classeur { d, c, w: vec![0.0; d * c] }
    }

    pub fn probas(&self, traits: &[u32]) -> Vec<f32> {
        let mut s = vec![0.0f32; self.c];
        for &t in traits {
            let base = t as usize * self.c;
            for (k, x) in s.iter_mut().enumerate() {
                *x += self.w[base + k];
            }
        }
        let m = s.iter().cloned().fold(f32::MIN, f32::max);
        let mut z = 0.0;
        for x in &mut s {
            *x = (*x - m).exp();
            z += *x;
        }
        s.iter_mut().for_each(|x| *x /= z);
        s
    }

    pub fn apprendre(&mut self, traits: &[u32], juste: usize, pas: f32) {
        let p = self.probas(traits);
        for &t in traits {
            let base = t as usize * self.c;
            for (k, pk) in p.iter().enumerate() {
                let g = pk - if k == juste { 1.0 } else { 0.0 };
                self.w[base + k] -= pas * g;
            }
        }
    }
}

/// Le sens cible de quelques mots de plan (encodeur cible gelé).
pub fn sens_mots(mots: &[String]) -> Vec<f32> {
    let mut v = vec![0.0f32; Z];
    for mot in mots {
        let mut a = Alea(hacher(mot) | 1);
        for x in v.iter_mut() {
            // Somme de quatre tirages : presque une loi normale.
            *x += (0..4).map(|_| a.reel() - 0.5).sum::<f32>();
        }
    }
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    v.iter_mut().for_each(|x| *x /= n);
    v
}


pub fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    ab / (aa.sqrt() * bb.sqrt()).max(1e-9)
}

/// Majuscule au premier caractère, sans toucher au reste (« prix TTC » → « Prix TTC »).
pub fn majuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ——— Poids creux ———

pub(crate) fn ecrire_creux(o: &mut Vec<u8>, w: &[f32], seuil: f32) {
    let gardes: Vec<(u32, f32)> = w.iter().enumerate().filter(|(_, x)| x.abs() >= seuil).map(|(i, x)| (i as u32, *x)).collect();
    o.extend((w.len() as u32).to_le_bytes());
    o.extend((gardes.len() as u32).to_le_bytes());
    for (i, x) in gardes {
        o.extend(i.to_le_bytes());
        // bf16 : les 16 bits hauts du f32.
        o.extend(((x.to_bits() >> 16) as u16).to_le_bytes());
    }
}

pub(crate) fn lire_u32(o: &[u8], i: &mut usize) -> Option<u32> {
    let b = o.get(*i..*i + 4)?;
    *i += 4;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub(crate) fn lire_creux(o: &[u8], i: &mut usize) -> Option<Vec<f32>> {
    let n = lire_u32(o, i)? as usize;
    let k = lire_u32(o, i)? as usize;
    if n > 1 << 26 || k > n {
        return None;
    }
    let mut w = vec![0.0f32; n];
    for _ in 0..k {
        let j = lire_u32(o, i)? as usize;
        let b = o.get(*i..*i + 2)?;
        *i += 2;
        *w.get_mut(j)? = f32::from_bits(u32::from(u16::from_le_bytes([b[0], b[1]])) << 16);
    }
    Some(w)
}
