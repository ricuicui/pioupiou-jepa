// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Écrire un courrier avec les mots mêmes de la demande, en français et en anglais (01/12, demande de Tony) :
//! « Écris une lettre à mon propriétaire pour signaler une fuite d'eau » → « Je vous écris pour vous signaler une
//! fuite d'eau… ».
//!
//! - En dernier : quand Pioupiou n'a rien écrit, hésite entre des modèles, ou que la lettre écrite perd un nom, un
//!   nombre ou le motif dit ([`a_perdu`]).
//! - Rien n'est inventé : le but est recopié ; seuls changent « lui / les » → « vous », « son aide » → « votre aide »
//!   (remerciement) et la forme du verbe en anglais. Au moindre mot qui parle du destinataire à la troisième personne
//!   ailleurs (« s'il peut venir »), rien.
//! - L'aiguilleur doit voir un courrier ([`ACTIONS`]) ; la prudence passe devant (`appels.rs`).

pub mod lettre;

/// Les familles d'actions d'un courrier.
pub const ACTIONS: &[&str] = &["ecrire.", "admin.", "courriel.", "telephone.ecrire", "telephone.messagerie", "telephone.sms", "reseau.", "agenda.", "devis.", "facture.", "client.", "rappel.", "voyage."];

/// Une demande de courrier lue.
#[derive(Clone, Debug, PartialEq)]
struct Lu {
    en: bool,
    /// Le destinataire, tel qu'il est écrit (vide : pas dit).
    a: String,
    but: But,
}

#[derive(Clone, Debug, PartialEq)]
enum But {
    /// « lui dire que je serai en retard » : la phrase.
    Dire(String),
    /// « signaler une fuite d'eau » : (verbe à l'infinitif, suite).
    Faire(String, String),
    /// « about the leak » : le sujet.
    Sujet(String),
}

const SORTES_FR: &[&str] = &["mail", "e-mail", "email", "mél", "courriel", "lettre", "mot", "message", "courrier", "petit mot", "petit mail", "petit message", "court courriel", "court mail", "court e-mail", "court message", "court mot", "bref message", "bref courriel", "bref mail", "courte lettre", "petite lettre", "petit courriel", "petit e-mail"];
const SORTES_EN: &[&str] = &["email", "e-mail", "mail", "letter", "note", "message", "short email", "short note", "quick email", "quick note", "short message", "short letter", "brief email", "brief note", "brief message", "quick message", "short e-mail"];

/// Verbes du but, en français : (infinitif, « vous » se met devant, objet du courrier, phrase de fin).
const VERBES_FR: &[(&str, bool, &str, &str)] = &[
    ("demander", true, "Demande", "Je vous remercie par avance de votre réponse."),
    ("signaler", true, "Signalement", "Je vous remercie de me dire quelle suite vous y donnerez."),
    ("annoncer", true, "Information", ""),
    ("proposer", true, "Proposition", "Dites-moi si cela vous convient."),
    ("rappeler", true, "Rappel", ""),
    ("confirmer", true, "Confirmation", ""),
    ("informer", true, "Information", ""),
    ("prévenir", true, "Information", ""),
    ("avertir", true, "Information", ""),
    ("remercier", true, "Remerciements", "Merci encore !"),
    ("inviter", true, "Invitation", "J'espère que vous pourrez venir."),
    ("féliciter", true, "Félicitations", "Encore bravo !"),
    ("présenter", true, "Présentation", ""),
    ("déclarer", false, "Déclaration", "Je vous remercie de me dire quelle suite vous y donnerez."),
    ("annuler", false, "Annulation", "Merci de me confirmer que c'est bien noté."),
    ("reporter", false, "Report", "Merci de me dire si cela vous convient."),
    ("décaler", false, "Report", "Merci de me dire si cela vous convient."),
    ("contester", false, "Contestation", "Je vous remercie par avance de votre réponse."),
    ("prendre", false, "Demande", "Merci de me dire quand cela vous convient."),
    ("réserver", false, "Réservation", "Merci de me confirmer que c'est bien noté."),
    ("commander", false, "Commande", "Merci de me confirmer que c'est bien noté."),
    ("résilier", false, "Résiliation", "Merci de me confirmer que c'est bien noté."),
    ("réclamer", true, "Réclamation", "Je vous remercie par avance de votre réponse."),
    ("obtenir", false, "Demande", "Je vous remercie par avance de votre réponse."),
];

