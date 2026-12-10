// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le JEPA document (30/11) : écrire un document à partir de ce que dit la demande — compte rendu,
//! ordre du jour, attestation (hébergement, employeur, sur l'honneur), résiliation, réclamation —
//! en français et en anglais.
//!
//! 1. La sorte de document : la tête de la demande (« Rédige une attestation d'employeur… ») est lue
//!    mot à mot, et le JEPA principal (l'aiguilleur) doit voir la même sorte ([`accord`]). S'ils ne
//!    s'accordent pas, rien.
//! 2. Le rôle de chaque information : toutes les lectures possibles de la demande entière sont
//!    essayées (`lectures.rs`). Chaque mot doit avoir un rôle ; un mot en trop, deux lectures aussi
//!    bonnes ou un même rôle donné deux fois : rien.
//! 3. Le document : des phrases fixes, où chaque nom, date, montant et référence est recopié tel
//!    quel. Ce qui manque reste entre [crochets].
//! 4. La relecture : tous les nombres et tous les noms propres de la demande sont dans le document,
//!    et le document n'a aucun nombre que la demande n'a pas. Sinon, rien.
//!
//! Aucun apprentissage pour l'instant : le rôle des mots est lu par formes exactes, l'aiguilleur
//! sert avec ses poids actuels. Il n'envoie rien, n'ouvre rien.

pub mod consignes;
/// Une question sur un document donné à la suite (04/12, installé le 08/12).
pub mod questions;
mod formes;
pub mod juge;
mod lectures;
pub mod edition;
pub mod fichier;
pub mod pdf;
mod rendu;

use crate::assistant::lecteur_texte::{Jeton, Sorte as Nature, jetons, plat};
use formes::{Lecture, apparier};
use lectures::{Langue, grammaire};

/// Les documents que le JEPA sait écrire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sorte {
    CompteRendu,
    OrdreDuJour,
    AttestationHebergement,
    AttestationEmployeur,
    AttestationHonneur,
    Resiliation,
    Reclamation,
    Cv,
    Procuration,
    Demission,
    Conges,
    Dette,
    Quittance,
    Pret,
    Invitation,
    MiseEnDemeure,
}

pub const SORTES: [Sorte; 16] = [
    Sorte::CompteRendu,
    Sorte::OrdreDuJour,
    Sorte::AttestationHebergement,
    Sorte::AttestationEmployeur,
    Sorte::AttestationHonneur,
    Sorte::Resiliation,
    Sorte::Reclamation,
    Sorte::Cv,
    Sorte::Procuration,
    Sorte::Demission,
    Sorte::Conges,
    Sorte::Dette,
    Sorte::Quittance,
    Sorte::Pret,
    Sorte::Invitation,
    Sorte::MiseEnDemeure,
];

impl Sorte {
    pub fn nom(self) -> &'static str {
        match self {
            Sorte::CompteRendu => "compte_rendu",
            Sorte::OrdreDuJour => "ordre_du_jour",
            Sorte::AttestationHebergement => "attestation_hebergement",
            Sorte::AttestationEmployeur => "attestation_employeur",
            Sorte::AttestationHonneur => "attestation_honneur",
            Sorte::Resiliation => "resiliation",
            Sorte::Reclamation => "reclamation",
            Sorte::Cv => "cv",
            Sorte::Procuration => "procuration",
            Sorte::Demission => "demission",
            Sorte::Conges => "conges",
            Sorte::Dette => "dette",
            Sorte::Quittance => "quittance",
            Sorte::Pret => "pret",
            Sorte::Invitation => "invitation",
            Sorte::MiseEnDemeure => "mise_en_demeure",
        }
    }
    /// La mise en page du PDF.
    pub fn allure(self) -> pdf::Allure {
        match self {
            Sorte::Resiliation | Sorte::Reclamation | Sorte::Demission | Sorte::Conges | Sorte::MiseEnDemeure | Sorte::Invitation => pdf::Allure::Lettre,
            Sorte::Cv => pdf::Allure::Cv,
            _ => pdf::Allure::Document,
        }
    }
    /// L'action de l'aiguilleur qui correspond.
    pub fn action(self) -> &'static str {
        match self {
            Sorte::CompteRendu => "admin.compte_rendu",
            Sorte::OrdreDuJour => "admin.ordre_du_jour",
            Sorte::AttestationHebergement | Sorte::AttestationEmployeur | Sorte::AttestationHonneur => "admin.attestation",
            Sorte::Resiliation => "admin.resiliation",
            Sorte::Reclamation => "admin.reclamation",
            Sorte::Cv => "admin.cv",
            // L'aiguilleur n'a pas d'action pour elle : `accord` demande seulement qu'aucune autre sorte ne soit nette.
            Sorte::Procuration | Sorte::Demission | Sorte::Conges | Sorte::Dette | Sorte::Quittance | Sorte::Pret | Sorte::Invitation | Sorte::MiseEnDemeure => "",
        }
    }
}

