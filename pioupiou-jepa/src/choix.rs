// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Questions à choix (« Quelle est la cause ? A) … B) … », « Quelle suite est la plus
//! plausible ? A) … D) … ») : chaque option reçoit une note, apprise sur l'entraînement public
//! de COPA (cause, conséquence) et de SWAG (suite d'une scène), jamais sur les tâches de test.
//!
//! La note regarde : les mots de l'option (une suite bien formée), les paires « mot d'avant →
//! mot d'après » (le contexte puis l'option ; pour une cause, l'option puis le contexte : COPA
//! profite ainsi de ce que SWAG apprend sur l'enchaînement des actions), les mots partagés et
//! la proximité de sens (encodeur pré-entraîné). Pioupiou ne répond que si la meilleure option
//! est assez probable (seuil réglé sur une partie de l'entraînement mise de côté) ; sinon il
//! s'abstient.

use crate::preentrainement::{EncodeurSens, Sens};
use std::collections::HashSet;

const BITS: u32 = 20;
const H: usize = 1 << BITS;

/// Ce que demande la question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    Cause,
    Effet,
    Suite,
}

impl Sorte {
    fn rang(self) -> usize {
        match self {
            Sorte::Cause => 0,
            Sorte::Effet => 1,
            Sorte::Suite => 2,
        }
    }
    fn nom(self) -> &'static str {
        ["cause", "effet", "suite"][self.rang()]
    }
}

/// Une question à choix : le contexte, la sorte, les options (au moins deux), la bonne (si connue).
#[derive(Clone, Debug)]
pub struct Question {
    pub contexte: String,
    pub sorte: Sorte,
    pub options: Vec<String>,
    pub bonne: Option<usize>,
}

/// Lit « contexte… What was the CAUSE?\nA) …\nB) … » ; `None` si ce n'est pas une question à choix.
pub fn lire(texte: &str) -> Option<Question> {
    let mut options = Vec::new();
    let mut tete = Vec::new();
    for l in texte.lines() {
        let l = l.trim();
        let lettre = (b'A' + options.len() as u8) as char;
        if let Some(reste) = l.strip_prefix(&format!("{lettre})")).or_else(|| l.strip_prefix(&format!("{lettre}."))) {
            options.push(reste.trim().to_string());
        } else if options.is_empty() {
            tete.push(l);
        } else {
            return None;
        }
    }
    if options.len() < 2 || options.iter().any(String::is_empty) {
        return None;
    }
    let tete = tete.join(" ");
    let bas = tete.to_lowercase();
    let (sorte, motifs): (Sorte, &[&str]) = if bas.contains("cause") || bas.contains("pourquoi") {
        (Sorte::Cause, &["what was the cause?", "quelle était la cause ?", "quelle est la cause ?"])
    } else if ["effect", "result", "conséquence", "effet", "résultat"].iter().any(|m| bas.contains(m)) {
        (Sorte::Effet, &["what happened as a result?", "what was the effect?", "quel a été le résultat ?", "quelle a été la conséquence ?", "quelle est la conséquence ?"])
    } else if bas.contains("continuation") || bas.contains("plausible") || bas.contains("suite") {
        (Sorte::Suite, &["which continuation is the most plausible?", "quelle suite est la plus plausible ?"])
    } else {
        return None;
    };
    let mut contexte = tete.clone();
    for m in motifs {
        if let Some(i) = contexte.to_lowercase().find(m) {
            contexte.replace_range(i..i + m.len(), "");
        }
    }
    let contexte = contexte.split_whitespace().collect::<Vec<_>>().join(" ");
    (!contexte.is_empty()).then_some(Question { contexte, sorte, options, bonne: None })
}

const VIDES: &[&str] = &[
    "the", "a", "an", "of", "to", "and", "in", "on", "at", "is", "was", "are", "were", "be", "it", "its", "his", "her", "their", "he", "she", "they", "i", "my", "we", "our", "you",
    "your", "with", "for", "from", "as", "by", "that", "this", "then", "into", "up", "out", "s", "someone", "le", "la", "les", "un", "une", "des", "de", "du", "et", "il", "elle",
];

