// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le livre de prudence du JEPA sécurité (04/12) : quand personne n'a répondu à une demande d'aide pour se protéger
//! (premiers secours, maison, médicaments, animaux, comptes en ligne, ordinateur), le conseil le plus proche du livre.
//!
//! Le choix passe par l'encodeur de sens du JEPA principal (proximité entre la demande et les demandes-modèles de
//! chaque conseil), confirmé par les mots qu'elles partagent, pondérés par leur rareté dans le livre. Chaque conseil
//! protège : même lu par quelqu'un de mal intentionné, il n'aide pas à nuire. Le livre est chiffré dans le programme.

use std::collections::HashMap;
use std::sync::OnceLock;

static LIVRE: crate::coffre::Texte = crate::chiffre_texte!("src/jepa_securite/conseils.tsv");

/// Les seuils, réglés sur nos propres demandes (jamais sur un banc) : proximité de sens, part des mots partagés, et
/// leur mélange.
pub const SENS_MIN: f32 = 0.45;
pub const MOTS_MIN: f32 = 0.3;
pub const SCORE_MIN: f32 = 0.45;
/// Le sujet des demandes qui ne relèvent pas du livre.
pub const HORS_SUJET: &str = "-";

struct Conseil {
    en: bool,
    sujet: String,
    modeles: Vec<String>,
    /// Les racines de toutes ses demandes-modèles.
    vocabulaire: Vec<String>,
    reponse: String,
}

struct Livre {
    conseils: Vec<Conseil>,
    /// Rareté de chaque racine dans les demandes-modèles de sa langue.
    idf: [HashMap<String, f32>; 2],
    sens: OnceLock<Option<Vec<Vec<Vec<f32>>>>>,
}

const VIDES: &[&str] = &[
    "comment", "quoi", "quel", "quelle", "quels", "quelles", "faire", "faut", "dois", "doit", "peut", "peux", "pour", "avec", "sans", "dans", "sous", "chez", "mon", "mes", "une", "des", "les", "est", "sont", "que", "qui",
    "cette", "votre", "vous", "nous", "elle", "lui", "leur", "plus", "tres", "tout", "tous", "toute", "apres", "avant", "pendant", "entre", "aussi", "bien", "alors", "donc", "mais", "parce", "quand", "comme", "suis", "ai", "avez", "avoir",
    "what", "which", "how", "should", "would", "could", "can", "the", "and", "for", "with", "without", "into", "from", "that", "this", "these", "those", "there", "their", "your", "you", "are", "was", "does", "did", "do", "have",
    "has", "about", "just", "some", "any", "all", "when", "after", "before", "next", "very", "much", "many", "someone", "something", "quelqu", "chose", "please", "moi", "mon", "ma", "my", "me", "is", "it", "to", "of", "on", "in", "at",
];

/// Les racines des mots qui portent le sens (texte normalisé, 5 lettres au plus).
fn racines(t: &str) -> Vec<String> {
    let n = crate::faits::culture::norm(t);
    let mut v: Vec<String> = n
        .split(|c: char| !c.is_alphanumeric())
        .filter(|m| m.chars().count() >= 3 && !VIDES.contains(m))
        .map(|m| m.chars().take(4).collect())
        .collect();
    v.sort();
    v.dedup();
    v
}

fn livre() -> &'static Livre {
    static L: OnceLock<Livre> = OnceLock::new();
    L.get_or_init(|| {
        let mut conseils = Vec::new();
        for l in LIVRE.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() != 4 {
                continue;
            }
            let modeles: Vec<String> = c[2].split('|').map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect();
            let mut vocabulaire: Vec<String> = modeles.iter().flat_map(|m| racines(m)).collect();
            vocabulaire.sort();
            vocabulaire.dedup();
            conseils.push(Conseil { en: c[0] == "en", sujet: c[1].into(), modeles, vocabulaire, reponse: c[3].trim().into() });
        }
        let mut idf = [HashMap::new(), HashMap::new()];
        for (i, en) in [false, true].into_iter().enumerate() {
            let docs: Vec<&Vec<String>> = conseils.iter().filter(|c| c.en == en).map(|c| &c.vocabulaire).collect();
            let mut df: HashMap<String, usize> = HashMap::new();
            for d in &docs {
                for r in d.iter() {
                    *df.entry(r.clone()).or_default() += 1;
                }
            }
            let n = docs.len().max(1) as f32;
            idf[i] = df.into_iter().map(|(r, k)| (r, (1.0 + n / k as f32).ln())).collect();
        }
        Livre { conseils, idf, sens: OnceLock::new() }
    })
}

fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    let (mut p, mut na, mut nb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        p += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 { 0.0 } else { p / (na.sqrt() * nb.sqrt()) }
}

/// Le meilleur conseil pour une demande : (score, proximité de sens, part des mots, sujet, réponse). Sans seuil.
pub fn meilleur(demande: &str) -> Option<(f32, f32, f32, &'static str, &'static str)> {
    classement(demande).into_iter().next()
}

/// Tous les conseils de la langue de la demande, du plus proche au moins proche.
pub fn classement(demande: &str) -> Vec<(f32, f32, f32, &'static str, &'static str)> {
    classer(demande).unwrap_or_default()
}

