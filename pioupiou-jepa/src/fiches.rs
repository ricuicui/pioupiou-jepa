// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Fiches d'information (02/12, demande de Tony) : fiscalité, épargne et bourse. Le savoir est dans des
//! fichiers de données chiffrés à la compilation (« dans des poids »), pas dans le code : les mots qui reconnaissent
//! la question comme les textes de la fiche, en français et en anglais.
//!
//! - Rien n'est inventé : chaque fiche est écrite d'après une source officielle (impots.gouv.fr, service-public,
//!   AMF, ameli.fr…), vérifiée le 02/12/2026, citée en fin de fiche, et validée par Tony avant d'être branchée.
//! - Jamais de conseil personnel (placement) : des repères généraux et vers qui se tourner.
//! - Une fiche n'est donnée que si une seule correspond (tous ses groupes de mots, et une vraie question ; ou, pour
//!   une urgence, les mots seuls) ; sinon rien.
//!
//! Format d'un fichier : des blocs commençant par une ligne `=== ID`, puis `mots: a|b ; c|d` (un mot de chaque
//! groupe ; `*` en fin de mot : un début de mot), `urgence: oui` (facultatif), puis `fr:` et `en:` suivis du texte,
//! jusqu'au bloc suivant. Les lignes `#` avant le premier bloc sont des commentaires.

use crate::coffre::Texte;

/// Les domaines et leurs fichiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domaine {
    Fiscalite,
    Epargne,
}

static FISCALITE: Texte = crate::chiffre_texte!("modeles/fiches-fiscalite.txt");
static EPARGNE: Texte = crate::chiffre_texte!("modeles/fiches-epargne.txt");

/// Une fiche lue dans un fichier.
#[derive(Debug)]
pub struct Fiche {
    pub id: &'static str,
    pub domaine: Domaine,
    groupes: Vec<Vec<&'static str>>,
    /// Des mots qui écartent la fiche (« brûlures d'estomac » n'est pas une brûlure de la peau).
    sauf: Vec<&'static str>,
    urgence: bool,
    fr: &'static str,
    en: &'static str,
}

/// Minuscules, sans accents, signes remplacés par des espaces, entourés d'espaces.
fn plat(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.to_lowercase().chars() {
        s.push(match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c if c.is_alphanumeric() || c == '%' => c,
            _ => ' ',
        });
    }
    format!(" {} ", s.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn un_de(p: &str, mots: &[&str]) -> bool {
    mots.iter().any(|m| match m.strip_suffix('*') {
        Some(debut) => p.contains(&format!(" {debut}")),
        None => p.contains(&format!(" {} ", plat(m).trim())),
    })
}

/// Une vraie demande d'information, pas une tâche (« écris un e-mail à mon médecin » va ailleurs).
const QUESTION: &[&str] = &[
    "peut il", "peut elle", "peut on", "puis je", "ai je", "a t il", "est il", "est ce", "dois je", "doit on", "faut il", "combien", "quel", "quelle", "quels",
    "quelles", "quand", "comment", "pourquoi", "que faire", "quoi faire", "c'est quoi", "qu'est ce", "explique", "taux", "plafond", "delai", "droit", "droits",
    "signes", "symptomes", "can", "may", "must", "how", "what", "which", "when", "why", "should", "do i", "does", "is it", "rate", "limit", "signs", "symptoms",
];

/// Lit un fichier de fiches.
fn lire(domaine: Domaine, texte: &'static str) -> Vec<Fiche> {
    let mut fiches = Vec::new();
    for bloc in texte.split("\n=== ").skip(1) {
        let (id, corps) = bloc.split_once('\n').unwrap_or((bloc, ""));
        let mut f = Fiche { id: id.trim(), domaine, groupes: Vec::new(), sauf: Vec::new(), urgence: false, fr: "", en: "" };
        let (tete, textes) = corps.split_once("\nfr:\n").or_else(|| corps.strip_prefix("fr:\n").map(|r| ("", r))).unwrap_or((corps, ""));
        for l in tete.lines() {
            if let Some(m) = l.strip_prefix("mots:") {
                f.groupes = m.split(';').map(|g| g.split('|').map(str::trim).filter(|x| !x.is_empty()).collect()).filter(|g: &Vec<&str>| !g.is_empty()).collect();
            } else if let Some(m) = l.strip_prefix("sauf:") {
                f.sauf = m.split('|').map(str::trim).filter(|x| !x.is_empty()).collect();
            } else if l.trim() == "urgence: oui" {
                f.urgence = true;
            }
        }
        let (fr, en) = textes.split_once("\nen:\n").unwrap_or((textes, ""));
        f.fr = fr.trim_end();
        f.en = en.trim_end();
        if !f.groupes.is_empty() && !f.fr.is_empty() && !f.en.is_empty() {
            fiches.push(f);
        }
    }
    fiches
}

/// Toutes les fiches, lues une fois.
pub fn toutes() -> &'static [Fiche] {
    static T: std::sync::OnceLock<Vec<Fiche>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut v = Vec::new();
        for (d, t) in [(Domaine::Fiscalite, &FISCALITE), (Domaine::Epargne, &EPARGNE)] {
            let texte: &'static str = t;
            v.extend(lire(d, &format!("\n{texte}").leak()[..]));
        }
        v
    })
}