/// Les mêmes, en anglais : (verbe, « you » se met derrière, objet, fin).
const VERBES_EN: &[(&str, bool, &str, &str)] = &[
    ("ask", false, "Request", "Thank you in advance for your reply."),
    ("request", false, "Request", "Thank you in advance for your reply."),
    ("report", false, "Report", "Please let me know what happens next."),
    ("tell", true, "Information", ""),
    ("inform", true, "Information", ""),
    ("remind", true, "Reminder", ""),
    ("thank", true, "Thank you", ""),
    ("invite", true, "Invitation", "I hope you can come."),
    ("congratulate", true, "Congratulations", "Well done again!"),
    ("propose", false, "Proposal", "Please let me know if this suits you."),
    ("suggest", false, "Proposal", "Please let me know if this suits you."),
    ("confirm", false, "Confirmation", ""),
    ("cancel", false, "Cancellation", "Please confirm that you have received this message."),
    ("postpone", false, "Change of date", "Please let me know if this suits you."),
    ("reschedule", false, "Change of date", "Please let me know if this suits you."),
    ("contest", false, "Dispute", "Thank you in advance for your reply."),
    ("dispute", false, "Dispute", "Thank you in advance for your reply."),
    ("complain", false, "Complaint", "Thank you in advance for your reply."),
    ("apologise", false, "Apology", ""),
    ("apologize", false, "Apology", ""),
    ("book", false, "Booking", "Please confirm that you have received this message."),
    ("make", false, "Request", "Please let me know when it suits you."),
    ("order", false, "Order", "Please confirm that you have received this message."),
    ("announce", false, "Information", ""),
    ("declare", false, "Report", "Please let me know what happens next."),
];
/// « asking for » → « ask for ».
const GERONDIFS: &[(&str, &str)] = &[
    ("asking", "ask"), ("requesting", "request"), ("reporting", "report"), ("telling", "tell"), ("informing", "inform"), ("reminding", "remind"), ("thanking", "thank"), ("inviting", "invite"),
    ("congratulating", "congratulate"), ("proposing", "propose"), ("suggesting", "suggest"), ("confirming", "confirm"), ("cancelling", "cancel"), ("canceling", "cancel"), ("postponing", "postpone"),
    ("rescheduling", "reschedule"), ("contesting", "contest"), ("disputing", "dispute"), ("complaining", "complain"), ("apologising", "apologise"), ("apologizing", "apologize"), ("booking", "book"),
    ("announcing", "announce"), ("declaring", "declare"),
];

/// Mots qui parlent du destinataire à la troisième personne, ou d'une consigne de forme.
const DOUTE: &[&str] = &[
    "il", "elle", "ils", "elles", "lui", "leur", "leurs", "son", "sa", "ses", "he", "she", "they", "him", "her", "hers", "his", "them", "their", "puis", "then", "ensuite", "traduis", "translate", "rime", "poème",
    "poem", "mots", "words", "lignes", "lines", "ton", "tone", "style", "anglais", "english", "français", "french", "court", "longue", "short", "long", "drôle", "funny", "json", "markdown",
];

fn mots(t: &str) -> impl Iterator<Item = String> + '_ {
    t.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|m| !m.is_empty()).map(str::to_lowercase)
}

/// `t` sans ce début (mot entier, sans tenir compte des majuscules).
fn sans<'a>(t: &'a str, debut: &str) -> Option<&'a str> {
    let n = debut.len();
    let tete = t.get(..n)?;
    (tete.to_lowercase() == debut && t[n..].chars().next().is_none_or(|c| !c.is_alphanumeric())).then(|| t[n..].trim_start())
}

/// Le début retiré le plus long parmi ceux-ci.
fn sans_un<'a>(t: &'a str, debuts: &[&str]) -> Option<&'a str> {
    debuts.iter().filter_map(|d| sans(t, d)).min_by_key(|r| r.len())
}

/// Coupe au premier de ces mots de liaison : (avant, liaison, après).
fn couper<'a>(t: &'a str, liaisons: &[&'static str]) -> Option<(&'a str, &'static str, &'a str)> {
    liaisons.iter().filter_map(|l| t.find(l).map(|i| (i, *l))).min_by_key(|x| (x.0, usize::MAX - x.1.len())).map(|(i, l)| (t[..i].trim(), l, t[i + l.len()..].trim()))
}