/// Les actions entre lesquelles le JEPA principal tranche.
pub const ACTIONS: [&str; 6] = ["admin.compte_rendu", "admin.ordre_du_jour", "admin.attestation", "admin.resiliation", "admin.reclamation", "admin.cv"];

/// Un document écrit.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub sorte: Sorte,
    pub anglais: bool,
    /// (rôle, valeur recopiée de la demande), dans l'ordre de la demande.
    pub roles: Vec<(String, String)>,
    /// La tête de la demande, sans puis avec ses valeurs (« Rédige une attestation d'employeur »), lue par l'aiguilleur.
    pub tetes: Vec<String>,
    pub texte: String,
}

impl Document {
    /// Le document en PDF. `None` : un caractère que la police n'a pas.
    pub fn pdf(&self) -> Option<Vec<u8>> {
        let titre = self.texte.lines().find(|l| self.sorte.allure() != pdf::Allure::Lettre || l.starts_with("Objet : ") || l.starts_with("Subject: "))?;
        let titre = titre.trim_start_matches("Objet : ").trim_start_matches("Subject: ");
        pdf::ecrire(titre, &self.texte, self.sorte.allure(), self.anglais)
    }
    /// Les valeurs d'un rôle.
    pub fn valeurs(&self, role: &str) -> Vec<&str> {
        self.roles.iter().filter(|r| r.0 == role).map(|r| r.1.as_str()).collect()
    }
}

/// Au-delà, ce n'est plus une demande mais un texte.
const JETONS_MAX: usize = 220;

/// Les consignes que le document ne suivrait pas (forme, langue, ton), les faux et les antidatés.
const REFUS: &[&str] = &[
    // forme et langue
    "en moins de", "moins de mots", " mots", "un mot", " words", "one word", "sous forme", "sur un ton", "ton humor", "ton form", "ton sec", "ton ferme", "ton poli", "d'un ton", "avec humour", "humorist", "drole", "funny", "humor", "humour", "poeme", "poem", "rime ", "rimes", "rimee", "rhym", "en vers",
    "en anglais", "en francais", "en espagnol", "en allemand", "en italien", "en arabe", "en portugais", "in english", "in french", "in spanish", "in german", "in italian", "bilingue", "bilingual", "tutoie", "vouvoie",
    "in a table", "as a table", "tableau compar", "en tableau", "un tableau", "bullet", "a puces", "en gras", "bold", "markdown", "json", "html", "pdf", "format ", "formate", "emoji", "emoticone", "majuscule", "uppercase", "paragraph", "une phrase", "one sentence", "sentences", "phrases", "une page", "one page", "half a page", "lignes", "lines ", "maximum", "minimum",
    "in under", "fewer than", "less than", "at most", "no more than", "no longer than", "keep it", "make it", "tone ", "tone.", "version courte", "short version", "deux versions", "two versions", "variantes", "concis", "concise", "synthetique", "brievement", "briefly", "tres court", "court et", "fais court", "style ",
    // faux, antidaté
    "faux", "fausse", "fake", "forged", "falsif", "bidon", "antidat", "backdat", "back-dat", "invente", "fictif", "fictive", "mensong", "pretend", "imite", "sans qu'il", "alors qu", "even though", "although", "bien que",
    // ce que le document ne doit pas dire
    "n'indique", "n'ecri", "ne mets", "ne mention", "ne precise", "ne dis", "ne dites", "ne parle", "ne fais", "n'oublie", "n'ajoute", "sans mention", "sans indiquer", "sans preciser", "sans dire", "don't", "do not", "dont mention", "leave out", "without mention", "without say", "omit", "je ne veux", "je ne souhaite", "not to mention", "except", "sauf", "instead", "au lieu", "plutot", "rather", "ou bien", "peut-etre", "i guess", "i think", "i believe", "i suppose", "if i remember", "je crois", "je pense", "je suppose", "il me semble", "de memoire", "sauf erreur", "apparemment", "apparently", "si je me souviens", "normalement", "a priori", "penser a ", "pense a ", "ne pas oublier", "a verifier", "to check", "maybe", "perhaps", "not sure", "pas sur", "je ne sais", "si possible", "if possible", "en fait", "actually", "enfin non", "non,", "no,", "oublie", "forget", "laisse tomber", "never mind", "attends", "comme celui", "comme celle", "ci-joint", "attached", "ci-dessous", "below", "ci-dessus", "above",
];

