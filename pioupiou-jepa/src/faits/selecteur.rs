// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! JEPA sélecteur (10/12) : choisir la réponse d'une question ouverte parmi les candidats du livre de culture.
//!
//! Le vote compte des voix ; le sélecteur lit, pour chaque candidat, les phrases où il paraît : disent-elles la même
//! chose que la question ? Leur sens (JEPA intuition) ressemble-t-il à celui de la question, et le candidat à la réponse
//! prédite ? Un petit prédicteur appris (une couche cachée) en tire une note ; la meilleure gagne.
//!
//! Appris par `examples/selecteur_apprendre.rs` sur des questions *train* que l'intuition n'a jamais vues.
//! Coupé par PIOUPIOU_SANS_SELECTEUR.
use super::{Genre, Livre, anglais, genre, mots, nombre_en_lettres, norm, racine_commune, vide};
use crate::intuition::{Intuition, dot, traits};
use std::sync::OnceLock;

/// Traits d'un candidat, couche cachée, candidats lus, passages lus.
pub const T: usize = 30;
pub const H: usize = 24;
const LUS: usize = 80;
const PASSAGES: usize = 40;

/// Un candidat lu : son texte et ses traits.
pub type Lu = (String, [f32; T]);

/// Les candidats de la question et ce que disent les phrases où ils paraissent.
pub fn lire(l: &Livre, i: &Intuition, q: &str) -> Vec<Lu> {
    let (mut v, ps, textes) = l.votes_et_passages(q);
    let somme: f32 = v.iter().take(super::CANDIDATS).map(|x| x.1).sum::<f32>().max(1e-6);
    v.truncate(LUS);
    if v.is_empty() {
        return Vec::new();
    }
    let g = genre(q);
    let nq = norm(q);
    let qm: Vec<(String, f32)> = mots(&nq).iter().map(|x| x.1.to_string()).filter(|m| !vide(m)).map(|m| { let w = l.idf(&m).max(0.1); (m, w) }).collect();
    let poids_q: f32 = qm.iter().map(|x| x.1).sum::<f32>().max(1e-6);
    let sens_q = i.encoder_traits(&traits(q));
    let predit = i.predire(&sens_q);
    let top = ps.first().map_or(1.0, |x| x.1).max(1e-6);

    // La sorte demandée (« which city », « quelle est la planète ») : les deux premiers mots pleins après le mot
    // interrogatif, et les passages où ils paraissent.
    let sortes: Vec<(f32, std::collections::HashSet<u32>)> = if matches!(g, Genre::Nombre | Genre::Annee) {
        Vec::new()
    } else {
        let m: Vec<&str> = mots(&nq).iter().map(|x| x.1).collect();
        m.iter()
            .position(|x| ["which", "what", "quel", "quelle", "quels", "quelles"].contains(x))
            .map(|k| m[k + 1..].iter().filter(|x| !vide(x)).take(2).map(|x| { let e: std::collections::HashSet<u32> = l.liste(x).into_iter().collect(); (e.len() as f32 / l.n() as f32, e) }).collect())
            .unwrap_or_default()
    };
    // Les phrases des passages : mots normalisés, majuscules, part de la question qu'elles disent, sens.
    struct Phrase { passage: usize, rang: usize, mots: Vec<String>, maj: Vec<bool>, dite: f32, places: Vec<usize>, sens: f32 }
    let mut phrases: Vec<Phrase> = Vec::new();
    for (k, (p, _)) in ps.iter().take(PASSAGES).enumerate() {
        let t = &textes[p];
        let ms = mots(t);
        let mut debut = 0;
        let mut rang = 0;
        for j in 0..ms.len() {
            let fin = j + 1 == ms.len() || {
                let e = &t[ms[j].0 + ms[j].1.len()..ms[j + 1].0];
                e.contains('\n') || (e.contains(['.', '!', '?', ';']) && ms[j].1.chars().count() > 1 && e.contains(' '))
            };
            if !fin {
                continue;
            }
            let m: Vec<String> = ms[debut..=j].iter().map(|x| norm(x.1)).collect();
            let places: Vec<usize> = (0..m.len()).filter(|&a| qm.iter().any(|x| racine_commune(&x.0, &m[a]))).collect();
            let dite = qm.iter().filter(|x| m.iter().any(|y| racine_commune(&x.0, y))).map(|x| x.1).sum::<f32>() / poids_q;
            let sens = dot(&sens_q, &i.encoder_traits(&traits(&t[ms[debut].0..ms[j].0 + ms[j].1.len()])));
            phrases.push(Phrase { passage: k, rang, maj: ms[debut..=j].iter().map(|x| x.1.chars().next().is_some_and(char::is_uppercase)).collect(), mots: m, dite, places, sens });
            debut = j + 1;
            rang += 1;
        }
    }
    v.iter()
        .enumerate()
        .map(|(rang, (cle, voix, texte))| {
            let c: Vec<&str> = cle.split(' ').collect();
            let val: Option<u32> = (g == Genre::Nombre).then(|| cle.parse().ok()).flatten();
            let mut vus = std::collections::HashSet::new();
            let (mut n, mut maj, mut dite, mut passage_dit, mut sens, mut total, mut premier, mut pres, mut debut, mut attente) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, -1.0f32, 0.0f32, PASSAGES, 1.0f32, 0.0f32, -1.0f32);
            for f in &phrases {
                let ou = (0..(f.mots.len() + 1).saturating_sub(c.len())).find(|&a| match val {
                    Some(x) => f.mots[a].parse() == Ok(x) || nombre_en_lettres(&f.mots[a]) == Some(x),
                    None => f.mots[a..a + c.len()].iter().zip(&c).all(|(x, y)| x == y),
                });
                let Some(a) = ou else { continue };
                n += 1.0;
                maj += f32::from(u8::from(f.maj[a]));
                vus.insert(f.passage);
                premier = premier.min(f.passage);
                total += f.dite * f.dite * ps[f.passage].1 / top;
                passage_dit = passage_dit.max(ps[f.passage].1 / top);
                sens = sens.max(f.sens);
                let d = f.places.iter().map(|&x| if x < a { a - x } else { (x + 1).saturating_sub(a + c.len()) }).min().unwrap_or(30);
                if f.dite > dite || (f.dite == dite && 1.0 / (1.0 + d as f32) > pres) {
                    dite = f.dite;
                    pres = 1.0 / (1.0 + d as f32);
                    debut = f32::from(u8::from(f.rang == 0 && a <= 1));
                }
                // Le sens des quelques mots autour du candidat, face à la question.
                let (x, y) = (a.saturating_sub(6), (a + c.len() + 6).min(f.mots.len()));
                let autour = f.mots[x..a].iter().chain(&f.mots[a + c.len()..y]).cloned().collect::<Vec<_>>().join(" ");
                attente = attente.max(dot(&sens_q, &i.encoder_traits(&traits(&autour))));
            }
            let idf = c.iter().map(|m| l.idf(m)).fold(0.0f32, f32::max);
            let bas = c.iter().map(|m| l.idf(m)).fold(20.0f32, f32::min);
            let accord = dot(&predit, &i.encoder_traits(&traits(texte)));
            // Un candidat contenu dans un autre plus long et mieux placé (« Bill » et « Bill Gates »), et l'inverse.
            let dedans = v.iter().take(LUS).any(|x| x.0.len() > cle.len() && format!(" {} ", x.0).contains(&format!(" {cle} ")));
            let contient = v.iter().take(LUS).any(|x| x.0.len() < cle.len() && format!(" {cle} ").contains(&format!(" {} ", x.0)));
            // Combien de fois plus souvent qu'au hasard le candidat paraît avec la sorte demandée.
            let mut avec_sorte = [0.0f32; 2];
            if rang < 40 && sortes.iter().any(|x| !x.1.is_empty()) {
                let rare = c.iter().filter(|m| !l.liste(m).is_empty()).max_by(|a, b| l.idf(a).total_cmp(&l.idf(b)));
                let ou = rare.map(|m| l.liste(m)).unwrap_or_default();
                for (x, (part, e)) in avec_sorte.iter_mut().zip(&sortes) {
                    if !e.is_empty() && !ou.is_empty() {
                        let n = ou.iter().filter(|p| e.contains(p)).count() as f32;
                        *x = ((n + 10.0 * part) / ((ou.len() as f32 + 10.0) * part)).max(0.01).ln() / 2.0;
                    }
                }
            }
            let b = |x: bool| f32::from(u8::from(x));
            let t = [
                (voix / somme).max(1e-5).ln() / 3.0,
                (1.0 + rang as f32).ln() / 2.0,
                accord * 3.0,
                idf / 6.0,
                bas / 6.0,
                (1.0 + n).ln(),
                (1.0 + vus.len() as f32).ln(),
                maj / n.max(1.0),
                1.0 / (1.0 + premier as f32),
                dite * 2.0,
                passage_dit,
                total.max(1e-4).ln() / 3.0,
                sens * 2.0,
                attente * 2.0,
                pres,
                debut,
                c.len() as f32 - 1.0,
                cle.len() as f32 / 10.0,
                b(dedans),
                b(contient),
                b(g == Genre::Nombre),
                b(g == Genre::Annee),
                b(g == Genre::Personne),
                b(g == Genre::Lieu),
                b(g == Genre::Autre),
                b(anglais(q)),
                avec_sorte[0],
                avec_sorte[1],
                b(!sortes.is_empty()),
                1.0,
            ];
            (texte.clone(), t)
        })
        .collect()
}