fn lire(demande: &str) -> Option<Lu> {
    let t = demande.trim().trim_end_matches(['.', '!', ' ']);
    if t.contains(['\n', '«', '"', '?', ':', ';', '(', '[']) || t.split_whitespace().count() > 45 {
        return None;
    }
    let t = t.replace('’', "'");
    // Les mots de politesse autour.
    let mut t = t.as_str();
    for fin in [" stp", " svp", " s'il te plaît", " s'il vous plaît", " merci", " please", " thanks", " asap", " ASAP", " rapidement"] {
        t = t.strip_suffix(fin).unwrap_or(t).trim_end_matches([',', ' ']);
    }
    let t = sans_un(t, &["peux-tu", "pourrais-tu", "tu peux", "il faut", "please", "can you", "could you"]).unwrap_or(t);
    // « Aide-moi à écrire une lettre… », « help me write a letter… » (02/12) : la même demande.
    let t = sans_un(t, &["aide-moi à", "aide moi à", "aide-moi a", "aidez-moi à", "j'ai besoin d'aide pour", "help me", "help me to", "i need help to"]).unwrap_or(t);
    let t = sans_un(t, &["s'il te plaît", "please"]).unwrap_or(t);
    lire_fr(t).or_else(|| lire_en(t))
}

fn lire_fr(t: &str) -> Option<Lu> {
    let t = sans_un(t, &["écris", "ecris", "écrire", "rédige", "redige", "rédiger", "écris-moi", "rédige-moi", "fais", "fais-moi", "prépare", "prépare-moi", "envoie"])?;
    let t = sans_un(t, &["un", "une", "le", "la"])?;
    let mut t = SORTES_FR.iter().filter_map(|s| sans(t, s)).min_by_key(|r| r.len())?;
    // « lettre de remerciement à… pour… », « mail d'excuses à… pour… ».
    let mut genre = "";
    for (g, l) in [("remercier", &["de remerciement", "de remerciements"][..]), ("excuser", &["d'excuses", "d'excuse"]), ("inviter", &["d'invitation"])] {
        if let Some(r) = sans_un(t, l) {
            (genre, t) = (g, r);
        }
    }
    let (a, reste) = match sans_un(t, &["à", "a", "au", "aux"]) {
        Some(_) => {
            let article = if sans(t, "au").is_some() { "le " } else if sans(t, "aux").is_some() { "les " } else { "" };
            let r = sans_un(t, &["à", "a", "au", "aux"])?;
            let (avant, l, apres) = couper(r, &[" pour ", " au sujet de ", " au sujet du ", " à propos de ", " à propos du ", " concernant "])?;
            (format!("{article}{avant}"), format!("{}{apres}", liaison(l)))
        }
        None => {
            let (avant, l, apres) = couper(&format!(" {t}"), &[" pour ", " au sujet de ", " au sujet du ", " à propos de ", " à propos du ", " concernant "]).map(|(a, l, b)| (a.to_string(), l, b.to_string()))?;
            if !avant.is_empty() {
                return None;
            }
            (String::new(), format!("{}{apres}", liaison(l)))
        }
    };
    let but = if let Some(s) = reste.strip_prefix("@") {
        But::Sujet(s.to_string())
    } else {
        let r = reste.as_str();
        if genre == "remercier" && !VERBES_FR.iter().any(|v| sans(r, v.0).is_some()) {
            But::Faire("remercier".into(), format!("pour {r}"))
        } else if genre == "excuser" {
            But::Faire("excuser".into(), format!("pour {r}"))
        } else if let Some(p) = sans_un(r, &["lui dire que", "leur dire que", "dire que", "lui dire qu'", "dire qu'"]) {
            But::Dire(p.to_string())
        } else {
            let r = sans_un(r, &["lui", "leur", "le", "la", "les", "l'"]).unwrap_or(r);
            let r = r.strip_prefix("l'").unwrap_or(r);
            let (v, suite) = r.split_once(' ')?;
            let v = v.to_lowercase();
            if v == "relancer" {
                // « pour relancer M. Martin au sujet du devis » : il est le destinataire.
                let (qui, l, sujet) = couper(suite, &[" au sujet de ", " au sujet du ", " à propos de ", " à propos du ", " concernant ", " pour "])?;
                if !a.is_empty() && !qui.is_empty() {
                    return None;
                }
                let s = format!("{}{sujet}", if l.ends_with("du ") { "le " } else { "" });
                return fini(Lu { en: false, a: if a.is_empty() { qui.to_string() } else { a }, but: But::Sujet(s) });
            }
            let x = VERBES_FR.iter().find(|x| x.0 == v)?;
            // « pour féliciter mon collègue Karim pour sa promotion » : il est le destinataire (02/12).
            if a.is_empty()
                && x.1
                && let Some(r) = sans_un(suite, &["mon", "ma", "mes", "notre", "nos"]).map(|_| suite).or_else(|| suite.chars().next().is_some_and(char::is_uppercase).then_some(suite))
                && let Some((qui, lien, reste)) = couper(r, &[" pour ", " de ", " d'", " à ", " au "])
                && !qui.is_empty()
                && qui.split_whitespace().count() <= 5
            {
                return fini(Lu { en: false, a: qui.to_string(), but: But::Faire(v, format!("{}{reste}", lien.trim_start())) });
            }
            But::Faire(v, suite.to_string())
        }
    };
    fini(Lu { en: false, a, but })
}