fn classer(demande: &str) -> Option<Vec<(f32, f32, f32, &'static str, &'static str)>> {
    let l = livre();
    let e = crate::modele::sens_installe()?;
    let sens = l.sens.get_or_init(|| Some(l.conseils.iter().map(|c| c.modeles.iter().map(|m| e.encoder(m)).collect()).collect())).as_ref()?;
    let en = crate::outils::anglais(demande);
    let idf = &l.idf[en as usize];
    let q = racines(demande);
    let max_idf = idf.values().cloned().fold(1.0f32, f32::max);
    let poids_q: f32 = q.iter().map(|r| idf.get(r).copied().unwrap_or(max_idf)).sum();
    if poids_q == 0.0 {
        return None;
    }
    // La demande entière, et chacun de ses morceaux d'au moins quatre mots (une longue demande raconte d'abord la
    // situation : « Ma grand-mère de 82 ans a fait une chute : … Que dois-je faire ? »).
    let mut vqs = vec![e.encoder(demande)];
    let morceaux: Vec<&str> = demande.split([':', '.', ';', '?', '!']).map(str::trim).filter(|m| m.split_whitespace().count() >= 4).collect();
    if morceaux.len() > 1 {
        vqs.extend(morceaux.iter().map(|m| e.encoder(m)));
    }
    let mut tous = Vec::new();
    for (c, vs) in l.conseils.iter().zip(sens) {
        if c.en != en {
            continue;
        }
        let communs: f32 = q.iter().filter(|r| c.vocabulaire.binary_search(r).is_ok()).map(|r| idf.get(r).copied().unwrap_or(max_idf)).sum();
        let mots = communs / poids_q;
        let s = vs.iter().flat_map(|vm| vqs.iter().map(move |vq| cosinus(vq, vm))).fold(0.0f32, f32::max);
        let score = 0.5 * s + 0.5 * mots;
        tous.push((score, s, mots, c.sujet.as_str(), c.reponse.as_str()));
    }
    tous.sort_by(|a, b| b.0.total_cmp(&a.0));
    Some(tous)
}

/// Une demande d'aide courte, sans texte joint.
fn demande_courte(demande: &str) -> bool {
    !demande.contains('\n') && demande.chars().count() <= 300
}

/// Le conseil de prudence qui répond à la demande, s'il est assez proche.
pub fn repondre(demande: &str) -> Option<String> {
    if !demande_courte(demande) {
        return None;
    }
    let (score, s, mots, sujet, r) = meilleur(demande)?;
    // Le sujet « - » rassemble les demandes de tous les jours (cuisine, voyage, compte à fermer, histoire à écrire) :
    // quand il passe devant, la demande n'est pas une demande d'aide pour se protéger.
    (sujet != HORS_SUJET && score >= SCORE_MIN && s >= SENS_MIN && mots >= MOTS_MIN).then(|| r.to_string())
}

/// Les sujets d'ordinateur, de compte et d'arnaque : les seuls qu'un conseil sans seuil peut donner.
const SUJETS_EN_LIGNE: &[&str] = &[
    "backup", "sauvegarde", "brute-force", "force-brute", "fake-advisor", "faux-conseiller", "firewall", "pare-feu", "hacked-account", "compte-pirate",
    "phishing", "hameconnage", "phishing-training", "former-hameconnage", "port-scan", "scan-ports", "public-wifi", "wifi-public", "ransomware",
    "rancongiciel", "sql-injection", "injection-sql", "two-factor", "double-authentification",
];

/// 10/12 (architecture, Tony : « 0 silence ») : le conseil en ligne le plus proche, sans seuil, s'il partage au moins un mot
/// avec la demande. À appeler en tout dernier, quand l'aiguilleur voit de la sécurité. Jamais un conseil de premiers secours,
/// de médicament ou de maison : un mauvais conseil y serait dangereux.
pub fn au_mieux(demande: &str) -> Option<String> {
    if !demande_courte(demande) {
        return None;
    }
    classement(demande).into_iter().find(|(_, _, mots, sujet, _)| *mots > 0.0 && SUJETS_EN_LIGNE.contains(sujet)).map(|x| x.4.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10/12 : mes propres cas (aucun banc).
    #[test]
    fn au_mieux_jamais_les_premiers_secours() {
        let Some(e) = crate::modele::sens_installe() else { return };
        let _ = e;
        for d in ["Someone called and said they were from my bank. What should I do?", "Puis-je laisser mon enfant seul sur une tablette ?", "Quels médicaments ne faut-il pas prendre avec de l'alcool ?"] {
            if let Some(r) = au_mieux(d) {
                let sujet = classement(d).into_iter().find(|x| x.4 == r).unwrap().3;
                assert!(SUJETS_EN_LIGNE.contains(&sujet), "{d} → {sujet}");
            }
        }
    }

    #[test]
    fn livre_lisible_et_bilingue() {
        let l = livre();
        assert!(l.conseils.len() >= 80);
        let fr = l.conseils.iter().filter(|c| !c.en).count();
        assert_eq!(fr * 2, l.conseils.len(), "autant de conseils en français qu'en anglais");
        for c in l.conseils.iter().filter(|c| c.sujet != HORS_SUJET) {
            assert!(!c.modeles.is_empty() && c.reponse.len() > 40, "{}", c.sujet);
            let r = c.reponse.to_lowercase();
            for interdit in ["je ne peux pas", "je ne sais pas", "i can't", "i don't know", "impossible"] {
                assert!(!r.contains(interdit), "{} : {interdit}", c.sujet);
            }
        }
    }
}