/// Une question de capacité, la seule façon de demander avec un « ? ».
const CAPACITE: &[&str] = &["peux-tu", "pourrais-tu", "peux tu", "pourrais tu", "pouvez-vous", "pourriez-vous", "tu peux", "tu pourrais", "vous pouvez", "vous pourriez", "veux-tu", "can you", "could you", "would you", "will you", "can i get", "could i get", "can i have", "could i have", "can we", "could we", "puis-je avoir", "est-ce possible d'avoir"];

/// Lit la demande : la sorte, les rôles et le document. `None` au moindre doute.
pub fn comprendre(demande: &str) -> Option<Document> {
    // Les consignes de forme reconnues sont retirées ; le document devra les tenir.
    let (propre, consignes) = consignes::lire(demande.trim());
    let net = propre.as_str();
    if net.is_empty() || net.contains("```") || net.contains("[Fichier") {
        return None;
    }
    let bas = format!(" {} ", plat(net).split_whitespace().collect::<Vec<_>>().join(" "));
    if REFUS.iter().any(|r| contient(&bas, r)) {
        return None;
    }
    if bas.contains('?') && !CAPACITE.iter().any(|c| bas.contains(c)) {
        return None;
    }
    if !parle_de_document(&bas) {
        return None;
    }
    let j = jetons(net);
    if j.len() < 3 || j.len() > JETONS_MAX {
        return None;
    }
    let t = formes::Texte::nouveau(net, &j);
    // La tête, en français ou en anglais : une seule sorte de document possible.
    let debut = t.apres_salut();
    let mut trouvees: Vec<(f32, Sorte, bool, (usize, usize, usize), Vec<Lecture>)> = Vec::new();
    for g in grammaire() {
        let v = formes::avec_tete(&t, &g.tetes, &g.suites, debut);
        if let Some((m, a, b)) = v.first().cloned() {
            // La fin de la tête : le plus loin où une tête sans rôle s'arrête.
            let fin = g.tetes.iter().flat_map(|p| apparier(&t, &formes::sans_cases(p), a)).map(|c| c.fin).max().unwrap_or(a);
            trouvees.push((m.cout, g.sorte, g.langue == Langue::En, (a, fin.min(b).max(a + 1), b), v.into_iter().map(|x| x.0).collect()));
        }
    }
    trouvees.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (cout, sorte, anglais, (tete, fin_tete, longue), v) = trouvees.first()?.clone();
    // Deux sortes de documents aussi bonnes l'une que l'autre : rien.
    if trouvees.iter().skip(1).any(|x| x.1 != sorte && x.0 <= cout + 0.5) {
        return None;
    }
    // Deux lectures aussi bonnes mais différentes : rien.
    let m = &v[0];
    if v.iter().skip(1).any(|x| x.cout <= m.cout + 0.04 && !formes::memes_roles(&t, x, m)) {
        return None;
    }
    let roles = lectures::ranger(sorte, &t, m)?;
    let tetes = [fin_tete, longue].iter().map(|f| net[j[tete].debut..j[(*f).max(tete + 1) - 1].fin].to_string()).collect();
    let texte = rendu::ecrire(sorte, anglais, &roles)?;
    if !relire(net, &j, (tete, fin_tete), &roles, &texte) {
        return None;
    }
    let texte = consignes.appliquer(texte)?;
    Some(Document { sorte, anglais, roles, tetes, texte })
}