fn mots(t: &str) -> Vec<String> {
    t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect()
}

/// La racine grossière d'un mot (ses 5 premières lettres) : « walked », « walking » → « walki ».
fn racine(m: &str) -> String {
    m.chars().take(5).collect()
}

fn hacher(s: &str) -> u32 {
    (s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) as usize & (H - 1)) as u32
}

/// Les traits d'une option : indices (valeur 1) et quelques traits continus.
struct Traits {
    un: Vec<u32>,
    continus: Vec<(u32, f32)>,
}

fn traits(contexte: &str, sorte: Sorte, option: &str, cos: Option<f32>) -> Traits {
    let (mc, mo) = (mots(contexte), mots(option));
    let k = sorte.nom();
    let mut f: Vec<String> = vec![format!("biais{k}"), format!("long{k}{}", mo.len().min(30) / 3)];
    for m in &mo {
        f.push(format!("o{k}:{m}"));
    }
    for w in mo.windows(2) {
        f.push(format!("ob{k}:{} {}", w[0], w[1]));
    }
    let plein = |m: &Vec<String>| -> Vec<String> {
        let mut v: Vec<String> = m.iter().filter(|x| !VIDES.contains(&x.as_str())).map(|x| racine(x)).collect();
        v.dedup();
        v
    };
    let (pc, po) = (plein(&mc), plein(&mo));
    // L'ordre dans le temps : pour une cause, l'option vient avant le contexte.
    let (avant, apres) = if sorte == Sorte::Cause { (&po, &pc) } else { (&pc, &po) };
    for a in avant.iter().rev().take(12) {
        for b in apres.iter().take(10) {
            f.push(format!("x:{a}|{b}"));
        }
    }
    let sc: HashSet<&String> = pc.iter().collect();
    // Dans l'ordre de l'option (un HashSet changerait d'ordre d'une fois sur l'autre).
    let communs: Vec<&String> = po.iter().filter(|m| sc.contains(m)).collect();
    f.push(format!("commun{k}{}", communs.len().min(5)));
    for m in communs.iter().take(5) {
        f.push(format!("c{k}:{m}"));
    }
    let mut continus = Vec::new();
    if let Some(c) = cos {
        f.push(format!("cos{k}{}", (c * 10.0).round() as i32));
        continus.push((hacher(&format!("cosbrut{k}")), c));
    }
    Traits { un: f.iter().map(|s| hacher(s)).collect(), continus }
}

fn cosinus(e: &EncodeurSens, a: &str, b: &str) -> f32 {
    let (va, vb) = (e.sens(a), e.sens(b));
    let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    va.iter().zip(&vb).map(|(x, y)| x * y).sum::<f32>() / (n(&va) * n(&vb))
}

fn traits_question(q: &Question, sens: Option<&EncodeurSens>) -> Vec<Traits> {
    q.options.iter().map(|o| traits(&q.contexte, q.sorte, o, sens.map(|e| cosinus(e, &q.contexte, o)))).collect()
}

pub struct ClasseurChoix {
    w: Vec<f32>,
    /// Probabilité minimale de la meilleure option pour répondre, par sorte (cause, effet, suite).
    pub seuils: [f32; 3],
}

impl ClasseurChoix {
    fn note(&self, t: &Traits) -> f32 {
        t.un.iter().map(|&i| self.w[i as usize]).sum::<f32>() + t.continus.iter().map(|&(i, v)| self.w[i as usize] * v).sum::<f32>()
    }

    fn probas(&self, ts: &[Traits]) -> Vec<f32> {
        let s: Vec<f32> = ts.iter().map(|t| self.note(t)).collect();
        let max = s.iter().cloned().fold(f32::MIN, f32::max);
        let e: Vec<f32> = s.iter().map(|x| (x - max).exp()).collect();
        let z: f32 = e.iter().sum();
        e.iter().map(|x| x / z).collect()
    }

