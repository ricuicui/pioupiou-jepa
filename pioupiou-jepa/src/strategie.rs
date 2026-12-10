// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Stratégie simple (étape 1, 26/11) : la personne écrit un but (« je veux mettre 1 000 € de côté
//! en 6 mois », « trouver 10 clients d'ici 3 mois », « réviser mon bac en 8 semaines ») et
//! Pioupiou rend une fiche courte : le but chiffré, 3 à 5 étapes dans l'ordre, la première chose à
//! faire cette semaine et comment savoir que ça marche.
//!
//! Pioupiou n'invente aucun conseil : les étapes viennent de fiches écrites à la main (trois pour
//! l'instant : épargne, révisions, clients), **à faire valider par Tony avant de les brancher dans
//! l'appli**. Seuls les chiffres de la personne sont recopiés et divisés par le délai. Une case
//! manquante (combien, pour quand) donne une question, jamais une valeur devinée ; deux fiches
//! possibles donnent un choix ; un placement d'argent est renvoyé vers un conseiller.
//!
//! Branché dans `assistant.rs` derrière l'aiguilleur (tâche « strategie », taches/995-strategie.txt).
//! La demande peut contenir les réponses déjà données (« … en 6 mois. 1 000 € »), mises bout à bout.

/// Les situations couvertes par une fiche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fiche {
    Epargne,
    Revisions,
    Clients,
}

/// Ce que Pioupiou répond.
#[derive(Clone, Debug, PartialEq)]
pub enum Reponse {
    /// La fiche remplie.
    Fiche(String),
    /// Une case manque : la question à poser.
    Question(String),
    /// Plusieurs fiches possibles : la question pour choisir.
    Choisir(String),
    /// Hors de ce que les fiches couvrent sans risque (placement d'argent).
    Renvoi(String),
}

const MOTS_EPARGNE: &[&str] = &[
    "économiser", "economiser", "épargner", "epargner", "mettre de côté", "mettre de cote", "de côté", "épargne", "save up", "saving",
    "put aside", "set aside", "save ",
];
const MOTS_REVISIONS: &[&str] = &[
    "réviser", "reviser", "révision", "revision", "examen", "bac ", "bac,", "bac.", "partiel", "concours", "brevet", "exam", "revise", "study for",
];
const MOTS_CLIENTS: &[&str] = &["client", "customer", "vendre plus", "plus de ventes", "more sales"];
const MOTS_PLACEMENT: &[&str] = &[
    "placement", "placer mon argent", "placer de l'argent", "investir", "bourse", "action en bourse", "crypto", "bitcoin", "invest", "stock market",
    "shares",
];

/// Mots qui disent qu'il s'agit d'argent (« économiser de l'énergie » n'est pas une épargne).
const MOTS_ARGENT: &[&str] = &["€", "euro", "$", "dollar", "argent", "sous", "budget", "money", "cash", "épargne", "epargne", "savings", "économies", "economies"];
/// Mots d'un but de clients (« écris au client Dupont » n'en est pas un).
const MOTS_BUT_CLIENTS: &[&str] = &[
    "trouver", "nouveaux", "nouveau client", "plus de client", "attirer", "gagner", "conquérir", "décrocher", "avoir ", "find", "new customer", "more customer",
    "get ", "attract", "win ", "vendre plus", "plus de ventes", "more sales",
];
/// Mots d'une préparation (« quand est mon examen ? » n'en est pas une).
const MOTS_PREPARER: &[&str] = &["réviser", "reviser", "révision", "revision", "préparer", "preparer", "revise", "study", "prepare", "travailler pour", "bosser"];

/// Les fiches dont les mots apparaissent dans la demande.
pub fn fiches_possibles(demande: &str) -> Vec<Fiche> {
    let bas = format!("{} ", demande.to_lowercase());
    let a = |mots: &[&str]| mots.iter().any(|m| bas.contains(m));
    let mut v = Vec::new();
    if a(MOTS_EPARGNE) && a(MOTS_ARGENT) {
        v.push(Fiche::Epargne);
    }
    if a(MOTS_REVISIONS) && a(MOTS_PREPARER) {
        v.push(Fiche::Revisions);
    }
    if a(MOTS_CLIENTS) && (a(MOTS_BUT_CLIENTS) || nombre_de_clients(demande).is_some()) {
        v.push(Fiche::Clients);
    }
    v
}