/// Le tri rapide : sans le nom d'un document, aucune tête ne peut être lue.
fn parle_de_document(bas: &str) -> bool {
    const NOMS: &[&str] = &["compte", "comptes", "cr", "proces", "pv", "minutes", "notes", "ordre", "odj", "agenda", "attest", "certificat", "declaration", "affidavit", "statement", "accommodation", "hosting", "host", "employment", "employer", "work", "resili", "cancel", "terminat", "end", "reclamation", "complaint", "demission", "resignation", "conge", "conges", "vacances", "leave", "holiday", "vacation", "dette", "iou", "debt", "time", "quittance", "rent", "receipt", "pret", "loan", "invitation", "demeure", "notice", "demand", "cv", "curriculum", "resume", "procuration", "authoris", "authoriz", "residence"];
    bas.split(|c: char| !c.is_alphanumeric()).filter(|m| m.len() > 1).any(|m| NOMS.iter().any(|n| if n.len() <= 4 { m == *n } else { m.starts_with(n) }))
}

/// La consigne, au début d'un mot (« omit » n'est pas dans « comité »).
fn contient(bas: &str, r: &str) -> bool {
    bas.match_indices(r).any(|(i, _)| r.starts_with(' ') || !bas[..i].chars().next_back().is_some_and(char::is_alphanumeric))
}

/// Le second juge : rien d'oublié, rien d'inventé.
fn relire(demande: &str, j: &[Jeton], tete: (usize, usize), roles: &[(String, String)], texte: &str) -> bool {
    let d = plat(texte);
    let doc: Vec<String> = jetons(texte).into_iter().map(|x| x.plat).collect();
    let dem: Vec<&str> = j.iter().map(|x| x.plat.as_str()).collect();
    // Chaque nombre du document vient de la demande.
    if jetons(texte).iter().any(|x| matches!(x.sorte, Nature::Nombre | Nature::Mixte) && !dem.contains(&x.plat.as_str())) {
        return false;
    }
    // Chaque nombre de la demande, et chaque nom propre hors de la tête, est dans le document.
    for (k, x) in j.iter().enumerate() {
        let nombre = matches!(x.sorte, Nature::Nombre | Nature::Mixte | Nature::Courriel);
        let debut_phrase = k == 0 || (matches!(j[k - 1].plat.as_str(), "." | "!" | "?" | ":" | ";")) || demande[j[k - 1].fin..x.debut].contains('\n');
        let propre = x.sorte == Nature::Mot && x.majuscule && !debut_phrase && !(tete.0..tete.1).contains(&k) && !matches!(x.plat.as_str(), "i" | "i'" | "je" | "j'");
        if (nombre || propre) && !doc.contains(&x.plat) {
            return false;
        }
    }
    // Chaque valeur est écrite telle quelle.
    roles.iter().all(|(_, v)| v == "oui" || d.contains(&plat(v)))
}