/// Le sujet se reconnaît à « @ » ; « du » devient « le ».
fn liaison(l: &str) -> &'static str {
    if l == " pour " { "" } else if l.ends_with("du ") { "@le " } else { "@" }
}

fn lire_en(t: &str) -> Option<Lu> {
    let t = sans_un(t, &["write", "write me", "draft", "draft me", "send", "compose", "prepare"])?;
    let t = sans_un(t, &["a", "an", "the", "me a", "me an"])?;
    let (mut t, mut genre) = (t, "");
    for (g, l) in [("thank", &["thank-you", "thank you"][..]), ("apologise", &["apology"]), ("invite", &["invitation"])] {
        if let Some(r) = sans_un(t, l) {
            (genre, t) = (g, r);
        }
    }
    let t = SORTES_EN.iter().filter_map(|s| sans(t, s)).min_by_key(|r| r.len())?;
    const L: &[&str] = &[" to ", " about ", " for ", " asking ", " requesting ", " reporting ", " telling ", " informing ", " reminding ", " thanking ", " inviting ", " congratulating ", " proposing ", " suggesting ", " confirming ", " cancelling ", " canceling ", " postponing ", " rescheduling ", " contesting ", " disputing ", " complaining ", " apologising ", " apologizing ", " booking ", " announcing ", " declaring ", " regarding ", " concerning "];
    let (a, l, reste) = match sans(t, "to") {
        // « to my boss asking for… » ; « to follow up with Mr Martin about… » n'a pas de destinataire devant.
        Some(r) if !VERBES_EN.iter().any(|v| sans(r, v.0).is_some()) && sans(r, "follow up").is_none() && sans(r, "say").is_none() => {
            let (a, l, b) = couper(r, L)?;
            (a.to_string(), l.trim(), b.to_string())
        }
        _ => {
            let x = format!(" {t}");
            let (a, l, b) = couper(&x, L)?;
            if !a.is_empty() {
                return None;
            }
            (String::new(), l.trim(), b.to_string())
        }
    };
    let r = reste.as_str();
    let but = match l {
        "about" | "regarding" | "concerning" => But::Sujet(reste.clone()),
        "for" if !genre.is_empty() => But::Faire(genre.into(), format!("for {r}")),
        "for" => return None,
        "to" => {
            if let Some(p) = sans_un(r, &["say that", "say", "tell him that", "tell her that", "tell them that", "let him know that", "let her know that", "let them know that", "let them know", "let her know", "let him know", "tell them", "tell her", "tell him"]) {
                But::Dire(p.to_string())
            } else if let Some(s) = sans(r, "follow up") {
                let s = sans_un(s, &["with"]).map_or((String::new(), s.to_string()), |w| couper(w, &[" about ", " on ", " regarding "]).map_or((w.to_string(), String::new()), |(q, _, s)| (q.to_string(), s.to_string())));
                if s.1.is_empty() || !a.is_empty() && !s.0.is_empty() {
                    return None;
                }
                return fini(Lu { en: true, a: if a.is_empty() { s.0 } else { a }, but: But::Sujet(s.1) });
            } else {
                let (v, suite) = r.split_once(' ')?;
                VERBES_EN.iter().find(|x| x.0 == v)?;
                But::Faire(v.to_string(), suite.to_string())
            }
        }
        g => {
            let v = GERONDIFS.iter().find(|x| x.0 == g)?.1;
            But::Faire(v.to_string(), reste.clone())
        }
    };
    // « inviting Paul and Mary to dinner » : ils sont les destinataires.
    if a.is_empty()
        && let But::Faire(v, s) = &but
        && VERBES_EN.iter().any(|x| x.0 == v && x.1)
        && let Some((qui, _, suite)) = couper(s, &[" to ", " for ", " that ", " about ", " of "])
        && (qui.chars().next().is_some_and(char::is_uppercase) || sans_un(qui, &["my", "our"]).is_some())
    {
        let i = s.find(suite)?;
        let lien = s[qui.len()..i].trim();
        return fini(Lu { en: true, a: qui.to_string(), but: But::Faire(v.clone(), format!("{lien} {suite}")) });
    }
    fini(Lu { en: true, a, but })
}