/// Le prédicteur appris : T → H → note.
pub struct Selecteur {
    pub p: Vec<f32>,
}

pub const TAILLE: usize = T * H + H + T;

impl Selecteur {
    pub fn note(&self, x: &[f32; T]) -> f32 {
        let s: f32 = (0..H).map(|h| self.p[T * H + h] * dot(&self.p[h * T..(h + 1) * T], x).tanh()).sum();
        s + dot(&self.p[T * H + H..TAILLE], x)
    }

    /// Les candidats lus et leurs notes ; le premier de la liste est choisi.
    pub fn choisir(&self, l: &Livre, q: &str) -> Option<String> {
        let lus = lire(l, crate::intuition::installee()?, q);
        lus.into_iter().map(|(t, x)| (self.note(&x), t)).reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|x| x.1)
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PSEL1".to_vec();
        o.extend(self.p.iter().flat_map(|x| x.to_le_bytes()));
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Option<Self> {
        let o = o.strip_prefix(b"PSEL1")?;
        (o.len() == 4 * TAILLE).then(|| Selecteur { p: o.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect() })
    }
}

/// Le sélecteur installé (`jepa-connaissance/selecteur.bin`) ; il lui faut l'intuition.
pub fn installe() -> Option<&'static Selecteur> {
    static S: OnceLock<Option<Selecteur>> = OnceLock::new();
    if std::env::var_os("PIOUPIOU_SANS_SELECTEUR").is_some() {
        return None;
    }
    crate::intuition::installee()?;
    S.get_or_init(|| Selecteur::depuis_octets(&crate::coffre::ouvrir(&std::fs::read(crate::dossier_poids().join("poids-preentraines/jepa-connaissance/selecteur.bin")).ok()?).ok()?)).as_ref()
}