/// Les nombres écrits en chiffres, avec leur position de fin (« 1 000 », « 1.000 », « 2,5 »).
fn nombres(texte: &str) -> Vec<(f64, usize, usize)> {
    let c: Vec<(usize, char)> = texte.char_indices().collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if !c[i].1.is_ascii_digit() || (i > 0 && (c[i - 1].1.is_alphanumeric())) {
            i += 1;
            continue;
        }
        let debut = c[i].0;
        let mut s = String::new();
        let mut j = i;
        while j < c.len() {
            let ch = c[j].1;
            if ch.is_ascii_digit() {
                s.push(ch);
                j += 1;
            } else if (ch == ' ' || ch == '\u{a0}' || ch == '\u{202f}' || ch == '.')
                && j + 3 < c.len() + 1
                && c.get(j + 1..j + 4).is_some_and(|t| t.iter().all(|x| x.1.is_ascii_digit()))
                && c.get(j + 4).is_none_or(|x| !x.1.is_ascii_digit())
            {
                j += 1; // séparateur de milliers
            } else if ch == ','
                && c.get(j + 1..j + 4).is_some_and(|t| t.iter().all(|x| x.1.is_ascii_digit()))
                && c.get(j + 4).is_none_or(|x| !x.1.is_ascii_digit())
            {
                // « 1,200 » : mille deux cents en anglais, 1,2 en français. On ne tranche pas.
                s.clear();
                while j < c.len() && (c[j].1.is_ascii_digit() || c[j].1 == ',') {
                    j += 1;
                }
                break;
            } else if ch == ',' && c.get(j + 1).is_some_and(|x| x.1.is_ascii_digit()) && !s.contains('.') {
                s.push('.');
                j += 1;
            } else {
                break;
            }
        }
        let fin = c.get(j).map_or(texte.len(), |x| x.0);
        if let Ok(n) = s.parse::<f64>() {
            v.push((n, debut, fin));
        }
        i = j.max(i + 1);
    }
    v
}

/// Le texte qui suit une position, en minuscules, sans espaces au début.
fn apres(texte: &str, fin: usize) -> String {
    texte[fin..].trim_start().to_lowercase()
}

/// Un montant en euros ou en dollars, avec sa devise : « 1 000 € », « 500 euros », « $300 ».
pub fn montant(texte: &str) -> Option<(f64, &'static str)> {
    let mut trouves = Vec::new();
    for (n, debut, fin) in nombres(texte) {
        let suite = apres(texte, fin);
        let avant = texte[..debut].trim_end();
        if suite.starts_with('€') || suite.starts_with("euro") || suite.starts_with("eur ") || avant.ends_with('€') {
            trouves.push((n, "€"));
        } else if avant.ends_with('$') || suite.starts_with('$') || suite.starts_with("dollar") {
            trouves.push((n, "$"));
        }
    }
    // Deux montants différents : on ne choisit pas à la place de la personne.
    trouves.dedup();
    if trouves.len() == 1 { Some(trouves[0]) } else { None }
}