/// La personne : « her help » → « your help », seulement pour remercier ou s'excuser ; ailleurs un mot qui parle du
/// destinataire fait tout rejeter.
fn fini(mut lu: Lu) -> Option<Lu> {
    if lu.a.split_whitespace().count() > 7 || mots(&lu.a).any(|m| DOUTE.contains(&m.as_str())) {
        return None;
    }
    // « le remercier de son aide », « lui dire que son chat est dans mon jardin » : le possessif est le sien, donc
    // « votre » (02/12). Pour remercier, féliciter, s'excuser ou dire seulement ; un « il » ou « elle » restant fait douter.
    let a_vous = match &lu.but {
        But::Dire(_) => true,
        But::Faire(v, _) => matches!(v.as_str(), "remercier" | "féliciter" | "excuser" | "thank" | "congratulate" | "apologise" | "apologize"),
        But::Sujet(_) => false,
    };
    if a_vous {
        let s = match &mut lu.but {
            But::Dire(s) | But::Faire(_, s) | But::Sujet(s) => s,
        };
        let mut t = format!(" {s} ");
        for (de, vers) in [(" son ", " votre "), (" sa ", " votre "), (" ses ", " vos "), (" Son ", " Votre "), (" Sa ", " Votre "), (" Ses ", " Vos "), (" his ", " your "), (" her ", " your "), (" their ", " your ")] {
            t = t.replace(de, vers);
        }
        *s = t.trim().to_string();
    }
    if let But::Faire(v, s) = &mut lu.but {
        if matches!(v.as_str(), "remercier" | "thank" | "féliciter" | "congratulate") {
            for (a, b) in [("pour son ", "pour votre "), ("pour sa ", "pour votre "), ("pour ses ", "pour vos "), ("pour leur ", "pour votre "), ("pour leurs ", "pour vos "), ("for her ", "for your "), ("for his ", "for your "), ("for their ", "for your ")] {
                if let Some(r) = s.strip_prefix(a) {
                    *s = format!("{b}{r}");
                    break;
                }
            }
        }
        // « les inviter à », « lui demander » : déjà retirés ; « ask for » garde sa suite.
        if matches!(v.as_str(), "invite" | "remind" | "tell" | "inform" | "thank" | "congratulate")
            && let Some(r) = sans_un(s, &["them", "him", "her"])
        {
            *s = r.to_string();
        }
    }
    let texte = match &lu.but {
        But::Dire(s) | But::Sujet(s) | But::Faire(_, s) => s,
    };
    (texte.chars().count() >= 3 && !mots(texte).any(|m| DOUTE.contains(&m.as_str()))).then_some(lu)
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect())
}