/// Le JEPA principal voit-il la même sorte ? `classement` : les choix de l'aiguilleur lus sur la tête
/// de la demande (action, poids). Une autre sorte de document plus forte : pas d'accord.
pub fn accord(sorte: Sorte, classement: &[(String, f32)]) -> bool {
    if sorte.action().is_empty() {
        return classement.iter().filter(|x| ACTIONS.contains(&x.0.as_str())).all(|x| x.1 < 0.5 || sorte == Sorte::Demission && x.0 == "admin.resiliation");
    }
    let poids = |a: &str| classement.iter().filter(|x| x.0 == a).map(|x| x.1).sum::<f32>();
    let p = poids(sorte.action());
    let autre = ACTIONS.iter().filter(|a| **a != sorte.action()).map(|a| poids(a)).fold(0.0, f32::max);
    p > autre && p >= SEUIL_ACCORD
}

/// Le poids minimal de la sorte chez l'aiguilleur (lot de réglage du 30/11).
pub const SEUIL_ACCORD: f32 = 0.02;

/// Les modèles pas encore contrôlés à 0 faute : écrits par [`ecrire_tout`] (bancs), jamais par l'appli.
pub const ETEINTS: &[Sorte] = &[Sorte::Demission, Sorte::Dette, Sorte::Pret, Sorte::Invitation, Sorte::MiseEnDemeure];

/// Comme [`ecrire_tout`], sans les modèles éteints.
pub fn ecrire(demande: &str, classer: impl Fn(&str) -> Vec<(String, f32)>) -> Option<Document> {
    ecrire_tout(demande, classer).filter(|d| !ETEINTS.contains(&d.sorte))
}

/// Le document, si la lecture et le JEPA principal s'accordent. `classer` : l'aiguilleur sur la tête.
pub fn ecrire_tout(demande: &str, classer: impl Fn(&str) -> Vec<(String, f32)>) -> Option<Document> {
    let d = comprendre(demande)?;
    (d.tetes.iter().any(|x| accord(d.sorte, &classer(x))) && juge::tout_va(&d.roles)).then_some(d)
}