/// Le délai, en semaines : « en 6 mois », « d'ici 3 semaines », « dans 1 an », « in 2 months ».
pub fn delai_semaines(texte: &str) -> Option<f64> {
    let mut trouves = Vec::new();
    for (n, debut, fin) in nombres(texte) {
        // Seul un délai annoncé compte : « en 6 mois », pas « j'ai 30 ans ».
        let avant = texte[..debut].trim_end().to_lowercase();
        let mot_avant = avant.rsplit(|c: char| c.is_whitespace()).next().unwrap_or("");
        if !["en", "dans", "d'ici", "sur", "pendant", "in", "within", "over", "for", "next"].contains(&mot_avant) {
            continue;
        }
        let suite = apres(texte, fin);
        let unite = if suite.starts_with("semaine") || suite.starts_with("week") {
            1.0
        } else if suite.starts_with("mois") || suite.starts_with("month") {
            52.0 / 12.0
        } else if suite.starts_with("an") && !suite.starts_with("ans de") || suite.starts_with("year") {
            52.0
        } else if suite.starts_with("jour") || suite.starts_with("day") {
            1.0 / 7.0
        } else {
            continue;
        };
        trouves.push(n * unite);
    }
    let bas = texte.to_lowercase();
    for (mot, s) in [("un mois", 52.0 / 12.0), ("une semaine", 1.0), ("un an", 52.0), ("one month", 52.0 / 12.0), ("a month", 52.0 / 12.0), ("a year", 52.0), ("one year", 52.0)] {
        if bas.contains(&format!("en {mot}")) || bas.contains(&format!("d'ici {mot}")) || bas.contains(&format!("dans {mot}")) || bas.contains(&format!("in {mot}")) || bas.contains(&format!("within {mot}")) {
            trouves.push(s);
        }
    }
    trouves.dedup();
    if trouves.len() == 1 && trouves[0] > 0.0 { Some(trouves[0]) } else { None }
}

/// Un nombre de clients : « 10 clients », « 5 nouveaux clients », « 20 customers ».
pub fn nombre_de_clients(texte: &str) -> Option<u32> {
    let mut trouves = Vec::new();
    for (n, _, fin) in nombres(texte) {
        let suite = apres(texte, fin);
        let mots: Vec<&str> = suite.split_whitespace().take(3).collect();
        if mots.iter().take(2).any(|m| m.starts_with("client") || m.starts_with("customer")) && n >= 1.0 && n.fract() == 0.0 {
            trouves.push(n as u32);
        }
    }
    trouves.dedup();
    if trouves.len() == 1 { Some(trouves[0]) } else { None }
}

fn arrondi_haut(v: f64) -> f64 {
    v.ceil()
}

fn ecrire(v: f64) -> String {
    crate::calcul::ecrire_nombre(v)
}

fn duree(semaines: f64, en: bool) -> String {
    let mois = semaines * 12.0 / 52.0;
    if semaines < 8.0 || (mois - mois.round()).abs() > 0.05 {
        let s = semaines.round().max(1.0);
        if en { format!("{} week{}", ecrire(s), if s > 1.0 { "s" } else { "" }) } else { format!("{} semaine{}", ecrire(s), if s > 1.0 { "s" } else { "" }) }
    } else {
        let m = mois.round();
        if en { format!("{} month{}", ecrire(m), if m > 1.0 { "s" } else { "" }) } else { format!("{} mois", ecrire(m)) }
    }
}

