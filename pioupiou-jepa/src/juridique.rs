// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Fiches juridiques (02/12, demande de Tony) : des questions de droit français courantes (dépôt de garantie,
//! préavis, rétractation, période d'essai…) reçoivent une fiche courte : la règle, ses chiffres, ce que la personne
//! peut faire, et la source officielle.
//!
//! - Rien n'est inventé : chaque fiche est écrite à la main d'après service-public.fr ou Légifrance (vérifiées le
//!   02/12/2026), et validée par Tony avant d'être branchée.
//! - Seulement quand rien d'autre n'a répondu : le JEPA principal décide d'abord (« rien en amont du JEPA »).
//! - Une situation doit être reconnue sans doute : tous les groupes de mots de la fiche, et une vraie question
//!   (« peut-il », « combien », « délai », « droits »…). Deux fiches possibles : rien.
//! - Quand la règle dépend d'un détail (meublé ou vide, accident du travail ou non), une question, une seule fois :
//!   la réponse revient avec la demande d'origine (suivi du fil, `appels.rs`).
//! - En fin de fiche : « information générale, pas un avis d'avocat ».

/// Minuscules, sans accents, signes remplacés par des espaces.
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
            '’' => '\'',
            c if c.is_alphanumeric() || c == '\'' => c,
            _ => ' ',
        });
    }
    format!(" {} ", s.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Un des mots ou expressions est dans la demande (mots entiers ; « garanti* » : un début de mot).
fn un_de(p: &str, mots: &[&str]) -> bool {
    mots.iter().any(|m| match m.strip_suffix('*') {
        Some(debut) => p.contains(&format!(" {debut}")),
        None => p.contains(&format!(" {m} ")),
    })
}

/// Une vraie demande d'information juridique, pas une tâche (« écris une lettre de résiliation » va ailleurs).
const QUESTION: &[&str] = &[
    "peut il", "peut elle", "peuvent ils", "peut on", "puis je", "ai je", "a t il", "a t elle", "est il", "est ce", "doit il", "doit elle", "dois je",
    "combien", "quel", "quelle", "quels", "quelles", "delai", "delais", "droit", "droits", "comment", "que faire", "quoi faire", "recours", "obligatoire",
    "legal", "legale", "interdit", "autorise", "a t on", "faut il", "jusqu'a quand", "can", "may", "must", "how", "what", "which", "rights", "right", "allowed",
    "legal", "deadline", "long", "do i", "does", "is it",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sujet {
    DepotGarantie,
    Preavis,
    LicenciementMaladie,
    ContesterAmende,
    ColisNonLivre,
    Retractation,
    GarantieConformite,
    RuptureConventionnelle,
    PeriodeEssai,
    BruitVoisinage,
}

/// Chaque sujet : les groupes de mots qui doivent tous être là (un mot de chaque groupe).
const RECONNAITRE: &[(Sujet, &[&[&str]])] = &[
    (Sujet::DepotGarantie, &[&["caution", "depot de garantie", "deposit", "security deposit", "bond"], &["proprietaire", "bailleur", "locataire", "proprio", "agence", "rend*", "rembours*", "restitu*", "garder", "garde", "retenir", "retenue", "landlord", "tenant", "back", "keep", "return*", "refund*"]]),
    (Sujet::Preavis, &[&["preavis", "notice", "quitter", "partir", "resilier", "donner conge", "conge", "move out", "leave"], &["appartement", "logement", "location", "bail", "meuble", "studio", "maison", "loue", "flat", "apartment", "lease", "tenancy", "rental", "rented"]]),
    (Sujet::LicenciementMaladie, &[&["licenci*", "virer", "vire", "renvoyer", "dismiss*", "fire", "fired", "sack*", "lay off"], &["arret maladie", "arret de travail", "maladie", "malade", "accident du travail", "sick leave", "sick", "illness", "accident at work", "work accident"]]),
    (Sujet::ContesterAmende, &[&["amende", "contravention", "pv", "proces verbal", "fine", "ticket", "penalty notice"], &["contest*", "reclam*", "recours", "conteste", "appeal*", "dispute*", "challenge*"]]),
    (Sujet::ColisNonLivre, &[&["colis", "commande", "livraison", "parcel", "package", "order", "delivery"], &["pas arrive", "jamais arrive", "toujours pas", "non livre", "pas livre", "jamais recu", "pas recu", "perdu", "retard", "never arrived", "not arrived", "hasn't arrived", "has not arrived", "not delivered", "never delivered", "lost", "late"]]),
    (Sujet::Retractation, &[&["retractation", "retracter", "rendre", "renvoyer", "changer d'avis", "annuler mon achat", "withdrawal", "cooling off", "cooling-off", "return", "change my mind", "changed my mind", "cancel my order"], &["achat", "achete", "commande", "internet", "en ligne", "site", "distance", "demarchage", "purchase", "bought", "order", "online", "website"]]),
    (Sujet::GarantieConformite, &[&["garantie legale", "garantie de conformite", "conformite", "en panne", "tombe en panne", "ne marche plus", "ne fonctionne plus", "defectueux", "casse", "legal guarantee", "warranty", "broke down", "stopped working", "faulty", "defective", "broken"], &["achete", "achat", "produit", "appareil", "vendeur", "magasin", "telephone", "machine", "ordinateur", "bought", "purchase", "product", "seller", "shop", "store", "device", "appliance"]]),
    (Sujet::RuptureConventionnelle, &[&["rupture conventionnelle", "rupture conventionelle", "mutual termination", "negotiated termination", "rupture conventionnelle collective"]]),
    (Sujet::PeriodeEssai, &[&["periode d'essai", "periode d essai", "essai", "probation", "probationary period", "trial period"], &["cdi", "cdd", "travail", "emploi", "employeur", "salarie", "contrat", "duree", "rompre", "rupture", "fin", "job", "employer", "contract", "employee", "end", "long"]]),
    (Sujet::BruitVoisinage, &[&["bruit", "bruyant", "bruyants", "tapage", "nuisance*", "noise", "noisy", "loud"], &["voisin", "voisins", "voisinage", "dessus", "immeuble", "nuit", "neighbour", "neighbours", "neighbor", "neighbors", "upstairs", "night"]]),
];

/// Les sujets reconnus dans la demande.
pub fn sujets(demande: &str) -> Vec<Sujet> {
    let p = plat(demande);
    if !un_de(&p, QUESTION) && !demande.contains('?') {
        return Vec::new();
    }
    RECONNAITRE.iter().filter(|(_, groupes)| groupes.iter().all(|g| un_de(&p, g))).map(|(s, _)| *s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_situation_est_reconnue_seule() {
        for (d, s) in [
            ("Mon propriétaire peut-il garder ma caution ?", Sujet::DepotGarantie),
            ("Can my landlord keep my deposit?", Sujet::DepotGarantie),
            ("Quel est le préavis pour quitter un appartement meublé ?", Sujet::Preavis),
            ("How much notice do I give to leave my flat?", Sujet::Preavis),
            ("Mon employeur peut-il me licencier pendant un arrêt maladie ?", Sujet::LicenciementMaladie),
            ("Can my employer fire me while I'm on sick leave?", Sujet::LicenciementMaladie),
            ("Combien de temps pour contester une amende ?", Sujet::ContesterAmende),
            ("Mon colis n'est jamais arrivé, quels sont mes droits ?", Sujet::ColisNonLivre),
            ("Puis-je me rétracter après un achat sur internet ?", Sujet::Retractation),
            ("Mon lave-linge acheté il y a un an est tombé en panne, le vendeur doit-il le réparer ?", Sujet::GarantieConformite),
            ("Comment marche une rupture conventionnelle ?", Sujet::RuptureConventionnelle),
            ("Quelle est la durée de la période d'essai en CDI ?", Sujet::PeriodeEssai),
            ("Que faire contre un voisin bruyant la nuit ?", Sujet::BruitVoisinage),
            ("My upstairs neighbour is very noisy, what can I do?", Sujet::BruitVoisinage),
        ] {
            assert_eq!(sujets(d), vec![s], "{d}");
        }
    }

    #[test]
    fn une_tache_n_est_pas_une_question_de_droit() {
        for d in ["Écris une lettre de résiliation de bail", "Rédige une attestation d'hébergement pour Paul", "Traduis : mon voisin est bruyant", "Fais un devis pour 3 chaises", "Résume ce texte"] {
            assert!(sujets(d).is_empty(), "{d}");
        }
    }
}

/// Les textes des fiches : un fichier de données chiffré à la compilation, jamais en clair dans l'appli (02/12, Tony).
static FICHES: crate::coffre::Texte = crate::chiffre_texte!("modeles/fiches-juridiques.txt");

/// Le texte d'un bloc « === NOM === » du fichier ; vide s'il manque (un test vérifie qu'aucun ne manque).
fn t(nom: &str) -> &'static str {
    static BLOCS: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static str>> = std::sync::OnceLock::new();
    BLOCS
        .get_or_init(|| {
            let tout: &'static str = &FICHES;
            let mut blocs = std::collections::HashMap::new();
            let mut reste = tout;
            while let Some(i) = reste.find("=== ") {
                let apres = &reste[i + 4..];
                let Some((nom, suite)) = apres.split_once(" ===\n") else { break };
                let fin = suite.find("\n=== ").map_or(suite.len(), |j| j + 1);
                blocs.insert(nom, suite[..fin].strip_suffix('\n').unwrap_or(&suite[..fin]));
                reste = &suite[fin..];
            }
            blocs
        })
        .get(nom)
        .copied()
        .unwrap_or("")
}

/// Ce que je réponds : une fiche, ou une question quand la règle dépend d'un détail.
#[derive(Debug, PartialEq)]
pub enum Reponse {
    Fiche(String),
    Question(String),
}

/// La fiche d'une question de droit reconnue sans doute ; `None` sinon (deux sujets possibles, ou aucun).
pub fn repondre(demande: &str) -> Option<Reponse> {
    let [sujet] = sujets(demande)[..] else { return None };
    let en = crate::outils::anglais(demande);
    let p = plat(demande);
    let fiche = |fr: &str, an: &str| Reponse::Fiche(if en { format!("{an}{}", t("AVERTISSEMENT_EN")) } else { format!("{fr}{}", t("AVERTISSEMENT_FR")) });
    Some(match sujet {
        Sujet::DepotGarantie => fiche(t("DEPOT_FR"), t("DEPOT_EN")),
        Sujet::Preavis => {
            let meuble = un_de(&p, &["meuble", "meublee", "furnished"]) && !un_de(&p, &["non meuble", "unfurnished"]);
            let vide = un_de(&p, &["vide", "non meuble", "unfurnished", "nu"]);
            match (meuble, vide) {
                (true, false) => fiche(t("PREAVIS_MEUBLE_FR"), t("PREAVIS_MEUBLE_EN")),
                (false, true) => fiche(t("PREAVIS_VIDE_FR"), t("PREAVIS_VIDE_EN")),
                _ => Reponse::Question(if en { "Is the home rented furnished or unfurnished? The notice period is not the same.".into() } else { "Le logement est-il loué vide ou meublé ? Le préavis n'est pas le même.".into() }),
            }
        }
        // La fiche parle au salarié : un employeur qui veut licencier (« ai-je le droit de licencier Marie ? ») demande un
        // conseil précis sur son cas, rien (jojo, rapport ML du 02/12).
        Sujet::LicenciementMaladie if un_de(&p, &["ai je le droit de licencier", "puis je licencier", "je peux licencier", "je veux licencier", "dois je licencier", "can i fire", "can i dismiss", "may i dismiss", "may i fire", "am i allowed to fire", "am i allowed to dismiss"]) => return None,
        Sujet::LicenciementMaladie => fiche(t("MALADIE_FR"), t("MALADIE_EN")),
        Sujet::ContesterAmende => fiche(t("AMENDE_FR"), t("AMENDE_EN")),
        Sujet::ColisNonLivre => fiche(t("COLIS_FR"), t("COLIS_EN")),
        Sujet::Retractation => fiche(t("RETRACTATION_FR"), t("RETRACTATION_EN")),
        Sujet::GarantieConformite => fiche(t("CONFORMITE_FR"), t("CONFORMITE_EN")),
        Sujet::RuptureConventionnelle => fiche(t("RUPTURE_FR"), t("RUPTURE_EN")),
        Sujet::PeriodeEssai => fiche(t("ESSAI_FR"), t("ESSAI_EN")),
        Sujet::BruitVoisinage => fiche(t("BRUIT_FR"), t("BRUIT_EN")),
    })
}

#[cfg(test)]
mod tests_fiches {
    use super::*;

    #[test]
    fn une_fiche_dans_la_langue_de_la_question_avec_sa_source() {
        let Some(Reponse::Fiche(t)) = repondre("Mon propriétaire peut-il garder ma caution ?") else { panic!() };
        assert!(t.contains("F31269") && t.contains("pas un avis d'avocat"));
        let Some(Reponse::Fiche(t)) = repondre("Can my landlord keep my deposit?") else { panic!() };
        assert!(t.contains("F31269") && t.contains("not legal advice"));
    }

    #[test]
    fn le_preavis_demande_vide_ou_meuble() {
        assert!(matches!(repondre("Quel est le préavis pour quitter mon appartement ?"), Some(Reponse::Question(_))));
        let Some(Reponse::Fiche(t)) = repondre("Quel est le préavis pour quitter mon appartement ? : meublé") else { panic!() };
        assert!(t.contains("**1 mois**"));
        let Some(Reponse::Fiche(t)) = repondre("Préavis pour quitter un appartement loué vide ?") else { panic!() };
        assert!(t.contains("**3 mois**"));
    }

    #[test]
    fn chaque_fiche_cite_service_public() {
        for d in ["caution propriétaire garder ?", "préavis appartement meublé ?", "licencier arrêt maladie ?", "contester une amende ?", "colis jamais arrivé, mes droits ?", "rétractation achat internet ?", "garantie légale produit acheté en panne ?", "rupture conventionnelle ?", "période d'essai CDI durée ?", "voisin bruyant la nuit ?"] {
            let Some(Reponse::Fiche(t)) = repondre(d) else { panic!("{d}") };
            assert!(t.contains("service-public.gouv.fr/particuliers/vosdroits/F"), "{d}");
        }
    }
}


#[cfg(test)]
mod tests_fichier {
    #[test]
    fn chaque_bloc_du_fichier_chiffre_est_la() {
        for n in ["AVERTISSEMENT_FR", "AVERTISSEMENT_EN", "DEPOT_FR", "DEPOT_EN", "PREAVIS_VIDE_FR", "PREAVIS_MEUBLE_FR", "PREAVIS_VIDE_EN", "PREAVIS_MEUBLE_EN", "MALADIE_FR", "MALADIE_EN", "AMENDE_FR", "AMENDE_EN", "COLIS_FR", "COLIS_EN", "RETRACTATION_FR", "RETRACTATION_EN", "CONFORMITE_FR", "CONFORMITE_EN", "RUPTURE_FR", "RUPTURE_EN", "ESSAI_FR", "ESSAI_EN", "BRUIT_FR", "BRUIT_EN"] {
            assert!(super::t(n).len() > 20, "{n}");
            assert!(!super::t(n).contains("==="), "{n}");
        }
        assert!(super::t("AVERTISSEMENT_FR").starts_with("\n\n> [!NOTE]"));
    }
}