/// « Bonjour Mme Dubois, », « Madame, Monsieur, ».
fn salut(a: &str, en: bool) -> String {
    let nom = a.trim();
    // « ma voisine, Mme Durand », « mon collègue Karim », « my neighbour Anna » : le nom, quand il est donné (02/12).
    let mots_a: Vec<&str> = nom.split([' ', ',']).filter(|m| !m.is_empty()).collect();
    if let Some(i) = mots_a.iter().position(|m| m.chars().next().is_some_and(char::is_uppercase))
        && i > 0
        && mots_a[..i].iter().all(|m| m.chars().all(char::is_lowercase))
    {
        let propre = mots_a[i..].join(" ");
        if propre.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
            return if en { format!("Dear {propre},") } else { format!("Bonjour {propre},") };
        }
    }
    let premier = nom.split_whitespace().next().unwrap_or("");
    let sigle = nom.chars().filter(|c| c.is_alphabetic()).count() >= 2 && !nom.chars().any(char::is_lowercase);
    if premier.chars().next().is_some_and(char::is_uppercase) && !sigle {
        return if en { format!("Dear {nom},") } else { format!("Bonjour {nom},") };
    }
    let proche = mots(nom).any(|m| ["chef", "patron", "patronne", "voisin", "voisins", "voisine", "voisines", "collègue", "collègues", "équipe", "boss", "manager", "neighbour", "neighbours", "neighbor", "neighbors", "team", "colleague", "colleagues", "client", "customer", "frère", "frères", "soeur", "sœur", "sœurs", "mère", "père", "parents", "ami", "amie", "amis", "copain", "copine", "cousin", "cousine", "oncle", "tante", "fils", "fille", "brother", "sister", "mum", "mom", "dad", "friend", "friends", "cousin", "aunt", "uncle", "son", "daughter"].contains(&m.as_str()));
    match (en, proche) {
        (false, true) => "Bonjour,".into(),
        (false, false) => "Madame, Monsieur,".into(),
        (true, true) => "Hello,".into(),
        (true, false) => "Dear Sir or Madam,".into(),
    }
}

/// Le courrier, si toute la demande se lit.
pub fn ecrire(demande: &str) -> Option<String> {
    let lu = lire(demande)?;
    let (objet, corps, fin) = match (&lu.but, lu.en) {
        (But::Dire(p), false) => ("Information".to_string(), format!("{}.", majuscule(p)), "Merci, et bonne journée."),
        (But::Dire(p), true) => ("Information".to_string(), format!("{}.", majuscule(p)), "Thanks, and have a good day."),
        (But::Sujet(s), false) => ("Votre dossier".to_string(), format!("Je vous écris au sujet {}.", sans(s, "le").map(|x| format!("du {x}")).or_else(|| sans(s, "les").map(|x| format!("des {x}"))).unwrap_or_else(|| format!("de {s}"))), "Je vous remercie par avance de votre réponse."),
        (But::Sujet(s), true) => ("Follow-up".to_string(), format!("I am writing about {s}."), "Thank you in advance for your reply."),
        (But::Faire(v, s), false) if v == "excuser" => ("Excuses".to_string(), format!("Je vous prie de m'excuser {s}.", ), "Encore désolé."),
        (But::Faire(v, s), false) if v == "remercier" => ("Remerciements".to_string(), format!("Je vous remercie {s}."), "Merci encore !"),
        (But::Faire(v, s), false) => {
            let x = VERBES_FR.iter().find(|x| x.0 == v)?;
            let vous = if x.1 { "vous " } else { "" };
            (x.2.to_string(), format!("Je vous écris pour {vous}{v} {s}."), x.3)
        }
        (But::Faire(v, s), true) if v == "thank" => ("Thank you".to_string(), format!("Thank you {s}."), "Thanks again!"),
        (But::Faire(v, s), true) => {
            let x = VERBES_EN.iter().find(|x| x.0 == v)?;
            let you = if x.1 { "you " } else { "" };
            (x.2.to_string(), format!("I am writing to {v} {you}{s}."), x.3)
        }
    };
    let (o, politesse, nom) = if lu.en { ("Subject", "Kind regards,", "[Your name]") } else { ("Objet", "Cordialement,", "[Votre nom]") };
    let fin = if fin.is_empty() { String::new() } else { format!("\n{fin}") };
    Some(format!("{o} : {objet}\n\n{}\n\n{corps}{fin}\n\n{politesse}\n{nom}", salut(&lu.a, lu.en)).replace("Subject :", "Subject:"))
}