/// La réponse de Pioupiou à une demande de stratégie, ou `None` si aucune fiche ne la couvre.
pub fn repondre(demande: &str) -> Option<Reponse> {
    let en = crate::outils::anglais(demande);
    let bas = demande.to_lowercase();
    let fiches = fiches_possibles(demande);
    if MOTS_PLACEMENT.iter().any(|m| bas.contains(m)) && (fiches.contains(&Fiche::Epargne) || fiches.is_empty()) {
        return Some(Reponse::Renvoi(if en {
            "I can help you set money aside, but not choose an investment: for that, ask a financial adviser or your bank.".into()
        } else {
            "Je peux t'aider à mettre de l'argent de côté, pas à choisir un placement : pour ça, vois un conseiller ou ta banque.".into()
        }));
    }
    let fiche = match fiches.as_slice() {
        [] => return None,
        [f] => *f,
        _ => {
            let noms: Vec<&str> = fiches
                .iter()
                .map(|f| match (f, en) {
                    (Fiche::Epargne, false) => "mettre de l'argent de côté",
                    (Fiche::Revisions, false) => "réviser un examen",
                    (Fiche::Clients, false) => "trouver des clients",
                    (Fiche::Epargne, true) => "saving money",
                    (Fiche::Revisions, true) => "revising for an exam",
                    (Fiche::Clients, true) => "finding customers",
                })
                .collect();
            return Some(Reponse::Choisir(if en {
                format!("Which goal do we start with: {} ?", noms.join(" or "))
            } else {
                format!("Par quel but commence-t-on : {} ?", noms.join(" ou "))
            }));
        }
    };
    let delai = delai_semaines(demande);
    let question_delai = || {
        Reponse::Question(if en { "By when? (for example: in 6 months)".into() } else { "Pour quand ? (par exemple : en 6 mois)".into() })
    };
    Some(match fiche {
        Fiche::Epargne => {
            let Some((total, devise)) = montant(demande) else {
                return Some(Reponse::Question(if en { "How much do you want to set aside?".into() } else { "Combien veux-tu mettre de côté ?".into() }));
            };
            let Some(s) = delai else { return Some(question_delai()) };
            fiche_epargne(total, devise, s, en)
        }
        Fiche::Clients => {
            let Some(n) = nombre_de_clients(demande) else {
                return Some(Reponse::Question(if en { "How many new customers do you want?".into() } else { "Combien de nouveaux clients veux-tu trouver ?".into() }));
            };
            let Some(s) = delai else { return Some(question_delai()) };
            fiche_clients(n, s, en)
        }
        Fiche::Revisions => {
            let Some(s) = delai else {
                return Some(Reponse::Question(if en { "When is the exam? (for example: in 8 weeks)".into() } else { "L'examen a lieu dans combien de temps ? (par exemple : dans 8 semaines)".into() }));
            };
            if s < 1.0 {
                return Some(Reponse::Question(if en { "Less than a week: which subject first?".into() } else { "Moins d'une semaine : quelle matière d'abord ?".into() }));
            }
            fiche_revisions(s, en)
        }
    })
}

fn fiche_epargne(total: f64, devise: &str, semaines: f64, en: bool) -> Reponse {
    let mois = semaines * 12.0 / 52.0;
    let par_mois = mois >= 2.0;
    let (part, rythme) = if par_mois {
        (arrondi_haut(total / mois.round()), if en { "per month" } else { "par mois" })
    } else {
        (arrondi_haut(total / semaines.round().max(1.0)), if en { "per week" } else { "par semaine" })
    };
    let d = duree(semaines, en);
    // En anglais la devise va devant (« $1 200 »), en français derrière (« 1 200 € »).
    let somme = |v: f64| if en { format!("{devise}{}", ecrire(v)) } else { format!("{} {devise}", ecrire(v)) };
    let t = somme(total);
    let p = somme(part);
    let moitie = somme(arrondi_haut(total / 2.0));
    let (periode, quand, unite) = match (par_mois, en) {
        (true, false) => ("un mois", "Le jour de la paie", "mois"),
        (false, false) => ("une semaine", "Chaque semaine, le même jour", "semaine"),
        (true, true) => ("one month", "On payday", "month"),
        (false, true) => ("one week", "Every week, on the same day", "week"),
    };
    Reponse::Fiche(if en {
        format!(
            "Goal: set aside {t} in {d}, that is {p} {rythme}.\n\
             1. Write down every expense for {periode} to see where the money goes.\n\
             2. Pick two expenses to cut and note how much they free up.\n\
             3. {quand}, move {p} to a separate account or envelope, with an automatic transfer if you can.\n\
             4. Check the total at the end of each {unite} and adjust if you fall behind.\n\
             This week: choose the account or envelope and set up the first transfer.\n\
             It's working if you have {moitie} halfway through."
        )
    } else {
        format!(
            "But : mettre {t} de côté en {d}, soit {p} {rythme}.\n\
             1. Noter toutes les dépenses pendant {periode} pour voir où part l'argent.\n\
             2. Choisir deux dépenses à réduire et noter ce qu'elles libèrent.\n\
             3. {quand}, mettre {p} sur un compte à part ou dans une enveloppe, par virement automatique si possible.\n\
             4. Vérifier le total à la fin de chaque {unite} et rattraper si on est en retard.\n\
             Cette semaine : choisir le compte ou l'enveloppe et lancer le premier virement.\n\
             Ça marche si tu as {moitie} à mi-parcours."
        )
    })
}