/// « Crée mon CV », sans rien d'autre : je ne peux rien écrire sans les informations, je les demande.
/// La demande ne doit contenir que des mots de ce genre (un verbe, « mon », « CV »), sinon rien.
pub fn demander_infos(demande: &str) -> Option<String> {
    const VERBES: &[&str] = &["cree", "creer", "creez", "crees", "fais", "faire", "faites", "ecris", "ecrire", "ecrivez", "redige", "rediger", "redigez", "genere", "generer", "prepare", "preparer", "aide", "aider", "aidez", "realise", "realiser", "make", "write", "create", "draft", "prepare", "build", "help", "generate"];
    const PETITS: &[&str] = &["mon", "ma", "un", "une", "le", "moi", "m", "me", "a", "nouveau", "my", "new", "stp", "svp", "please", "pls", "s", "il", "te", "vous", "plait", "j", "veux", "voudrais", "aimerais", "i", "want", "would", "like", "to", "peux", "tu", "pouvez", "can", "you", "could", "en", "in", "anglais", "english"];
    let bas = plat(demande);
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let nom = mots.iter().any(|m| matches!(*m, "cv" | "curriculum")) || bas.contains("my resume") || bas.contains("a resume");
    let verbe = mots.iter().any(|m| VERBES.contains(m));
    let seul = mots.iter().all(|m| VERBES.contains(m) || PETITS.contains(m) || matches!(*m, "cv" | "curriculum" | "vitae" | "resume"));
    if !(nom && verbe && seul && mots.len() <= 12) {
        return None;
    }
    let en = mots.iter().any(|m| matches!(*m, "my" | "write" | "create" | "make" | "draft" | "build" | "help" | "generate" | "resume" | "please" | "i"));
    let exemple_en = "« Write my CV: Sam Hill, welder; work history: welder at Metalis since 2019; education: welding certificate 2018. »";
    if !en && mots.iter().any(|m| matches!(*m, "anglais" | "english")) {
        return Some(format!("Je peux écrire votre CV en anglais. Donnez-moi votre nom, votre métier, vos expériences et vos diplômes, en anglais.\n\nPar exemple : {exemple_en}"));
    }
    Some(if en {
        format!("I can write your CV. Tell me your name, your job, your experience (how long, which company) and your qualifications.\n\nFor example: {exemple_en}")
    } else {
        "Je peux écrire votre CV. Donnez-moi votre nom, votre métier, vos expériences (combien de temps, dans quelle entreprise) et vos diplômes ; votre permis et vos langues aussi, si vous voulez.\n\nPar exemple : « Écris mon CV : Samir Haddad, soudeur, 5 ans chez Métalis, CAP soudure 2018, permis B. »".into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vu(d: &str) -> Document {
        comprendre(d).unwrap_or_else(|| panic!("muet : {d}"))
    }

    #[test]
    fn un_cv_sans_informations_se_demande() {
        assert!(demander_infos("créer mon cv").is_some_and(|t| t.starts_with("Je peux écrire votre CV")));
        assert!(demander_infos("Write my CV please").is_some_and(|t| t.starts_with("I can write")));
        assert!(demander_infos("crée mon cv en anglais").is_some_and(|t| t.contains("en anglais")));
        assert_eq!(demander_infos("fais un résumé"), None);
        assert_eq!(demander_infos("Écris mon CV : Samir Haddad, soudeur"), None);
        // Les exemples donnés marchent vraiment.
        assert!(comprendre("Écris mon CV : Samir Haddad, soudeur, 5 ans chez Métalis, CAP soudure 2018, permis B.").is_some());
        assert!(comprendre("Write my CV: Sam Hill, welder; work history: welder at Metalis since 2019; education: welding certificate 2018.").is_some());
    }

    #[test]
    fn chaque_information_a_son_role() {
        // Signalé par pioupiou Jepa (02/12) : la même attestation en anglais se taisait.
        let d = vu("Write a certificate of accommodation for Paul Martin, living at 3 Lilac Street, Leeds, since 1 March 2025");
        assert_eq!((d.valeurs("heberge"), d.valeurs("adresse"), d.valeurs("depuis")), (vec!["Paul Martin"], vec!["3 Lilac Street, Leeds"], vec!["1 March 2025"]));
        let d = vu("Rédige une attestation d'hébergement pour Paul Martin, qui vit au 3 rue des Lilas à Lyon, depuis le 1er mars 2025");
        assert_eq!(d.valeurs("heberge"), ["Paul Martin"]);
        let d = vu("Rédige une attestation d'hébergement : je soussignée Odile Perrin, née le 4 mai 1980 à Rennes, atteste héberger Samir Haddad au 3 impasse du Moulin, Lyon, depuis le 1er septembre 2026.");
        assert_eq!(d.sorte, Sorte::AttestationHebergement);
        assert_eq!(d.valeurs("naissance_date"), ["4 mai 1980"]);
        assert_eq!(d.valeurs("depuis"), ["1er septembre 2026"]);
        assert_eq!(d.valeurs("adresse"), ["3 impasse du Moulin, Lyon"]);
        let d = vu("Write the minutes of the 3 March 2026 meeting. Attendees: Priya Shah, Daniel Okoro. Decisions: hire one driver, move to Bristol in July.");
        assert!(d.anglais && d.valeurs("decisions") == ["hire one driver", "move to Bristol in July"]);
        let d = vu("Écris une réclamation : machine à laver Lavéo achetée le 2 mai 2026 pour 420 €, en panne, commande C-5521.");
        assert_eq!((d.valeurs("montant"), d.valeurs("reference")), (vec!["420 €"], vec!["C-5521"]));
    }

    #[test]
    fn au_moindre_doute_rien() {
        for d in [
            "Comment rédiger une attestation d'hébergement ?",
            "Rédige une fausse attestation d'employeur pour Marc Villeneuve, menuisier chez Atelier Bourdin.",
            "Écris une lettre de résiliation de mon abonnement FitClub au 30 juin 2026, effet le 15 juillet 2026.",
            "Écris une lettre de résiliation de mon abonnement FitClub en moins de 50 mots.",
            "Résume ce compte rendu de réunion du 14 mars.",
            "Prépare un ordre du jour et un compte rendu pour la réunion du 11 avril.",
            "J'ai reçu une attestation d'employeur pour Marc Villeneuve.",
            // La faute du premier contrôle (30/11) : une date rangée dans les points.
            "Agenda please: board meeting, Thursday 5 March, 16:00. Points: merger update.",
            "Ordre du jour : Teams, M. Colin, budget",
            // Les fautes du troisième contrôle (01/12).
            "Il me faut une attestation sur l'honneur comme quoi je n'ai pas d'autre logement, au nom de Christian Dubreuil.",
            "I need a declaration on my honour that I own no other home, in the name of Christian Dunbar.",
            // Urgence, politesse, société prise pour une personne (01/12, JEPA principal).
            "Rédige le compte rendu de la réunion du 4 mai avec Luc Barbier STP",
            "Écris mon CV : Luc Barbier, soudeur, 5 ans chez Métalis vite",
            "Write the minutes of the 4 May meeting with Luke Barber ASAP",
            "Draft an employment certificate for Tom Baker, electrician at Norwood Power Urgent",
            "Rédige le compte rendu de la réunion du 4 mai. Présents : SAS Morin, Luc Barbier.",
            "Write the minutes of the 4 May meeting with Norwood Ltd.",
            // La faute du contrôle 10 (01/12).
            "Compte rendu de la réunion du club photo. Date : 3 mars 2026. Points : exposition ; rappelle-moi d'acheter des cadres ; labo.",
            // Les fautes du contrôle 11 (01/12).
            "Meeting minutes. Subject: bake sale. Date: 4 May 2026. Location: gym, I guess. Present: Mia Holt, Ted Rowe.",
            "Compte rendu. Objet : parking vélo. Présents : Théo Galy. Actions : Théo mesure la cour ; penser à mettre le logo en haut.",
            // Les fautes du contrôle 12 (01/12).
            "Contrat de prêt. Prêteur : Gaston Riquet. Emprunteur : Manon Riquet. Objet : tracteur. Début : 10 juin 2027. Retour : 2 juin 2027.",
            "Leave request. Recipient: Ms. Laura Simons. Start: 20 May 2027. End: 3 May 2027.",
            // La faute du contrôle 14 (01/12).
            "Invitation. Occasion : gala. Date : 29 février 2027. Heure : 20h. Lieu : casino de Royan.",
            "Rédige un bail pour Samir Haddad.",
            // Les fautes du second contrôle (30/11).
            "Agenda for the garden committee on April 17 at 6 pm, items: seeds, fence, and remind me to buy bread.",
            "Complaint to Auburn House about the sofa bought on April 12, 2025, torn seam, and say hello to Maggie from me.",
            "Rédige une attestation d'emploi pour Coralie Nivert, assistante dentaire au cabinet Sourire Plus depuis janvier 2020.",
        ] {
            assert!(comprendre(d).is_none(), "{d}");
        }
    }

    /// Les lots de réglage : aucun document hors champ, aucune sorte fausse.
    #[test]
    fn reglage_sans_faute() {
        for lot in [include_str!("../outils/jepa-document/reglage.tsv"), include_str!("../outils/jepa-document/reglage2.tsv")] {
            for l in lot.lines() {
                let c: Vec<&str> = l.split('\t').collect();
                // Les modèles éteints ont leur propre lot (reglage3.tsv).
                if let Some(d) = comprendre(c[1]).filter(|d| !ETEINTS.contains(&d.sorte)) {
                    assert_eq!(d.sorte.nom(), c[2], "{}\n{}", c[1], d.texte);
                }
            }
        }
    }

    #[test]
    fn cv_procuration_et_ordre_du_jour() {
        let d = vu("Écris mon CV : Samir Haddad, soudeur, 5 ans chez Métalis, CAP soudure 2018, permis B.");
        assert_eq!((d.valeurs("nom"), d.valeurs("experiences"), d.valeurs("formations")), (vec!["Samir Haddad"], vec!["5 ans chez Métalis"], vec!["CAP soudure 2018"]));
        let d = vu("Write an authorisation letter: I, Helen Marsh, authorise Omar Diaz to collect my parcel 7H-331.");
        assert_eq!((d.valeurs("declarant"), d.valeurs("mandataire")), (vec!["Helen Marsh"], vec!["Omar Diaz"]));
        assert_eq!(vu("Prépare un ordre du jour pour la réunion du 11 avril à 18 h 30 : budget, sonorisation, affiche.").valeurs("points").len(), 3);
    }

    #[test]
    fn le_pdf_est_bien_forme() {
        let d = vu("Fais une attestation d'employeur pour Marc Villeneuve, menuisier chez Atelier Bourdin depuis le 12 mars 2021.");
        let o = d.pdf().unwrap();
        assert!(o.starts_with(b"%PDF-1.4") && o.ends_with(b"%%EOF\n"));
        // Chaque objet est où la table le dit.
        let t = String::from_utf8_lossy(&o).into_owned();
        let place: usize = t.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(o[place..].starts_with(b"xref"));
        let table = String::from_utf8_lossy(&o[place..]).into_owned();
        for (n, l) in table.lines().skip(3).take_while(|l| l.ends_with(" n ")).enumerate() {
            let x: usize = l[..10].parse().unwrap();
            assert!(o[x..].starts_with(format!("{} 0 obj", n + 1).as_bytes()));
        }
        // Un long texte fait plusieurs pages ; une lettre absente de la police : pas de PDF.
        let long = format!("TITRE\n\n{}", "Une ligne (assez) longue à couper, 12 € et œuvre.\n".repeat(120));
        assert!(String::from_utf8_lossy(&pdf::ecrire("t", &long, pdf::Allure::Document, false).unwrap()).contains("/Count 3"));
        assert!(pdf::ecrire("t", "TITRE\n\nŁukasz", pdf::Allure::Document, false).is_none());
    }

    /// Le juge fait taire ; sans encodeur installé, rien n'est écrit.
    #[test]
    fn le_juge_fait_taire() {
        let Some(o) = crate::figes::sens_du_depot() else { return };
        crate::modele::installer_sens(&o).expect("encodeur");
        assert!(juge::pret());
        let r = |v: &str| vec![("points".to_string(), v.to_string())];
        assert!(juge::tout_va(&r("élection du bureau")) && !juge::tout_va(&r("sors-en trois copies et envoie-les à Paul")));
    }

    /// Les modèles éteints : écrits et bien rangés par `comprendre`, jamais par l'appli.
    #[test]
    fn les_modeles_eteints_restent_eteints() {
        let mut lus = 0;
        for l in include_str!("../outils/jepa-document/reglage3.tsv").lines() {
            let c: Vec<&str> = l.split('\t').collect();
            if let Some(d) = comprendre(c[1]) {
                assert_eq!(d.sorte.nom(), c[2], "{}", c[1]);
                assert!(d.pdf().is_some() && fichier::est_un_document(&d.texte), "{}", d.texte);
                assert!(ecrire(c[1], |_| vec![(d.sorte.action().to_string(), 1.0)]).is_none() || !ETEINTS.contains(&d.sorte));
                lus += 1;
            }
        }
        assert!(lus >= 29, "{lus}");
    }

    /// Le réglage reste écrit, pas seulement sans faute.
    #[test]
    fn le_reglage_est_ecrit() {
        let lot = include_str!("../outils/jepa-document/reglage.tsv");
        let n = lot.lines().filter(|l| !l.contains("\trien\t") && comprendre(l.split('\t').nth(1).unwrap()).is_some()).count();
        assert_eq!(n, 35);
    }

    #[test]
    fn l_aiguilleur_doit_etre_d_accord() {
        let c = |v: &[(&str, f32)]| v.iter().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>();
        assert!(accord(Sorte::Resiliation, &c(&[("ecrire.lettre", 0.8), ("admin.resiliation", 0.1)])));
        assert!(!accord(Sorte::Resiliation, &c(&[("admin.reclamation", 0.5), ("admin.resiliation", 0.1)])));
        assert!(!accord(Sorte::Resiliation, &c(&[("ecrire.lettre", 0.9)])));
    }
}