/// La lettre écrite perd-elle ce que dit la demande ? Un nombre, un nom propre, le motif, ou une phrase mal formée.
pub fn a_perdu(demande: &str, lettre: &str) -> bool {
    let l = lettre.to_lowercase();
    if ["[name]", "[nom]", "[motif]", "[reason]", " le du ", " on from ", " le le "].iter().any(|m| l.contains(m)) {
        return true;
    }
    let dits: Vec<String> = mots(lettre).collect();
    demande.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|m| !m.is_empty()).enumerate().any(|(i, m)| {
        let nombre = m.chars().any(|c| c.is_ascii_digit());
        let propre = i > 0 && m.chars().count() > 2 && m.chars().next().is_some_and(char::is_uppercase);
        (nombre || propre) && !dits.contains(&m.to_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_courrier_reprend_les_mots_de_la_demande() {
        for (d, dedans) in [
            ("Écris une lettre à mon propriétaire pour signaler une fuite d'eau dans la salle de bain", "Je vous écris pour vous signaler une fuite d'eau dans la salle de bain."),
            ("Écris un mail à l'école pour prévenir que Léo est malade et sera absent lundi", "Je vous écris pour vous prévenir que Léo est malade et sera absent lundi."),
            ("Écris une lettre de remerciement à Mme Dubois pour son aide lors du déménagement", "Bonjour Mme Dubois,\n\nJe vous remercie pour votre aide lors du déménagement."),
            ("Écris un mail à Paul et Marie pour les inviter à dîner vendredi 20 h", "Bonjour Paul et Marie,\n\nJe vous écris pour vous inviter à dîner vendredi 20 h."),
            ("Écris un mail pour relancer M. Martin au sujet du devis D-204 envoyé le 5 mai", "Bonjour M. Martin,\n\nJe vous écris au sujet du devis D-204 envoyé le 5 mai."),
            ("Write an email to the school to say Leo is ill and will be absent on Monday", "Leo is ill and will be absent on Monday."),
            ("Write a thank-you letter to Mrs Dubois for her help with the move", "Dear Mrs Dubois,\n\nThank you for your help with the move."),
            ("Write an email inviting Paul and Mary to dinner on Friday at 8 pm", "Dear Paul and Mary,\n\nI am writing to invite you to dinner on Friday at 8 pm."),
            ("Write an email to follow up with Mr Martin about quote D-204 sent on 5 May", "Dear Mr Martin,\n\nI am writing about quote D-204 sent on 5 May."),
            ("Write a letter contesting a parking fine received on 3 March", "I am writing to contest a parking fine received on 3 March."),
            ("Aide-moi à écrire une lettre pour résilier le contrat d'électricité.", "Je vous écris pour résilier le contrat d'électricité."),
            ("Help me write a letter to cancel the electricity contract", "I am writing to cancel the electricity contract."),
        ] {
            let l = ecrire(d).unwrap_or_else(|| panic!("muet : {d}"));
            assert!(l.contains(dedans), "{d}\n{l}");
            assert!(!a_perdu(d, &l), "{d}\n{l}");
        }
    }

    #[test]
    fn au_doute_rien() {
        for d in [
            "Écris un mail à Paul pour lui demander s'il peut venir", "Écris un mail à Paul", "Write an email to John asking if he can come", "Écris un poème pour ma mère", "Écris une fonction Python pour trier une liste",
            "Écris un mail à Paul pour demander son avis", "Write a letter in a funny tone to my boss to ask for a raise", "Comment écrire un mail pour annuler un rendez-vous ?", "Écris un mail de 50 mots à Paul pour annuler le dîner",
        ] {
            assert_eq!(ecrire(d), None, "{d}");
        }
    }
}

#[cfg(test)]
mod tests_02_12 {
    use super::ecrire;

    #[test]
    fn destinataire_nomme_adjectif_et_possessif() {
        let t = ecrire("Écris un court courriel à ma voisine, Mme Durand, pour lui dire que son chat est dans mon jardin").unwrap();
        assert!(t.contains("Bonjour Mme Durand,") && t.contains("Votre chat est dans mon jardin."), "{t}");
        let t = ecrire("Écris un message pour féliciter mon collègue Karim pour sa promotion").unwrap();
        assert!(t.contains("Bonjour Karim,") && t.contains("vous féliciter pour votre promotion"), "{t}");
        let t = ecrire("Write a message to thank my neighbour Anna for watering my plants").unwrap();
        assert!(t.contains("Dear Anna,") && t.contains("Thank you for watering my plants."), "{t}");
        let t = ecrire("Écris un mot à mon frère pour le remercier de son aide pour le déménagement").unwrap();
        assert!(t.starts_with("Objet : Remerciements\n\nBonjour,") && t.contains("de votre aide"), "{t}");
        // Un « il » qui reste : on ne sait pas de qui il parle, rien.
        assert_eq!(ecrire("Écris un mail à Paul pour lui dire qu'il est en retard"), None);
    }
}