fn fiche_clients(n: u32, semaines: f64, en: bool) -> Reponse {
    let d = duree(semaines, en);
    let semaines_r = semaines.round().max(1.0);
    let mois = (semaines * 12.0 / 52.0).round();
    let par_semaine = n as f64 / semaines_r;
    let rythme = if mois >= 2.0 && n as f64 / mois >= 1.0 && par_semaine < 2.0 {
        let x = ecrire((n as f64 / mois).ceil());
        if en { format!("about {x} new customer(s) per month") } else { format!("environ {x} nouveau(x) client(s) par mois") }
    } else if par_semaine >= 1.0 {
        let x = ecrire(par_semaine.ceil());
        if en { format!("about {x} new customer(s) per week") } else { format!("environ {x} nouveau(x) client(s) par semaine") }
    } else {
        let tous = (semaines_r / n as f64).round();
        if tous < 2.0 {
            if en { "about one new customer per week".to_string() } else { "environ un nouveau client par semaine".to_string() }
        } else if en {
            format!("one new customer every {} weeks", ecrire(tous))
        } else {
            format!("un nouveau client toutes les {} semaines", ecrire(tous))
        }
    };
    let moitie = n.div_ceil(2);
    Reponse::Fiche(if en {
        format!(
            "Goal: {n} new customers in {d}, that is {rythme}.\n\
             1. Write in one sentence who you sell to and what you bring them.\n\
             2. List people or businesses who could buy, longer than your goal.\n\
             3. Contact a few of them every week, the same day, and note each answer.\n\
             4. Ask every new customer for a review or a contact.\n\
             5. Count new customers each week and change the message if nobody answers.\n\
             This week: write the sentence from step 1 and the first ten names on the list.\n\
             It's working if you have {moitie} new customers halfway through."
        )
    } else {
        format!(
            "But : {n} nouveaux clients en {d}, soit {rythme}.\n\
             1. Écrire en une phrase à qui tu vends et ce que tu leur apportes.\n\
             2. Faire la liste des personnes ou entreprises qui pourraient acheter, plus longue que le but.\n\
             3. En contacter quelques-unes chaque semaine, le même jour, et noter chaque réponse.\n\
             4. Demander à chaque nouveau client un avis ou un contact.\n\
             5. Compter les nouveaux clients chaque semaine et changer le message si personne ne répond.\n\
             Cette semaine : écrire la phrase de l'étape 1 et les dix premiers noms de la liste.\n\
             Ça marche si tu as {moitie} nouveaux clients à mi-parcours."
        )
    })
}

