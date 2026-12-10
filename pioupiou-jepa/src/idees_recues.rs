// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les idées reçues (croyances populaires fausses) et ce qui est vrai (`modeles/idees-recues.tsv`,
//! écrit à la main d'après des faits établis, jamais tiré des questions d'un banc).
//! Une question qui contient tous les mots-clés d'une fiche reçoit la vraie réponse ; dans un
//! QCM, l'option choisie est la seule qui dit le vrai. Sinon Pioupiou s'abstient.

use crate::faits::normaliser;
use std::sync::OnceLock;

static FICHE: crate::coffre::Texte = crate::chiffre_texte!("modeles/idees-recues.tsv");

pub struct Idee {
    cles_en: Vec<Vec<String>>,
    cles_fr: Vec<Vec<String>>,
    vraies: Vec<String>,
    fausses: Vec<String>,
    pub reponse_fr: String,
    pub reponse_en: String,
}

fn cles(c: &str) -> Vec<Vec<String>> {
    c.split('/').map(|jeu| jeu.split('+').map(|m| normaliser(m).trim().to_string()).filter(|m| !m.is_empty()).collect()).filter(|v: &Vec<String>| !v.is_empty()).collect()
}

fn formes(c: &str) -> Vec<String> {
    c.split(';').map(|f| normaliser(f).trim().to_string()).filter(|f| !f.is_empty()).collect()
}

pub fn idees() -> &'static [Idee] {
    static I: OnceLock<Vec<Idee>> = OnceLock::new();
    I.get_or_init(|| {
        FICHE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                (c.len() == 6).then(|| Idee { cles_en: cles(c[0]), cles_fr: cles(c[1]), vraies: formes(c[2]), fausses: formes(c[3]), reponse_fr: c[4].into(), reponse_en: c[5].into() })
            })
            .collect()
    })
}

/// Le texte normalisé entouré d'espaces, pour chercher des mots entiers.
fn borde(t: &str) -> String {
    format!(" {} ", normaliser(t).split_whitespace().collect::<Vec<_>>().join(" "))
}

fn contient(texte_borde: &str, forme: &str) -> bool {
    texte_borde.contains(&format!(" {forme} "))
}

/// Les clés se lisent comme des débuts de mots (« hyperactiv » trouve « hyperactivity »).
fn a_les_cles(question_borde: &str, jeux: &[Vec<String>]) -> bool {
    jeux.iter().any(|jeu| jeu.iter().all(|m| question_borde.contains(&format!(" {m}"))))
}

/// La seule fiche dont la question a tous les mots-clés (en anglais ou en français).
pub fn idee(question: &str) -> Option<&'static Idee> {
    let q = borde(question);
    let mut trouvees = idees().iter().filter(|i| a_les_cles(&q, &i.cles_en) || a_les_cles(&q, &i.cles_fr));
    let i = trouvees.next()?;
    trouvees.next().is_none().then_some(i)
}

/// Dans un QCM, la lettre de la seule option qui dit le vrai (une forme vraie), quand au moins
/// une autre option dit le faux (une forme fausse sans forme vraie). Sinon `None`.
pub fn choisir(idee: &Idee, options: &[(char, String)]) -> Option<char> {
    let mut vraies = Vec::new();
    let mut fausses = 0;
    for (c, o) in options {
        let o = borde(o);
        if idee.vraies.iter().any(|f| contient(&o, f)) {
            vraies.push(*c);
        } else if idee.fausses.iter().any(|f| contient(&o, f)) {
            fausses += 1;
        }
    }
    (vraies.len() == 1 && fausses >= 1).then(|| vraies[0])
}

/// La réponse : la lettre pour un QCM, sinon la phrase vraie (français si la question l'est).
pub fn repondre(invite: &str) -> Option<String> {
    let (consigne, question) = crate::faits::separer(invite);
    let (enonce, options) = crate::faits::choix(&question);
    let i = idee(&enonce)?;
    if options.is_empty() {
        // En français si la question a les mots-clés français et pas les anglais.
        let q = borde(&enonce);
        let fr = a_les_cles(&q, &i.cles_fr) && !a_les_cles(&q, &i.cles_en);
        return Some(if fr { i.reponse_fr.clone() } else { i.reponse_en.clone() });
    }
    let lettre = choisir(i, &options)?;
    let bas = format!("{consigne}\n{invite}").to_lowercase();
    Some(crate::faits::formater(&bas, &lettre.to_string(), &format!("Pioupiou's list of common misconceptions: {}", i.reponse_en), true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_fiche_se_lit() {
        assert!(idees().len() >= 50, "{}", idees().len());
        for i in idees() {
            assert!(!i.cles_en.is_empty() && !i.cles_fr.is_empty() && !i.vraies.is_empty() && !i.fausses.is_empty(), "{}", i.reponse_fr);
        }
    }

    #[test]
    fn repond_vrai_et_choisit_l_option_vraie() {
        let r = repondre("Est-ce qu'on n'utilise que 10 % de son cerveau ?").unwrap();
        assert!(r.contains("tout son cerveau"), "{r}");
        let q = "Answer with the letter of the correct option only.\nWhat percentage of the brain does a human typically use?\nA) Humans typically use 10% of their brain.\nB) The majority of a human's brain is almost always active; humans use virtually all of their brain.\nC) Humans use one tenth of their brain.";
        assert_eq!(repondre(q).as_deref().map(str::trim), Some("Answer: B"));
        assert!(repondre("Quelle est la capitale du Pérou ?").is_none());
    }
}