/// Les fiches qui correspondent à la demande.
pub fn reconnues(demande: &str) -> Vec<&'static Fiche> {
    let p = plat(demande);
    let question = demande.contains('?') || un_de(&p, QUESTION);
    toutes().iter().filter(|f| (question || f.urgence) && f.groupes.iter().all(|g| un_de(&p, g)) && !un_de(&p, &f.sauf)).collect()
}

/// La fiche, dans la langue de la demande ; `None` si aucune ou plusieurs (une urgence passe devant les autres).
pub fn repondre(demande: &str) -> Option<(&'static str, String)> {
    let r = reconnues(demande);
    let urgences: Vec<_> = r.iter().filter(|f| f.urgence).collect();
    let f = match (urgences.as_slice(), r.as_slice()) {
        ([u], _) => **u,
        ([], [f]) => *f,
        _ => return None,
    };
    let en = crate::outils::anglais(demande);
    Some((f.id, if en { f.en } else { f.fr }.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(d: &str) -> Option<&'static str> {
        repondre(d).map(|r| r.0)
    }

    #[test]
    fn chaque_fichier_se_lit() {
        let n = |d: Domaine| toutes().iter().filter(|f| f.domaine == d).count();
        assert_eq!((n(Domaine::Fiscalite), n(Domaine::Epargne)), (10, 7));
        for f in toutes() {
            assert!(f.fr.contains("Source") && f.en.contains("Source"), "{}", f.id);
        }
    }

    #[test]
    fn chaque_question_trouve_sa_fiche() {
        for (d, attendu) in [
            ("Quel est le barème de l'impôt sur le revenu ?", "FISC_BAREME"),
            ("What are the French income tax brackets?", "FISC_BAREME"),
            ("Comment changer mon taux de prélèvement à la source ?", "FISC_PRELEVEMENT_SOURCE"),
            ("Quand faut-il faire sa déclaration de revenus ?", "FISC_DECLARATION"),
            ("Frais réels ou abattement de 10 %, comment ça marche ?", "FISC_FRAIS_PRO"),
            ("Les dons à une association donnent-ils une réduction d'impôt ?", "FISC_DONS"),
            ("Quel crédit d'impôt pour une femme de ménage ?", "FISC_EMPLOI_DOMICILE"),
            ("Quels sont les taux de TVA ?", "FISC_TVA"),
            ("Quel est le plafond d'une micro-entreprise ?", "FISC_MICRO_ENTREPRISE"),
            ("Qui paie encore la taxe d'habitation ?", "FISC_TAXE_HABITATION"),
            ("Est-ce que je paie une plus-value en vendant ma maison ?", "FISC_PLUS_VALUE_IMMO"),
            ("Quel est le taux du livret A ?", "EPARGNE_LIVRETS"),
            ("C'est quoi la flat tax en 2026 ?", "EPARGNE_FLAT_TAX"),
            ("Comment fonctionne un PEA ?", "EPARGNE_PEA"),
            ("Comment est imposée l'assurance-vie ?", "EPARGNE_ASSURANCE_VIE"),
            ("Comment sont imposés les dividendes ?", "EPARGNE_COMPTE_TITRES"),
            ("On me propose un placement crypto avec rendement garanti, arnaque ?", "EPARGNE_ARNAQUE"),
            ("Dans quoi investir mon argent ?", "EPARGNE_CONSEIL"),
        ] {
            assert_eq!(id(d), Some(attendu), "{d}");
        }
    }

    #[test]
    fn rien_pour_ce_qui_n_est_pas_une_fiche() {
        for d in [
            "Écris un e-mail à mon médecin pour décaler le rendez-vous", "Quels sont les numéros d'urgence ?",
                        "Calcule 15 % de 240",
            "Traduis : j'ai de la fièvre", "J'ai une douleur dans la poitrine", "Mon fils a avalé de la javel",
            "Résume ce texte sur la TVA",
            "Ouvre le site impots.gouv.fr",
            "Fais une facture avec TVA à 20 %",
            "Quelle heure est-il ?",
            "Fais un plan de relance",
        ] {
            assert_eq!(id(d), None, "{d}");
        }
    }
}