    /// La meilleure option et sa probabilité.
    pub fn meilleure(&self, q: &Question, sens: Option<&EncodeurSens>) -> (usize, f32) {
        let p = self.probas(&traits_question(q, sens));
        let i = (0..p.len()).max_by(|&a, &b| p[a].total_cmp(&p[b])).unwrap_or(0);
        (i, p[i])
    }

    /// La lettre de la bonne option, seulement si Pioupiou est assez sûr ; sinon `None`.
    pub fn repondre(&self, texte: &str, sens: Option<&EncodeurSens>) -> Option<char> {
        let q = lire(texte)?;
        let (i, p) = self.meilleure(&q, sens);
        (p >= self.seuils[q.sorte.rang()]).then(|| (b'A' + i as u8) as char)
    }

    /// Apprend sur des questions dont la bonne option est connue (softmax sur les options).
    /// `poids[i]` : combien de fois la question i compte par époque (COPA est petit).
    pub fn apprendre(questions: &[Question], poids: &[usize], sens: Option<&EncodeurSens>, epoques: usize) -> ClasseurChoix {
        let donnees: Vec<Vec<Traits>> = crate::parallele::en_parallele(questions, |q| traits_question(q, sens));
        let mut c = ClasseurChoix { w: vec![0.0; H], seuils: [1.1; 3] };
        let mut ordre: Vec<usize> = (0..questions.len()).flat_map(|i| std::iter::repeat_n(i, poids.get(i).copied().unwrap_or(1))).collect();
        let mut hasard = 0x9e37_79b9_7f4a_7c15u64;
        for ep in 0..epoques {
            for i in (1..ordre.len()).rev() {
                hasard ^= hasard << 13;
                hasard ^= hasard >> 7;
                hasard ^= hasard << 17;
                ordre.swap(i, (hasard % (i as u64 + 1)) as usize);
            }
            let pas = 0.1 / (1.0 + ep as f32 * 0.5);
            for &k in &ordre {
                let Some(y) = questions[k].bonne else { continue };
                let ts = &donnees[k];
                let p = c.probas(ts);
                for (o, t) in ts.iter().enumerate() {
                    let g = p[o] - f32::from(u8::from(o == y));
                    if g.abs() < 1e-4 {
                        continue;
                    }
                    for &i in &t.un {
                        let w = &mut c.w[i as usize];
                        *w -= pas * (g + 1e-6 * *w);
                    }
                    for &(i, v) in &t.continus {
                        c.w[i as usize] -= pas * g * v;
                    }
                }
            }
        }
        c
    }

    /// Règle le seuil de chaque sorte sur des questions mises de côté : le plus bas pour lequel
    /// les réponses données sont justes au moins à `precision` (au moins `min_reponses` réponses).
    /// Renvoie, par sorte, (justesse sans seuil, réponses données, justes).
    pub fn regler_seuils(&mut self, mises_de_cote: &[Question], sens: Option<&EncodeurSens>, precision: f32, min_reponses: usize) -> [(f32, usize, usize); 3] {
        let mut bilan = [(0.0, 0, 0); 3];
        for s in [Sorte::Cause, Sorte::Effet, Sorte::Suite] {
            let qs: Vec<&Question> = mises_de_cote.iter().filter(|q| q.sorte == s && q.bonne.is_some()).collect();
            let mut r: Vec<(f32, bool)> = crate::parallele::en_parallele(&qs, |q| {
                let (i, p) = self.meilleure(q, sens);
                (p, Some(i) == q.bonne)
            });
            r.sort_by(|a, b| b.0.total_cmp(&a.0));
            let justes_total = r.iter().filter(|x| x.1).count();
            let mut seuil = 1.1;
            let (mut donnees, mut justes, mut garde) = (0, 0, (0, 0));
            for (k, &(p, ok)) in r.iter().enumerate() {
                donnees += 1;
                justes += usize::from(ok);
                // Un seuil ne se place qu'entre deux probabilités différentes.
                let fin_de_palier = r.get(k + 1).is_none_or(|x| x.0 < p);
                if fin_de_palier && donnees >= min_reponses && justes as f32 >= precision * donnees as f32 {
                    seuil = p;
                    garde = (donnees, justes);
                }
            }
            self.seuils[s.rang()] = seuil;
            bilan[s.rang()] = (justes_total as f32 / r.len().max(1) as f32, garde.0, garde.1);
        }
        bilan
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PCHX1".to_vec();
        for s in self.seuils {
            o.extend(s.to_le_bytes());
        }
        for &x in &self.w {
            o.extend(crate::preentrainement::vers_f16(x).to_le_bytes());
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<ClasseurChoix, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..5) != Some(b"PCHX1".as_slice()) {
            return Err("fichier de classeur de choix inconnu".into());
        }
        let mut seuils = [0.0; 3];
        for (k, s) in seuils.iter_mut().enumerate() {
            *s = f32::from_le_bytes(o.get(5 + 4 * k..9 + 4 * k).ok_or("tronqué")?.try_into().unwrap());
        }
        let w: Vec<f32> = o[17..].chunks_exact(2).map(|c| crate::preentrainement::depuis_f16(u16::from_le_bytes([c[0], c[1]]))).collect();
        if w.len() != H {
            return Err("tronqué".into());
        }
        Ok(ClasseurChoix { w, seuils })
    }
}