fn fiche_revisions(semaines: f64, en: bool) -> Reponse {
    let s = semaines.round().max(1.0);
    let d = duree(semaines, en);
    let etude = if s >= 2.0 { s - 1.0 } else { s };
    let derniere = s >= 2.0;
    Reponse::Fiche(if en {
        let fin = if derniere { "4. Keep the last week for past exam papers, timed, without notes.\n" } else { "" };
        format!(
            "Goal: be ready for the exam in {d}.\n\
             1. List every chapter to know and mark the ones you master least.\n\
             2. Spread them over {} week{}, the weakest first.\n\
             3. Study in short sessions (about 45 minutes), five days a week, and test yourself without notes at the end of each week.\n\
             {fin}\
             This week: make the list of chapters and plan the first three sessions in your calendar.\n\
             It's working if each weekly self-test goes better than the one before.",
            ecrire(etude),
            if etude > 1.0 { "s" } else { "" }
        )
    } else {
        let fin = if derniere { "4. Garder la dernière semaine pour des sujets d'examen, chronométrés, sans notes.\n" } else { "" };
        format!(
            "But : être prêt pour l'examen dans {d}.\n\
             1. Faire la liste des chapitres à savoir et marquer ceux qu'on maîtrise le moins.\n\
             2. Les répartir sur {} semaine{}, les plus faibles d'abord.\n\
             3. Réviser par séances courtes (environ 45 minutes), cinq jours sur sept, et se tester sans notes à la fin de chaque semaine.\n\
             {fin}\
             Cette semaine : faire la liste des chapitres et noter les trois premières séances dans l'agenda.\n\
             Ça marche si chaque test de fin de semaine va mieux que le précédent.",
            ecrire(etude),
            if etude > 1.0 { "s" } else { "" }
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texte(r: Option<Reponse>) -> String {
        match r {
            Some(Reponse::Fiche(t) | Reponse::Question(t) | Reponse::Choisir(t) | Reponse::Renvoi(t)) => t,
            None => String::new(),
        }
    }

    #[test]
    fn epargne_complete() {
        let r = repondre("Je veux mettre 1 000 € de côté en 6 mois");
        let t = texte(r.clone());
        assert!(matches!(r, Some(Reponse::Fiche(_))), "{t}");
        assert!(t.contains("1\u{202f}000 €"), "{t}");
        assert!(t.contains("167 € par mois"), "{t}");
    }

    #[test]
    fn epargne_demande_le_montant_puis_le_delai() {
        assert!(matches!(repondre("Je voudrais économiser de l'argent pour les vacances"), Some(Reponse::Question(q)) if q.contains("Combien")));
        assert!(matches!(repondre("Je voudrais économiser 600 euros"), Some(Reponse::Question(q)) if q.contains("Pour quand")));
    }

    #[test]
    fn clients_complet() {
        let t = texte(repondre("Comment trouver 10 clients d'ici 3 mois pour ma boutique ?"));
        assert!(t.starts_with("But : 10 nouveaux clients en 3 mois"), "{t}");
    }

    #[test]
    fn revisions() {
        let t = texte(repondre("Aide-moi à réviser mon bac, il est dans 8 semaines"));
        assert!(t.contains("dans 8 semaines") && t.contains("sur 7 semaines"), "{t}");
        assert!(matches!(repondre("Je dois réviser pour un examen"), Some(Reponse::Question(_))));
        assert_eq!(repondre("Quand est mon examen ?"), None);
    }

    #[test]
    fn anglais() {
        let t = texte(repondre("I want to save $1,200 in 12 months"));
        // « 1,200 » est ambigu (virgule) : on accepte la question ou la fiche juste, jamais un faux montant.
        assert!(t.contains("How much"), "{t}");
        let t = texte(repondre("I want to save $1200 in 12 months"));
        assert!(t.contains("that is $100 per month"), "{t}");
        let t = texte(repondre("Help me find 4 customers in 8 weeks"));
        assert!(t.starts_with("Goal: 4 new customers in 8 weeks"), "{t}");
        let t = texte(repondre("Help me find 6 new customers in 2 months"));
        assert!(t.contains("about 3 new customer(s) per month"), "{t}");
    }

    #[test]
    fn choix_et_renvoi() {
        assert!(matches!(repondre("Je veux économiser 500 € et trouver des clients"), Some(Reponse::Choisir(_))));
        assert!(matches!(repondre("Je veux investir 5 000 € en bourse"), Some(Reponse::Renvoi(_))));
        assert_eq!(repondre("Quelle heure est-il ?"), None);
        assert_eq!(repondre("Écris au client Dupont pour sa commande"), None);
        assert_eq!(repondre("Comment économiser la batterie ?"), None);
        assert_eq!(repondre("Save this page"), None);
    }

    #[test]
    fn deux_montants_ne_devine_pas() {
        assert!(matches!(repondre("Économiser 300 € ou 500 € en 4 mois"), Some(Reponse::Question(_))));
    }

    #[test]
    fn age_n_est_pas_un_delai() {
        let t = texte(repondre("J'ai 30 ans et je veux économiser 400 € en 4 mois"));
        assert!(t.contains("soit 100 € par mois"), "{t}");
        let t = texte(repondre("Save 300 dollars in 2 weeks"));
        assert!(t.contains("Every week") && t.contains("each week"), "{t}");
    }
}