/// Le classeur appris (`poids-preentraines/choix.bin`), s'il existe.
pub fn classeur() -> Option<&'static ClasseurChoix> {
    static C: std::sync::OnceLock<Option<ClasseurChoix>> = std::sync::OnceLock::new();
    C.get_or_init(|| std::fs::read(crate::dossier_poids().join("poids-preentraines/choix.bin")).ok().and_then(|o| ClasseurChoix::depuis_octets(&o).ok())).as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_questions_a_choix() {
        let q = lire("The man broke his toe. What was the CAUSE?\nA) He dropped a hammer on his foot.\nB) He got a hole in his sock.").unwrap();
        assert_eq!(q.sorte, Sorte::Cause);
        assert_eq!(q.contexte, "The man broke his toe.");
        assert_eq!(q.options.len(), 2);
        assert_eq!(lire("I poured water. What happened as a RESULT?\nA) It got wet.\nB) It got dry.").unwrap().sorte, Sorte::Effet);
        let q = lire("Which continuation is the most plausible? A man sits down.\nA) He eats.\nB) He flies.\nC) He sings.\nD) He sleeps.").unwrap();
        assert_eq!((q.sorte, q.options.len(), q.contexte.as_str()), (Sorte::Suite, 4, "A man sits down."));
        assert!(lire("Combien font 2 + 2 ?").is_none());
        assert!(lire("Choisis : A) rouge").is_none(), "une seule option");
    }

    #[test]
    fn apprend_et_s_abstient_sous_le_seuil() {
        // Petit monde inventé : « pluie » → « mouillé », « soleil » → « sec ».
        let mut qs = Vec::new();
        for k in 0..90 {
            let (c, bon, mauvais) = if k % 2 == 0 { ("It rained all day", "The street was wet", "The street was dry") } else { ("The sun shone all day", "The street was dry", "The street was wet") };
            let inverse = k % 3 == 0;
            let options = if inverse { vec![mauvais.to_string(), bon.to_string()] } else { vec![bon.to_string(), mauvais.to_string()] };
            qs.push(Question { contexte: format!("{c}."), sorte: Sorte::Effet, options, bonne: Some(usize::from(inverse)) });
        }
        let (apprises, de_cote) = qs.split_at(60);
        let mut c = ClasseurChoix::apprendre(apprises, &[], None, 10);
        let bilan = c.regler_seuils(de_cote, None, 0.95, 5);
        assert!(bilan[1].2 >= 5, "{bilan:?}");
        assert_eq!(c.repondre("It rained all day. What happened as a result?\nA) The street was dry.\nB) The street was wet.", None), Some('B'));
        // Une sorte sans questions mises de côté garde un seuil impossible : abstention.
        assert_eq!(c.repondre("It rained all day. What was the CAUSE?\nA) The street was dry.\nB) The street was wet.", None), None);
        let relu = ClasseurChoix::depuis_octets(&c.en_octets()).unwrap();
        assert_eq!(relu.seuils, c.seuils);
    }
}
