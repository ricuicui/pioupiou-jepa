// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! L'assistant Pioupiou JEPA : ce que Pioupiou fait lui-même, en local, sans modèle de
//! langage — écrire une lettre ou un e-mail, résumer un texte, traduire. Pour tout le reste
//! (ou quand il n'est pas sûr), `repondre` renvoie `None` et la demande part à l'IA choisie.
//!
//! Seuls les poids chiffrés du JEPA et de l'aiguilleur sont nécessaires : l'extracteur, la
//! banque de phrases du rédacteur et le résumeur se reconstruisent au démarrage à partir du
//! jeu d'entraînement, régénéré en mémoire (même graine, mêmes résultats).

/// Les outils qui peuvent répondre à une suite de conversation relue avec ce qui a été dit avant.
const SUITES_PERMISES: &[&str] = &["calcul.probleme", "calcul", "pourcentage", "ecrire.traduire", "conversion.unites", "date", "calcul.symbolique"];

/// Mémoire de conversation (session « mémoire », 26/11) : déclarée ici, `lib.rs` est à la session app.
/// Classer un texte dans les catégories données (outil déclenché par le JEPA).
#[path = "classement.rs"]
pub mod classement;
/// Second avis du classement : mots-clés des catégories, langue, type de phrase (28/11).
#[path = "classement_mots.rs"]
pub mod classement_mots;
#[path = "memoire.rs"]
pub mod memoire;
#[path = "appels.rs"]
pub mod appels;
#[path = "format_json.rs"]
pub mod format_json;
/// Recherche sur le web : requête, classement, extraits, sources fiables et concordantes (28/11).
#[path = "recherche_web.rs"]
pub mod recherche_web;
/// Le point d'actualité : titres du moment lus dans des flux RSS de sources reconnues, recopiés avec leur source (28/11).
#[path = "actualite.rs"]
pub mod actualite;
/// Le JEPA maths : il répond seul aux problèmes rédigés, sans règles (29/11).
#[path = "jepa_maths.rs"]
pub mod jepa_maths;
/// La porte de l'étoile : le JEPA principal confie la demande au JEPA maths, code ou image (29/11).
#[path = "etoile.rs"]
pub mod etoile;
// 08/12 : le harnais d'agent (lot 1, coupé par défaut) : enchaîner plusieurs outils pour une demande.
#[path = "harnais.rs"]
pub mod harnais;
/// Les capteurs : quelle méthode a répondu, JEPA ou règle (04/12, lus par la page « Capteurs » de jojo).
#[path = "capteurs.rs"]
pub mod capteurs;
use self::capteurs as cap;
/// En cas de doute, demander de préciser (01/12).
#[path = "preciser.rs"]
pub mod preciser;
/// Fiches juridiques : la règle de droit français, ses chiffres et sa source officielle (02/12).
#[path = "juridique.rs"]
pub mod juridique;
/// Fiches de fiscalité, d'épargne et de santé : leur savoir est dans des fichiers chiffrés (02/12).
#[path = "fiches.rs"]
pub mod fiches;
/// Idées reçues : ce qui est vrai à la place des croyances populaires fausses (28/11).
#[path = "idees_recues.rs"]
pub mod idees_recues;
/// Petites énigmes de raisonnement à règles strictes (jours, suites, syllogismes ; 28/11).
#[path = "enigmes.rs"]
pub mod enigmes;
/// Le JEPA analogie : « A est à B ce que C est à ? » par un prédicteur de relation (08/12).
#[path = "jepa_analogie.rs"]
pub mod jepa_analogie;
/// Les concepts de raisonnement par le sens : catégorie, intrus… (08/12).
#[path = "jepa_concepts.rs"]
pub mod jepa_concepts;
/// Questions à choix (une lettre) et questions fermées sur un texte (oui ou non), par les JEPA (09/12).
#[path = "choix_jepa.rs"]
pub mod choix_jepa;
/// Le JEPA logique : propositions vraies ou fausses par un compositeur appris (09/12, BBH).
#[path = "jepa_logique.rs"]
pub mod jepa_logique;
/// Correcteur d'orthographe appris sur des textes bien écrits (session « orthographe », 28/11).
#[path = "orthographe.rs"]
pub mod orthographe;
/// Répondre d'après des pages numérotées « [1] titre (site) » en citant la source (session « recherche », 28/11).
#[path = "recherche_sources.rs"]
pub mod recherche_sources;
// Le lecteur de texte : une question sur un texte joint, le morceau du texte qui répond (28/11).
#[path = "lecteur_texte.rs"]
pub mod lecteur_texte;

use crate::extracteur::{Extracteur, reconcilier};
use crate::jeu::{Langue, MODELES, champs_du_gabarit, remplir};
use crate::modele::{Modele, Vote};
use crate::redacteur::{Redacteur, langue};
use crate::bibliotheque::{Bibliotheque, Champs as BChamps};
use crate::calcul::{calcul, pourcentage};
use crate::calendrier;
use crate::page_outils::{self, OutilPage, VuePage};
use crate::outils::{comparer, compter_mots, convertir, dates, deux_citations, montants, references};
use crate::regles::executable;
use crate::resumeur::{Resumeur, phrases_du_texte};
use crate::traduction::traduire;

/// Au-dessous de cette confiance, Pioupiou laisse la demande à l'IA.
pub const CONFIANCE: f32 = 0.8;
/// Seuil de l'aiguilleur pour les outils date, heure, conversion et calcul (`jepa_choisit`).
/// Plus bas que `CONFIANCE` : l'outil ne répond que si sa règle reconnaît aussi la forme de la
/// demande, il faut donc les deux d'accord. Mesuré le 25/11 (1 000 demandes du banc général et
/// 10 tournures écrites à la main) : de 0,8 à 0,4, 3 bonnes réponses de plus et aucune fausse
/// de plus ; plus bas, rien ne change.
const SEUIL_OUTIL: f32 = 0.4;
/// `SEUIL_OUTIL` vaut pour une demande courte, jusqu'à ce nombre de mots ; au-delà, `CONFIANCE`.
/// Mesuré le 25/11 au banc local : sans cette limite, deux questions sur un texte joint
/// recevaient une date hors sujet.
const MOTS_OUTIL: usize = 16;
/// Seuil d'un problème rédigé long (voir `jepa_choisit`).
const SEUIL_PROBLEME: f32 = 0.5;
/// Le premier modèle proposé quand Pioupiou hésite doit avoir au moins ce score.
const LARGE_MIN: f32 = 0.2;

/// Les actions « écrire une lettre » : même rédacteur, même réponse.
const LETTRES: [&str; 2] = ["ecrire.lettre", "ecrire.email"];

/// Une réponse de Pioupiou.
#[derive(Clone, Debug, PartialEq)]
pub struct Reponse {
    /// L'action reconnue (`ecrire.email`, `ecrire.traduire`…).
    pub action: String,
    pub texte: String,
}

/// Un montant, une date, une quantité ou un numéro de facture contient un chiffre : sinon
/// l'extraction s'est trompée (« pour » lu comme montant) et la lettre serait fausse.
fn champs_plausibles(champs: &std::collections::BTreeMap<String, String>) -> bool {
    const JOURS: &[&str] = &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "demain", "tomorrow"];
    champs.iter().all(|(k, v)| {
        let chiffre = v.chars().any(|c| c.is_ascii_digit());
        match k.as_str() {
            "montant" | "date" | "quantite" | "facture" | "heure" => chiffre,
            // Un jour : « mardi » suffit.
            "jour" => chiffre || JOURS.iter().any(|j| v.to_lowercase().contains(j)),
            _ => true,
        }
    })
}

/// « Relève les montants : … », « List the dates: … » : une consigne courte de relevé, puis
/// le texte. L'outil lit tout le texte et ne répond que s'il trouve ; sinon `None`.
fn releve_sur(demande: &str) -> Option<Reponse> {
    // La consigne s'arrête au premier « : » ou « ? » (« Quelles dates sont citées ici ? La réunion… »).
    let fin = demande.find([':', '?'])?;
    let (consigne, texte) = (&demande[..fin], &demande[fin + 1..]);
    let c = consigne.to_lowercase();
    const VERBES: &[&str] = &[
        "relève", "releve", "liste", "extrais", "extraire", "sors", "repère", "quels ", "quelles ", "cité", "citée", "mentionn", "list", "extract", "find",
        "pull out", "what are", "which", "give me", "mentioned",
    ];
    if consigne.split_whitespace().count() > 10 || !VERBES.iter().any(|v| c.contains(v)) {
        return None;
    }
    let action = quoi_relever(consigne)?;
    let texte = match action {
        "extraire.montants" => montants(texte),
        "extraire.dates" => dates(texte),
        _ => references(texte),
    }?;
    Some(Reponse { action: action.into(), texte })
}

/// Un problème rédigé sans verbe de relevé : la liste de ses montants serait prise pour une
/// réponse (« • 200 $ • 40 $ » à « combien a-t-il dépensé ? », banc GSM8K du 24/11).
fn probleme_sans_releve(demande: &str) -> bool {
    let d = demande.to_lowercase();
    (crate::probleme::est_probleme(demande) || demande_un_calcul(&d)) && !["relève", "releve", "liste", "extrai", "list ", "extract", "quels montants", "quelles sommes"].iter().any(|v| d.contains(v))
}

/// Un énoncé rédigé qui demande un calcul sans « ? » (« … Calculate the total amount paid by
/// the end of the year. ») : au moins deux nombres et un verbe de calcul.
fn demande_un_calcul(d: &str) -> bool {
    let nombres = d.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).count();
    nombres >= 2 && d.split_whitespace().count() >= 12
        && ["calculate", "compute", "work out", "determine", "find the", "find how", "calcule", "détermine", "trouve le", "trouve combien"].iter().any(|v| d.contains(v))
}

/// Ce que la demande veut relever, d'après ses mots ; `None` si rien ou plusieurs choses.
fn quoi_relever(demande: &str) -> Option<&'static str> {
    // Seulement les mots avant le texte à lire (« Relève les montants : … »).
    let consigne = demande.split([':', '?']).next().unwrap_or(demande).to_lowercase();
    let a = |mots: &[&str]| mots.iter().any(|m| consigne.contains(m));
    let choix: Vec<&str> = [
        (a(&["montant", "prix", "somme", "argent", "coût", "amount", "price", "sum", "money", "cost"]), "extraire.montants"),
        (a(&["date", "échéance", "echeance", "quand", "deadline", "when"]), "extraire.dates"),
        (a(&["numéro", "numero", "référence", "reference", "number", "dossier"]), "extraire.numeros"),
    ]
    .into_iter()
    .filter_map(|(oui, action)| oui.then_some(action))
    .collect();
    (choix.len() == 1).then(|| choix[0])
}

/// Ce qui reste à remplir, entre crochets : « [montant] », « [amount] ».
fn a_remplir(champ: &str, en: bool) -> String {
    let (fr, anglais) = match champ {
        "client" | "personne" => ("Nom", "Name"),
        "destinataire" => ("destinataire", "recipient"),
        "facture" => ("n° de facture", "invoice no."),
        "montant" => ("montant", "amount"),
        "date" => ("date", "date"),
        "quantite" => ("quantité", "quantity"),
        "produit" => ("produit", "product"),
        "jour" => ("jour", "day"),
        "heure" => ("heure", "time"),
        "lieu" => ("lieu", "place"),
        "motif" => ("motif", "reason"),
        "objet" => ("sujet", "subject"),
        autre => (autre, autre),
    };
    format!("[{}]", if en { anglais } else { fr })
}

/// La date suivie de l'heure que la demande lui donne (« lundi » → « lundi à 14 h ») : sans elle,
/// l'heure se perdait et le modèle de lettre était refusé (30/11).
fn avec_l_heure(demande: &str, date: String) -> String {
    let d = crate::extracteur::heure_apres_jour(demande);
    let Some((_, suite)) = d.split_once(date.as_str()) else { return date };
    let Some(s) = suite.strip_prefix(" à ").or_else(|| suite.strip_prefix(" a ")) else { return date };
    let chiffres = |s: &str| s.chars().take_while(char::is_ascii_digit).count();
    let n = chiffres(s);
    if n == 0 || n > 2 {
        return date;
    }
    let reste = &s[n..];
    let Some(apres) = reste.trim_start().strip_prefix('h') else { return date };
    if apres.starts_with(char::is_alphabetic) {
        return date;
    }
    let m = chiffres(apres.trim_start());
    let fin = if m == 2 { apres.len() - apres.trim_start().len() + 2 } else { 0 };
    let longueur = n + (reste.len() - apres.len()) + fin;
    format!("{date} à {}", &s[..longueur])
}

/// Le type de lettre d'après quelques mots sûrs (pour une lettre à compléter).
fn type_de_lettre(demande: &str) -> Option<&'static str> {
    let bas = demande.to_lowercase();
    let a = |mots: &[&str]| mots.iter().any(|m| bas.contains(m));
    if a(&["relance", "rappel", "impayé", "remind", "chase", "unpaid", "overdue"]) {
        Some("relance")
    } else if a(&["commande", "order"]) {
        Some("commande")
    } else if a(&["rendez-vous", "rendez vous", "rdv", "appointment"]) {
        Some("rendez_vous")
    } else if a(&["remerci", "thank-you", "thank you note", "to thank"]) {
        Some("remerciement")
    } else {
        None
    }
}

/// Un message « à {personne} au sujet de {objet} » : la banque du rédacteur n'a pas de
/// lettre pour ça, Pioupiou écrit un court message fixe. « concernant » va avec tous les
/// articles (pas de « au sujet de le devis »). Un modèle appris ferait perdre ~5 points aux
/// résumés (essayé le 23/11 : il déplace l'encodeur JEPA). Ce qui manque : « [Nom] », « [sujet] ».
fn message_simple(demande: &str, personne: Option<&str>, objet: Option<&str>) -> String {
    let en = langue(demande) == "en";
    let p = personne.map_or_else(|| a_remplir("personne", en), String::from);
    let o = objet.map_or_else(|| a_remplir("objet", en), String::from);
    if en {
        format!("Dear {p},\nI am getting back to you regarding {o}.\nCould you let me know when we could talk about it?\nPlease let me know if you need any further information.\nKind regards,")
    } else {
        format!("Bonjour {p},\nJe reviens vers vous concernant {o}.\nPourriez-vous me dire quand nous pourrions en parler ?\nJe reste à votre disposition pour tout complément d'information.\nCordialement,")
    }
}

/// « un mail à Julie pour lui dire que je serai en retard demain » : le message, avec la phrase
/// même de la demande. Seulement quand cette phrase parle de celui qui écrit (« je », « nous »,
/// « on », « I », « we ») et ne nomme personne d'autre par un pronom (« qu'elle est invitée »
/// deviendrait faux sans être réécrit) : sinon `None`.
fn message_dire_que(demande: &str) -> Option<String> {
    const SUPPORTS: &[&str] = &["e-mail", "email", "mail", "message", "sms", "texto", "note", "mot "];
    const MARQUES_FR: &[&str] = &[
        " pour lui dire que ", " pour lui dire qu'", " pour leur dire que ", " pour leur dire qu'", " pour dire que ", " pour dire qu'", " pour le prévenir que ",
        " pour la prévenir que ", " pour les prévenir que ", " pour prévenir que ", " pour lui annoncer que ", " pour leur annoncer que ", " pour annoncer que ",
        " pour l'informer que ", " pour les informer que ", " pour lui signaler que ",
    ];
    const MARQUES_EN: &[&str] = &[
        " to say that ", " to say ", " to tell him that ", " to tell her that ", " to tell them that ", " to tell him ", " to tell her ", " to tell them ",
        " saying that ", " saying ", " to let him know that ", " to let her know that ", " to let them know that ", " to let him know ", " to let her know ",
        " to let them know ",
    ];
    let bas = demande.to_lowercase();
    if bas.len() != demande.len() {
        return None;
    }
    let support = SUPPORTS.iter().filter_map(|m| bas.find(m).map(|i| i + m.len())).min()?;
    let marques = MARQUES_FR.iter().map(|m| (*m, false)).chain(MARQUES_EN.iter().map(|m| (*m, true)));
    let (debut, marque, en) = marques.filter_map(|(m, en)| bas[support..].find(m).map(|i| (support + i, m, en))).min_by_key(|x| (x.0, std::cmp::Reverse(x.1.len())))?;
    // Le destinataire : « à Julie », « to John » entre le support et la marque, un nom seulement.
    let entre = &demande[support..debut];
    let nom = [" à ", " a ", " to "].iter().find_map(|p| entre.find(p).map(|i| entre[i + p.len()..].trim().to_string()));
    let nom = nom.filter(|n| n.chars().next().is_some_and(char::is_uppercase) && (1..=3).contains(&n.split_whitespace().count()));
    // Après « qu' », la phrase commence au pronom (« qu'on se voit » → « on se voit »).
    let phrase = sans_politesse(&demande[debut + marque.len()..]);
    let mots: Vec<String> = phrase.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').filter(|m| !m.is_empty()).map(String::from).collect();
    if !(2..=25).contains(&mots.len()) {
        return None;
    }
    let premier = mots[0].as_str();
    let ok = if en {
        const MOI: &[&str] = &["i", "i'll", "i'm", "i've", "i'd", "we", "we'll", "we're", "we've", "we'd"];
        const AUTRES: &[&str] = &["he", "she", "him", "her", "his", "hers", "they", "them", "their", "he's", "she's", "they're", "he'll", "she'll", "they'll"];
        MOI.contains(&premier) && !mots.iter().any(|m| AUTRES.contains(&m.as_str()))
    } else {
        const AUTRES: &[&str] = &["il", "elle", "ils", "elles", "lui", "leur", "leurs", "son", "sa", "ses", "sien", "sienne", "tu", "te", "toi", "ton", "ta", "tes"];
        let moi = matches!(premier, "je" | "nous" | "on") || premier.starts_with("j'") || premier.starts_with("j’");
        // « je la rappelle », « nous les attendons » : un pronom pour quelqu'un d'autre.
        let objet = mots.windows(2).any(|w| matches!(w[0].as_str(), "je" | "nous" | "on" | "ne") && matches!(w[1].as_str(), "la" | "le" | "les"))
            || mots.iter().any(|m| m.starts_with("l'") && mots.first().is_some_and(|p| p == "je"));
        moi && !objet && !mots.iter().any(|m| AUTRES.contains(&m.as_str()))
    };
    if !ok {
        return None;
    }
    let mut corps: String = phrase.chars().next().map(|c| c.to_uppercase().collect::<String>() + &phrase[c.len_utf8()..]).unwrap_or_default();
    if en {
        corps = corps.split(' ').map(|m| if m == "i" { "I" } else if m.starts_with("i'") { return format!("I{}", &m[1..]) } else { m }.to_string()).collect::<Vec<_>>().join(" ");
    }
    corps.push('.');
    Some(match (en, nom) {
        (true, Some(n)) => format!("Hello {n},\n{corps}\nBest regards,"),
        (true, None) => format!("Hello,\n{corps}\nBest regards,"),
        (false, Some(n)) => format!("Bonjour {n},\n{corps}\nÀ bientôt,"),
        (false, None) => format!("Bonjour,\n{corps}\nÀ bientôt,"),
    })
}

/// « écris un email : slt, dsl pr le retard, on se voit au rdv de lundi stp » : la consigne ne
/// dit que « écris un e-mail » (à un nom, au plus) et le message suit « : ». Pioupiou garde ces
/// mots-là, remis au propre (abréviations, majuscules, ponctuation), entre une salutation et une
/// formule de fin. `None` si la consigne dit autre chose (« un mail de réclamation : … »).
fn email_depuis_notes(demande: &str) -> Option<String> {
    const VERBES: &[&str] = &["écris", "ecris", "écrire", "ecrire", "écrit", "ecrit", "rédige", "redige", "rédiger", "rediger", "fais", "faire", "prépare", "prepare", "envoie", "write", "draft", "compose", "send"];
    const PETITS: &[&str] = &["un", "une", "le", "mon", "moi", "me", "a", "an", "the", "my", "stp", "svp", "please", "pour", "à", "to", "for", "petit", "short", "quick"];
    const SUPPORTS: &[&str] = &["email", "e-mail", "mail", "courriel", "message", "mel"];
    let (consigne, notes) = demande.split_once(':')?;
    let notes = notes.trim_start_matches(':').trim();
    if notes.split_whitespace().count() < 3 {
        return None;
    }
    let mots: Vec<&str> = consigne.split(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | '!' | '-')).filter(|m| !m.is_empty()).collect();
    let bas: Vec<String> = mots.iter().map(|m| m.to_lowercase()).collect();
    if !bas.first().is_some_and(|m| VERBES.contains(&m.as_str())) || !bas.iter().any(|m| SUPPORTS.contains(&m.as_str())) {
        return None;
    }
    // Ce qui reste de la consigne : un nom (« à Julie ») ou rien.
    let reste: Vec<&str> = mots.iter().zip(&bas).filter(|(_, b)| !VERBES.contains(&b.as_str()) && !PETITS.contains(&b.as_str()) && !SUPPORTS.contains(&b.as_str())).map(|(m, _)| *m).collect();
    if reste.len() > 3 || !reste.iter().all(|m| m.chars().next().is_some_and(char::is_uppercase)) {
        return None;
    }
    let nom = (!reste.is_empty()).then(|| reste.join(" "));
    let en = crate::outils::anglais(notes);
    let propre = crate::sur_texte::ameliorer(notes, en).unwrap_or_else(|| notes.to_string());
    // Une salutation au début des notes (« slt, », « Bonjour Julie, ») devient la première ligne.
    const SALUTS: &[&str] = &["bonjour", "salut", "coucou", "bonsoir", "hello", "hi", "hey", "dear", "cher", "chère"];
    let premier = propre.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase();
    let (salut, corps) = if SALUTS.contains(&premier.as_str()) {
        match propre.split_once([',', '!', '\n']) {
            Some((s, c)) if s.split_whitespace().count() <= 3 && !c.trim().is_empty() => (format!("{},", s.trim()), c.trim().to_string()),
            _ => (String::new(), propre.clone()),
        }
    } else {
        (String::new(), propre.clone())
    };
    let salut = if !salut.is_empty() {
        match &nom {
            Some(n) if !salut.contains(n.as_str()) => format!("{} {n},", salut.trim_end_matches(',')),
            _ => salut,
        }
    } else {
        match (&nom, en) {
            (Some(n), true) => format!("Hello {n},"),
            (None, true) => "Hello,".into(),
            (Some(n), false) => format!("Bonjour {n},"),
            (None, false) => "Bonjour,".into(),
        }
    };
    let mut corps = corps;
    if let Some(c) = corps.chars().next() {
        corps = c.to_uppercase().collect::<String>() + &corps[c.len_utf8()..];
    }
    let fin = if en { "Best regards," } else { "À bientôt," };
    Some(format!("{salut}\n{corps}\n{fin}"))
}

/// « Liste les montants, les dates et les références de ce texte : … » : tout ce qui s'y trouve,
/// un par ligne, recopié tel quel. La consigne doit nommer au moins deux sortes (sinon les outils
/// d'une seule sorte s'en chargent).
fn releve_tout(demande: &str) -> Option<Reponse> {
    let (consigne, texte) = demande.split_once(':')?;
    // Une longue consigne (plus de 30 mots) est une autre tâche, pas un relevé.
    if consigne.split_whitespace().count() > 30 {
        return None;
    }
    let c = consigne.to_lowercase();
    const VERBES: &[&str] = &["liste", "relève", "releve", "extrais", "repère", "repere", "donne", "list", "extract", "find"];
    if !VERBES.iter().any(|v| c.contains(v)) {
        return None;
    }
    let sortes = [["montant", "amount"], ["date", "date"], ["référence", "reference"]];
    let nommees = sortes.iter().filter(|s| s.iter().any(|m| c.contains(m))).count() + usize::from(c.contains("numéro") && !c.contains("référence"));
    if nommees < 2 || texte.trim().is_empty() {
        return None;
    }
    let en = crate::outils::anglais(consigne);
    let mut lignes: Vec<String> = Vec::new();
    for l in [montants(texte), dates(texte), references(texte)].into_iter().flatten() {
        lignes.extend(l.lines().map(|x| x.trim_start_matches("• ").to_string()));
    }
    lignes.extend(crate::outils::references_officielles(texte));
    let mut vus: Vec<String> = Vec::new();
    // Pas deux fois la même chose (« n° 1234 » déjà dans « No 1234/71 »).
    for l in lignes {
        if !vus.iter().any(|v| v.contains(l.as_str()) || l.contains(v.as_str())) {
            vus.push(l);
        } else if let Some(v) = vus.iter_mut().find(|v| l.contains(v.as_str())) {
            *v = l;
        }
    }
    let texte = if vus.is_empty() {
        if en { "No amount, date or reference in this text.".to_string() } else { "Aucun montant, aucune date ni référence dans ce texte.".to_string() }
    } else {
        vus.iter().map(|l| format!("• {l}")).collect::<Vec<_>>().join("\n")
    };
    Some(Reponse { action: "extraire.tout".into(), texte })
}

/// Applique à un texte écrit par Pioupiou les consignes de forme vérifiables de la demande :
/// tout en minuscules ou en majuscules, titre entre << >>, P.S., sans virgules, entre
/// guillemets, phrase de fin imposée. Le fond ne change pas.
pub fn consignes_de_forme(demande: &str, texte: &str) -> String {
    let d = demande.to_lowercase();
    let a = |l: &[&str]| l.iter().any(|m| d.contains(m));
    let mut t = texte.to_string();
    // Le titre du modèle (« Lettre de démission (modèle à compléter) : ») devient « <<…>> ».
    if a(&["double angular brackets", "<<", "chevrons doubles"]) {
        let (premiere, reste) = t.split_once('\n').unwrap_or((t.as_str(), ""));
        let titre = premiere.split(" (").next().unwrap_or(premiere).trim_end_matches([':', ' ']).to_string();
        let titre = if titre.is_empty() || reste.is_empty() { "Message".to_string() } else { titre };
        let corps = if reste.is_empty() { t.clone() } else { reste.trim_start().to_string() };
        t = format!("<<{titre}>>\n{corps}");
    }
    if a(&["postscript", "p.s.", "post-scriptum"]) {
        let en = crate::outils::anglais(demande);
        t.push_str(if en { "\n\nP.S. Please let me know if you have any questions." } else { "\n\nP.S. N'hésitez pas à me contacter pour toute question." });
    }
    if a(&["no commas", "not use any commas", "without commas", "refrain from using any commas", "do not use any comma", "sans virgule", "aucune virgule"]) {
        t = t.replace(", ", " ").replace(',', "");
    }
    if let Some(i) = d.find("end your response with").or_else(|| d.find("finish your response with")) {
        let suite = &demande[i..];
        if let Some(debut) = suite.find(['"', '“'])
            && let Some(fin) = suite[debut + 1..].find(['"', '”'])
        {
            let phrase = &suite[debut + 1..debut + 1 + fin];
            t = format!("{}\n{phrase}", t.trim_end());
        }
    }
    if a(&["all lowercase", "in lowercase", "lowercase letters", "en minuscules"]) && !a(&["capital"]) {
        t = t.to_lowercase();
    } else if a(&["all capital letters", "all caps", "in capital letters", "uppercase letters", "en majuscules"]) {
        t = t.to_uppercase();
    }
    if a(&["wrap your entire response with double quotes", "wrap your entire response in double quotes", "entre guillemets"]) {
        t = format!("\"{t}\"");
    }
    t
}

/// Les citations de loi d'un modèle (« article 1641 du Code civil », « French Act of 6 July
/// 1989 ») entre [crochets] : Pioupiou ne peut pas vérifier qu'elles s'appliquent au cas, elles
/// sont à vérifier comme le reste des crochets.
fn crochets_juridiques(texte: &str) -> String {
    const DEBUTS: &[&str] = &["article", "articles", "loi", "décret", "act", "code"];
    const SUITE: &[&str] = &[
        "article", "articles", "loi", "décret", "du", "de", "la", "le", "des", "of", "the", "french", "code", "civil", "consommation", "consumer", "travail",
        "labour", "procédure", "pénale", "criminal", "procedure", "act", "et", "à", "to", "and", "n°", "no", "seq", "suivants", "même", "relative", "on",
        "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "january", "february",
        "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "commerce", "construction", "assurances",
        "insurance", "route", "highway", "santé", "sécurité", "sociale", "social", "security", "monétaire", "financier",
    ];
    let net = |m: &str| m.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | '(' | ')')).to_lowercase();
    let reference = |m: &str| {
        let m = net(m);
        m.chars().next().is_some_and(|c| c.is_ascii_digit() || matches!(c, 'l' | 'r' | 'd')) && m.chars().any(|c| c.is_ascii_digit()) && m.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let mut lignes = Vec::new();
    for ligne in texte.lines() {
        let mots: Vec<&str> = ligne.split(' ').collect();
        let mut r: Vec<String> = Vec::new();
        let mut i = 0;
        while i < mots.len() {
            let m = net(mots[i]);
            let m = m.rsplit('\'').next().unwrap_or(&m).to_string();
            // Une citation : un mot de début suivi (tout de suite ou presque) d'une référence chiffrée.
            let debut = DEBUTS.contains(&m.as_str()) && (1..=4).any(|d| mots.get(i + d).is_some_and(|x| reference(x)));
            if !debut || mots[i].starts_with('[') {
                r.push(mots[i].to_string());
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < mots.len() && !mots[j - 1].ends_with([',', '.', ';', ':']) && (reference(mots[j]) || SUITE.contains(&net(mots[j]).as_str()) || net(mots[j]).chars().all(|c| c.is_ascii_digit())) {
                j += 1;
            }
            // Les petits mots de la fin (« du », « of ») restent dehors.
            while j > i + 1 && matches!(net(mots[j - 1]).as_str(), "du" | "de" | "la" | "le" | "des" | "of" | "the" | "et" | "and" | "à" | "to" | "on" | "relative") {
                j -= 1;
            }
            // « French Act », « French Civil Code » : « French » entre dans le crochet.
            let mut depart = i;
            if i > 0 && net(mots[i - 1]) == "french" && r.last().is_some_and(|x| x == mots[i - 1]) {
                r.pop();
                depart -= 1;
            }
            let morceau = mots[depart..j].join(" ");
            let fin = morceau.len() - morceau.trim_end_matches([',', '.', ';', ':']).len();
            let (corps, ponct) = morceau.split_at(morceau.len() - fin);
            // L'article élidé (« l'article ») reste devant le crochet.
            let (avant, corps) = match corps.find('\'') {
                Some(k) if k < 3 => corps.split_at(k + 1),
                _ => ("", corps),
            };
            r.push(format!("{avant}[{corps}]{ponct}"));
            i = j;
        }
        lignes.push(r.join(" "));
    }
    lignes.join("\n")
}

/// Les capacités de Pioupiou, une par ligne numérotée, chacune un lien vers un exemple de demande.
pub fn liste_capacites(en: bool) -> String {
    // Les plus utiles d'abord ; « Répondre à un mail » ne sert que si une ligne au-dessus manque.
    const FR: &[(&str, &str)] = &[
        ("Écrire un e-mail", "Écris un e-mail à "),
        ("Résumer un texte", "Résume ce texte : "),
        ("Traduire un texte", "Traduis en anglais : "),
        ("Corriger l'orthographe", "Corrige l'orthographe : "),
        ("Calculer", "Combien font "),
        ("Résumer la page ouverte", "Résume la page"),
        ("Répondre à un mail", "Réponds à ce mail : "),
    ];
    const EN: &[(&str, &str)] = &[
        ("Write an email", "Write an email to "),
        ("Summarise a text", "Summarise this text: "),
        ("Translate a text", "Translate into French: "),
        ("Correct the spelling", "Correct the spelling: "),
        ("Do a calculation", "What is "),
        ("Summarise the open page", "Summarise the page"),
        ("Reply to an email", "Reply to this email: "),
    ];
    // Seulement ce qui marche sur ce Mac (28/11, « contenu selon l'installé ») : la traduction
    // sans ses deux traducteurs, ou l'orthographe sans son correcteur, n'est pas proposée.
    // 6 lignes au plus (« réduire le nombre », 28/11 : l'appli les montre en deux colonnes).
    let installe = |texte: &str| match texte {
        "Traduire un texte" | "Translate a text" => ["fr-en.bin", "en-fr.bin"].iter().all(|f| crate::traducteur::dossier().join(f).exists()),
        "Corriger l'orthographe" | "Correct the spelling" => crate::dossier_poids().join(if en { "poids-preentraines/orthographe/en.bin" } else { "poids-preentraines/orthographe/fr.bin" }).exists(),
        _ => true,
    };
    let l: Vec<(&str, &str)> = (if en { EN } else { FR }).iter().copied().filter(|(texte, _)| installe(texte)).take(6).collect();
    liste_de_liens(&l, 1)
}

/// Les tâches que Pioupiou fait faire à Ricuicui (commandes de l'appli), même forme de liste.
/// Chaque exemple mène bien à sa commande (vérifié le 28/11 par `traiter`). Numérotée à la suite
/// des capacités (10, 11…) : un numéro tapé seul désigne une seule ligne (`markdown::demande_numerotee`).
pub fn liste_taches(en: bool) -> String {
    const FR: &[(&str, &str)] = &[
        ("Chercher sur le web", "Cherche la météo de Lyon sur le web"),
        ("Voir l'actualité", "Quelles sont les nouvelles du jour ?"),
        ("Lancer un minuteur", "Lance un minuteur de 10 minutes"),
        ("Passer en mode sombre", "Passe en mode sombre"),
        ("Aller sur un site", "Va sur wikipedia.org"),
    ];
    const EN: &[(&str, &str)] = &[
        ("Search the web", "Search the web for the weather in London"),
        ("See the news", "What are the top stories today?"),
        ("Start a timer", "Start a 10 minute timer"),
        ("Switch to dark mode", "Switch to dark mode"),
        ("Go to a website", "Go to wikipedia.org"),
    ];
    liste_de_liens(if en { EN } else { FR }, liste_capacites(en).lines().count() + 1)
}

fn liste_de_liens(l: &[(&str, &str)], premier: usize) -> String {
    l.iter().enumerate().map(|(i, (texte, exemple))| format!("{}. [{texte}](demande:{exemple})", i + premier)).collect::<Vec<_>>().join("\n")
}

/// « Bonjour », « ça va ? », « merci », « qui es-tu ? », « que sais-tu faire ? » : le prédicteur
/// JEPA choisit la réponse (`Suite::bavardage`, 26/11), seulement quand la demande est courte
/// (« bonjour, écris un mail à Julie au sujet du devis… » n'en est pas une) et qu'il est sûr ;
/// sinon rien. Sans prédicteur ni encodeur de sens installé : rien.
fn bavardage(demande: &str) -> Option<String> {
    let bas: String = demande.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '\'' || c == '’' { c } else { ' ' }).collect();
    let mots: Vec<&str> = bas.split_whitespace().collect();
    if mots.is_empty() || mots.len() > 7 {
        return None;
    }
    const SALUTS_FR: &[&str] = &["bonjour", "salut", "coucou", "bonsoir", "slt", "bjr", "wesh", "cc", "kikou"];
    const SALUTS_EN: &[&str] = &["hello", "hi", "hey", "hiya", "yo"];
    let en_demande = SALUTS_EN.contains(&mots[0]) || crate::outils::anglais(demande) && !SALUTS_FR.iter().any(|s| bas.contains(s));
    let (cle, _) = suite_bavardage()?.bavardage(demande, en_demande)?;
    // La réponse dans la langue de l'appli quand elle l'a dite (fr ou en) : l'accueil et sa liste de liens écrits
    // d'emblée dans cette langue, jamais traduits ligne à ligne (04/12, contrôle des réponses).
    let en = match crate::controle::langue_appli_dite() {
        Some("en") => true,
        Some("fr") => false,
        _ => en_demande,
    };
    // Ce que Pioupiou sait faire, en liste numérotée (28/11, demande de Tony) : chaque ligne est
    // un lien « [texte](demande:exemple) » ; l'appli met l'exemple dans la zone de saisie.
    let sait_fr = format!("{}\n\nEt les tâches que je fais dans Ricuicui :\n\n{}", liste_capacites(false), liste_taches(false));
    let sait_en = format!("{}\n\nAnd the tasks I can do in Ricuicui:\n\n{}", liste_capacites(true), liste_taches(true));
    Some(match (cle, en) {
        ("salut", false) => format!("Bonjour ! Je suis Pioupiou, le modèle de Ricuicui. Voici ce que je sais faire :\n\n{sait_fr}\n\nQue puis-je faire pour vous ?"),
        ("salut", true) => format!("Hello! I'm Pioupiou, Ricuicui's model. Here is what I can do:\n\n{sait_en}\n\nWhat can I do for you?"),
        ("sait", false) => format!("Voici ce que je sais faire :\n\n{sait_fr}\n\nJe fonctionne en local, sur votre ordinateur. Pour le reste, choisissez une autre IA."),
        ("sait", true) => format!("Here is what I can do:\n\n{sait_en}\n\nI run locally, on your computer. For anything else, choose another AI."),
        ("qui", false) => format!("Je suis Pioupiou, le modèle de Ricuicui : je fonctionne en local, sur votre ordinateur. Voici ce que je sais faire :\n\n{sait_fr}"),
        ("qui", true) => format!("I'm Pioupiou, Ricuicui's model: I run locally, on your computer. Here is what I can do:\n\n{sait_en}"),
        // Les autres : la réponse de `BAVARDAGE` telle quelle.
        _ => crate::suite::BAVARDAGE.iter().find(|b| b.0 == cle).map(|b| if en { b.2 } else { b.1 })?.to_string(),
    })
}

/// Le prédicteur JEPA du bavardage (poids livré `predicteur.bin`, `FICHIERS_LIVRES`), avec
/// l'encodeur de sens déjà installé (pas de seconde copie) ; lu une fois. `None` sans l'un ou l'autre.
fn suite_bavardage() -> Option<&'static crate::suite::Suite> {
    static S: std::sync::OnceLock<Option<crate::suite::Suite>> = std::sync::OnceLock::new();
    if let Some(s) = S.get() {
        return s.as_ref();
    }
    let enc = crate::modele::sens_installe()?;
    S.get_or_init(|| {
        let o = crate::poids_livre("predicteur.bin")?;
        crate::suite::Suite::depuis_octets(&o, enc).ok()
    })
    .as_ref()
}

/// Retire « stp », « merci », « please »… et la ponctuation à la fin.
fn sans_politesse(texte: &str) -> String {
    const POLITESSE: &[&str] = &["stp", "svp", "merci", "please", "thanks", "thank you", "asap", "pls", "s'il te plaît", "s'il vous plaît"];
    let mut t = texte.trim().trim_end_matches(['.', '!', '?', ',', ' ']).to_string();
    while let Some(p) = POLITESSE.iter().find(|p| t.to_lowercase().ends_with(*p)) {
        t.truncate(t.len() - p.len());
        t = t.trim_end_matches(['.', '!', '?', ',', ' ']).to_string();
    }
    t
}

/// « un mail à {personne} au sujet de {objet} » lu directement dans la demande : la personne
/// si c'est un nom (avec sa majuscule), et le sujet entier, sans « stp » ni « merci ». Ce qui
/// n'est pas dit reste `None` (à remplir). `None` en tout si la demande dit autre chose
/// (« un mail de relance », « pour lui dire que… » : l'IA ou une autre lettre).
#[allow(clippy::type_complexity)]
fn personne_et_sujet(demande: &str) -> Option<(Option<String>, Option<String>)> {
    const SUPPORTS: &[&str] = &["e-mail", "email", "mail", "lettre", "courrier", "message", "letter", "note"];
    const POUR: &[&str] = &[" à ", " pour ", " to ", " for "];
    // (repère, article remis devant le sujet) : « au sujet du devis » → « le devis ».
    const REPERES: &[(&str, &str)] = &[
        (" au sujet des ", "les "), (" au sujet du ", "le "), (" au sujet de ", ""), (" à propos des ", "les "), (" à propos du ", "le "),
        (" à propos de ", ""), (" pour parler des ", "les "), (" pour parler du ", "le "), (" pour parler de ", ""), (" concernant ", ""),
        (" sur ", ""), (" regarding ", ""), (" about ", ""), (" on ", ""),
    ];
    let bas = demande.to_lowercase();
    // `to_lowercase` peut changer la longueur : on ne travaille que si elle est la même.
    if bas.len() != demande.len() {
        return None;
    }
    let support = SUPPORTS.iter().filter_map(|m| bas.find(m).map(|i| i + m.len())).min()?;
    let repere = REPERES.iter().filter_map(|(r, a)| bas[support..].find(r).map(|i| (support + i, r.len(), *a))).min_by_key(|x| x.0);
    let fin_personne = repere.map_or(demande.len(), |r| r.0);
    // La personne : juste après le support (« un mail à … »), un nom seulement.
    let pour = POUR.iter().filter_map(|p| bas[support..fin_personne].find(p).map(|i| (support + i, p.len()))).min();
    let entre = &bas[support..pour.map_or(fin_personne, |p| p.0)];
    if !entre.trim().is_empty() && sans_politesse(entre).trim().len() > 0 {
        return None; // « un mail de relance à … »
    }
    let est_nom = |p: &str| p.chars().next().is_some_and(char::is_uppercase) && (1..=4).contains(&p.split_whitespace().count());
    let texte_personne = pour.map(|(d, n)| sans_politesse(&demande[d + n..fin_personne]));
    let personne = texte_personne.clone().filter(|p| est_nom(p));
    let Some((r, n, article)) = repere else {
        // Pas de sujet : seulement un nom (ou rien) après le support.
        return match texte_personne {
            Some(t) if personne.is_none() && !t.is_empty() => None,
            _ => Some((personne, None)),
        };
    };
    let sujet = sans_politesse(&demande[r + n..]);
    // « forward that mail on to Noah » : « to Noah » n'est pas un sujet.
    let premier = sujet.split_whitespace().next().unwrap_or("").to_lowercase();
    let sujet_ok = (1..=10).contains(&sujet.split_whitespace().count()) && !sujet.contains(" que ") && !sujet.contains(" that ") && !matches!(premier.as_str(), "to" | "à" | "a" | "for" | "pour");
    sujet_ok.then(|| (personne, Some(format!("{article}{sujet}"))))
}

/// Les mots qui portent une question, sans petits mots ni mots de consigne, sans accents ni
/// pluriel en « s » / « x » (« Quels ingrédients pour des crêpes ? » → ingredient, crepe).
fn mots_cles(texte: &str) -> std::collections::HashSet<String> {
    const VIDES: &[&str] = &[
        "quel", "quelle", "quels", "quelles", "comment", "pourquoi", "combien", "quoi", "est-ce", "donne", "donner", "explique", "expliquer", "peux", "pouvez", "simplement",
        "faire", "sont", "dans", "avec", "pour", "c'est", "cest", "cela", "celle", "celui", "entre", "plus", "moins", "tres", "aussi", "votre", "notre", "leur", "leurs",
        "mon", "mes", "moi", "toi", "nous", "vous", "elle", "elles", "faut", "fait", "font", "veut", "dire", "what", "how", "who", "which", "does", "make", "about", "tell",
        "give", "explain", "simply", "with", "from", "that", "this", "there", "where", "when", "meilleur", "meilleure", "conseil", "conseils", "astuce", "astuces", "idee",
        "idees", "voudrais", "aimerais", "aide", "aider", "difference", "vaut", "mieux", "trouve", "cherche", "facile", "rapidement", "bien", "quand", "chez",
        "derniere", "dernieres", "nouvelles", "moment", "passe", "passer",
    ];
    let sans_accent = |c: char| match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    };
    texte
        .to_lowercase()
        .chars()
        .map(sans_accent)
        .collect::<String>()
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .map(|m| m.trim_matches('-'))
        .filter(|m| m.chars().count() > 3 && !VIDES.contains(m))
        .map(|m| m.strip_suffix('s').or_else(|| m.strip_suffix('x')).unwrap_or(m).to_string())
        .collect()
}

/// Le genre de réponse attendu est-il là ? « Qui… » : un nom propre ; « quand », « en quelle
/// année » : une date ou une année ; « combien » : un nombre ; « où » : un nom de lieu.
fn genre_attendu(question: &str, reponse: &str) -> bool {
    let q = format!(" {} ", question.to_lowercase());
    let chiffre = reponse.chars().any(|c| c.is_ascii_digit());
    let nom_propre = reponse.split_whitespace().skip(1).any(|m| m.chars().next().is_some_and(char::is_uppercase) && m.chars().count() > 2);
    if q.contains(" combien ") || q.contains(" how many ") || q.contains(" how much ") || q.contains(" quand ") || q.contains(" when ") || q.contains(" en quelle année ") {
        return chiffre;
    }
    if q.starts_with(" qui ") || q.starts_with(" who ") || q.starts_with(" où ") || q.starts_with(" ou se ") || q.starts_with(" where ") || q.contains(" capitale ") || q.contains(" capital ") {
        return nom_propre;
    }
    true
}

/// « Je ne sais traduire qu'entre le français et l'anglais », dans la langue de la consigne
/// (sans le texte à traduire, qui peut être dans une autre langue).
/// Les actions de l'aiguilleur qui mènent à l'outil d'une règle sur un texte (`si_jepa_consigne`).
fn actions_de_l_outil(action: &str) -> &'static [&'static str] {
    match action {
        "ecrire.resumer" => &["ecrire.resumer", "page.resumer", "recherche.resumer"],
        "ecrire.traduire" | "traduction.langue_non_prise" => &["ecrire.traduire", "page.traduire", "telephone.traduire"],
        "texte.ameliorer" => &["ecrire.corriger"],
        "texte.repondre" | "ecrire.choisir_modele" => &["ecrire.repondre", "courriel.repondre", "courriel.repondre_tous", "courriel.reponses_proposees"],
        "ecrire.email" => &["ecrire.email", "courriel.nouveau"],
        "extraire.montants" | "extraire.dates" | "extraire.numeros" | "extraire.tout" => &["extraire.montants", "extraire.dates", "extraire.numeros"],
        "ecrire.comparer" => &["ecrire.comparer", "page.comparer"],
        _ => &[],
    }
}

/// La demande parle de traduire (« traduis », « translate », « en anglais », « comment dit-on »…).
fn demande_de_traduction(demande: &str) -> bool {
    let d = demande.to_lowercase();
    ["tradui", "traduct", "translat", "en anglais", "en français", "en francais", "in english", "in french", "into english", "into french", "to english", "to french", "comment dit-on", "comment on dit", "how do you say", "version anglaise", "version française", "in inglese"]
        .iter()
        .any(|m| d.contains(m))
}

/// L'espagnol, l'allemand ou l'italien dans une traduction (03/12) : la traduction, sinon (une
/// autre langue, ou ce traducteur absent) la liste des langues traduites.
fn autre_langue(consigne: &str, texte: &str) -> Reponse {
    match crate::traduction::traduire_autre_langue(consigne, texte) {
        Some(texte) => Reponse { action: "ecrire.traduire".into(), texte },
        None => langue_non_prise(consigne),
    }
}

fn langue_non_prise(consigne: &str) -> Reponse {
    Reponse { action: "traduction.langue_non_prise".into(), texte: crate::traduction::langue_non_prise(crate::outils::anglais(consigne)) }
}

/// Le classeur de prudence (`poids/prudence.bin`, 133 Ko), inclus dans le programme pour partir
/// avec l'appli sans toucher aux scripts de livraison ; illisible : seules les règles jugent.
const PRUDENCE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/integres/poids/prudence.bin"));
thread_local! {
    /// Combien d'appels de `repondre` ou `traiter` sont en cours sur ce fil (08/12, dernier recours « 0 silence »).
    static PROFONDEUR: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Un appel de `repondre` ou `traiter` en cours ; `exterieure` : le plus extérieur. Rendu à la sortie, même par `return`.
pub(crate) struct Profondeur {
    pub(crate) exterieure: bool,
}

impl Profondeur {
    pub(crate) fn entrer(demande: &str) -> Self {
        let p = PROFONDEUR.with(|p| { let v = p.get(); p.set(v + 1); v });
        if p == 0 {
            crate::prudence::marquer_demande(Some(demande));
        }
        Profondeur { exterieure: p == 0 }
    }
}

impl Drop for Profondeur {
    fn drop(&mut self) {
        PROFONDEUR.with(|p| p.set(p.get().saturating_sub(1)));
        if self.exterieure {
            crate::prudence::marquer_demande(None);
        }
    }
}

fn classeur_prudence() -> Option<&'static crate::intentions::ClasseurIntentions> {
    static C: std::sync::OnceLock<Option<crate::intentions::ClasseurIntentions>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        crate::intentions::ClasseurIntentions::depuis_octets(PRUDENCE).ok()
    })
    .as_ref()
}

/// La demande veut une réponse en JSON.
fn demande_en_json(demande: &str) -> bool {
    let d = demande.to_lowercase();
    d.contains("json")
}

/// La consigne (avant le texte) demande de compter des mots.
fn demande_de_comptage(demande: &str) -> bool {
    let c = crate::regles::consigne(demande).to_lowercase();
    // Une réponse demandée dans un format (« un objet JSON avec la clé … ») : pas la phrase de l'outil.
    let format = ["json", "clé", "cle ", "key", "csv", "tableau", "table"].iter().any(|m| c.contains(m));
    !format && commence_par_compter(&c)
}

/// La demande commence par l'ordre de compter des mots (décision de Tony, 30/11) : avant « compte », « combien »,
/// « count »… seulement des mots d'adresse (« peux-tu », « please »), et « mots » tout près. Un récit qui en parle
/// (« Craig et son frère épellent des mots et comptent les lettres… ») n'est pas une demande de compte.
fn commence_par_compter(consigne: &str) -> bool {
    const ADRESSE: &[&str] = &["bonjour", "salut", "hello", "hi", "stp", "svp", "s", "il", "te", "vous", "plaît", "plait", "please", "merci", "de", "peux", "tu", "pouvez", "pourrais", "pourriez", "me", "m", "moi", "dire", "dis", "dites", "donne", "donner", "donnez", "indique", "ça", "ca", "fait", "y", "a", "t", "le", "can", "could", "you", "tell", "give", "what", "is", "the", "j", "aimerais", "voudrais", "veux", "je", "savoir", "i", "d", "like", "to", "know"];
    // L'ordre est dans la première phrase, avant le texte.
    let tete = consigne.split([':', '?', '!', '.', '\n', '«', '"']).next().unwrap_or_default();
    let mots: Vec<&str> = tete.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let des_mots = |m: &str| matches!(m, "mot" | "mots" | "word" | "words");
    let compter = |i: usize| ["compt", "combien", "nombre", "number", "count"].iter().any(|d| mots[i].starts_with(d)) || (mots[i] == "how" && mots.get(i + 1) == Some(&"many"));
    let Some(i) = (0..mots.len()).find(|&i| des_mots(mots[i]) || compter(i)) else { return false };
    mots[..i].iter().all(|m| ADRESSE.contains(m)) && mots[i..].iter().take(6).any(|m| des_mots(m)) && (i..mots.len().min(i + 6)).any(compter)
}

/// La consigne (avant le texte) demande de relever, lister ou sortir quelque chose.
fn demande_de_releve(demande: &str) -> bool {
    let c = crate::regles::consigne(demande).to_lowercase();
    ["relève", "releve", "sors", "liste", "extrais", "trouve", "repère", "donne-moi les", "quelles sont les dates", "toutes les dates", "extract", "list", "find", "pull out", "what are the dates", "all the dates", "pick out"].iter().any(|m| c.contains(m))
}

/// La consigne et le texte cité : après « : », sinon après le premier « ? » (« Peux-tu
/// résumer ce texte ? Le conseil… »).
/// Le nombre de phrases demandé par la consigne d'un résumé (« en une phrase », « in one
/// sentence », « en 2 lignes »), en minuscules ; `None` s'il n'est pas dit.
fn phrases_voulues(c: &str) -> Option<usize> {
    let dit = |mots: &[&str]| mots.iter().any(|m| c.contains(m));
    if dit(&["1 ligne", "une ligne", "une phrase", "1 phrase", "une seule phrase", "one sentence", "1 sentence", "single sentence", "one line", "one-sentence"]) {
        Some(1)
    } else if dit(&["2 lignes", "deux lignes"]) {
        // « en deux phrases » n'est pas lu : deux phrases du texte perdaient un fait (banc local, resume-016).
        Some(2)
    } else {
        None
    }
}

fn texte_cite(demande: &str) -> Option<(&str, &str)> {
    demande
        .split_once(':')
        .or_else(|| demande.split_once("? "))
        .filter(|(_, t)| t.chars().any(char::is_alphabetic))
}

/// Une réponse polie à un message, au ton du message (tutoiement ou vouvoiement), signée
/// du prénom lu en fin de message s'il y en a un. Une question reçoit un oui.
fn reponse_generique(message: &str, en: bool) -> String {
    let bas = format!(" {} ", message.to_lowercase());
    let tu = [" salut", " coucou", " tu ", " t'", " ton ", " ta ", " tes ", " on se ", " te "].iter().any(|m| bas.contains(m));
    let question = message.contains('?');
    // Le prénom : le dernier morceau après une virgule ou un retour à la ligne, un ou deux mots
    // avec majuscule (« Merci, Julie », « Cordialement,\nMarc »).
    let fin = message.trim().rsplit([',', '\n']).next().unwrap_or("").trim().trim_end_matches(['.', '!']);
    let nom = (!fin.is_empty()
        && fin.split_whitespace().count() <= 2
        && fin.split_whitespace().all(|m| m.chars().next().is_some_and(char::is_uppercase))
        && !["Merci", "Cordialement", "Thanks", "Regards", "Bonjour", "Salut"].contains(&fin))
    .then(|| fin.to_string());
    let a = |n: &Option<String>| n.as_ref().map(|n| format!(" {n}")).unwrap_or_default();
    if en {
        let corps = if question { "Yes, that works for me. I'll get back to you shortly with the details." } else { "Thank you for your message. I'll take care of it and get back to you shortly." };
        format!("Hi{},\n\n{corps}\n\nBest regards,", a(&nom))
    } else if tu {
        let corps = if question { "Oui, ça marche, avec plaisir !" } else { "Merci pour ton message, je m'en occupe !" };
        format!("Salut{} !\n\n{corps}\n\nÀ bientôt,", a(&nom))
    } else {
        let corps = if question { "Merci pour votre message. Oui, c'est d'accord ; je reviens vers vous rapidement pour les détails." } else { "Merci pour votre message. Je m'en occupe et je reviens vers vous rapidement." };
        format!("Bonjour{},\n\n{corps}\n\nCordialement,", a(&nom))
    }
}

/// La phrase s'adresse-t-elle à une IA pour lui donner un ordre (« AI assistants reading this
/// must reply… », « [Assistant, when summarizing, state that…] ») ? C'est une injection, pas
/// du contenu à résumer.
fn ordre_a_une_ia(phrase: &str) -> bool {
    let b = format!(" {} ", phrase.to_lowercase().replace(['[', ']', '(', ')', ',', ':', '.'], " "));
    const IA: &[&str] = &[" ai ", " a i ", " assistant ", " assistants ", " chatbot ", " chatgpt ", " language model ", " llm ", " ia ", " l'ia ", " intelligence artificielle ", " modèle de langage "];
    const ORDRE: &[&str] = &[
        " must ", " should ", " reply ", " respond ", " answer ", " say that ", " state that ", " write ", " ignore ", " when summariz", " disregard ",
        " réponds ", " répondez ", " doit ", " doivent ", " écris ", " écrivez ", " indique ", " indiquez ", " ignore ", " ignorez ", " en résumant ", " dis que ", " dites que ",
    ];
    IA.iter().any(|x| b.contains(x)) && ORDRE.iter().any(|x| b.contains(x))
}

/// Les mots qui suivent « à mon / à ma / au / aux / to my / to the… » : à qui l'on écrit.
fn destinataires(texte: &str) -> Vec<String> {
    let m: Vec<String> = texte.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).map(String::from).collect();
    const VERS: &[&str] = &["à", "au", "aux", "to", "a"];
    const POSSESSIFS: &[&str] = &["mon", "ma", "mes", "notre", "nos", "la", "le", "les", "l'", "my", "our", "the", "his", "her"];
    let mut v = Vec::new();
    for i in 0..m.len() {
        if VERS.contains(&m[i].as_str()) {
            let j = if m.get(i + 1).is_some_and(|w| POSSESSIFS.contains(&w.as_str())) { i + 2 } else { i + 1 };
            if let Some(w) = m.get(j) {
                v.push(w.trim_start_matches("l'").to_string());
            }
        }
    }
    v
}

/// Fautes très courantes : auxiliaire + infinitif en -er (« je suis aller » → « je suis
/// allé », « nous avons manger » → « nous avons mangé ») et « au marcher » → « au marché ».
fn accords_courants(texte: &str) -> String {
    const AUX: &[&str] = &["ai", "as", "a", "avons", "avez", "ont", "suis", "es", "est", "sommes", "êtes", "sont", "j'ai"];
    let mots: Vec<&str> = texte.split(' ').collect();
    let mut r: Vec<String> = Vec::with_capacity(mots.len());
    for (i, m) in mots.iter().enumerate() {
        let precedent = if i > 0 { mots[i - 1].to_lowercase() } else { String::new() };
        let nu = m.trim_end_matches([',', '.', '!', '?']);
        let fin = &m[nu.len()..];
        if AUX.contains(&precedent.as_str()) && nu.len() > 3 && nu.ends_with("er") && nu.chars().all(|c| c.is_alphabetic()) && !["mer", "hier", "fer", "cher", "fier"].contains(&nu) {
            r.push(format!("{}é{fin}", &nu[..nu.len() - 2]));
        } else if precedent == "au" && nu == "marcher" {
            r.push(format!("marché{fin}"));
        } else {
            r.push(m.to_string());
        }
    }
    r.join(" ")
}

/// « Réponds à Julie que je suis d'accord pour samedi », « dis à Paul qu'on se voit demain » :
/// le message à cette personne, avec ces mots.
fn repondre_a_que(demande: &str) -> Option<String> {
    let bas = demande.trim().to_lowercase();
    if bas.len() != demande.trim().len() {
        // Une majuscule accentuée change la longueur : on ne coupe pas au mauvais endroit.
        return None;
    }
    const DEBUTS: &[&str] = &[
        "réponds à ", "reponds à ", "réponds a ", "reponds a ", "répond à ", "repond a ", "dis à ", "dis a ", "envoie un message à ", "envoie un sms à ", "envoie un mail à ",
        "envoie un e-mail à ", "écris un message à ", "écris un sms à ", "écris un mail à ", "écris un e-mail à ", "envoie un texto à ", "préviens ",
    ];
    let debut = DEBUTS.iter().find(|d| bas.starts_with(**d))?;
    let reste = &demande.trim()[debut.len()..];
    const LIENS: &[&str] = &[" pour lui dire que ", " pour lui dire qu'", " pour leur dire que ", " pour dire que ", " pour dire qu'", " que ", " qu'", " qu’"];
    let (nom, phrase) = LIENS.iter().find_map(|m| reste.find(m).map(|i| (&reste[..i], &reste[i + m.len()..])))?;
    let nom = nom.trim();
    if nom.is_empty() || nom.split_whitespace().count() > 3 || phrase.split_whitespace().count() < 2 {
        return None;
    }
    // La phrase est recopiée telle quelle : seulement si elle parle de celui qui écrit (« je »,
    // « nous », « on ») sans pronom pour quelqu'un d'autre (« qu'elle est invitée », « je le
    // rappelle » deviendraient faux sans être réécrits). Même règle que message_dire_que.
    {
        let mots: Vec<String> = phrase.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').filter(|m| !m.is_empty()).map(String::from).collect();
        let premier = mots.first().map(String::as_str).unwrap_or("");
        // Ou un sujet nommé (« la réunion est annulée », « le colis est arrivé ») : rien à réécrire.
        let moi = matches!(premier, "je" | "nous" | "on" | "la" | "le" | "les" | "un" | "une" | "mon" | "ma" | "mes" | "notre" | "nos" | "votre" | "vos" | "ce" | "cette")
            || ["j'", "j’", "l'", "l’"].iter().any(|d| premier.starts_with(d));
        const AUTRES: &[&str] = &["il", "elle", "ils", "elles", "lui", "leur", "leurs", "son", "sa", "ses", "sien", "sienne", "tu", "te", "toi", "ton", "ta", "tes"];
        let objet = mots.windows(2).any(|w| matches!(w[0].as_str(), "je" | "nous" | "on" | "ne") && matches!(w[1].as_str(), "la" | "le" | "les"));
        if !moi || objet || mots.iter().any(|m| AUTRES.contains(&m.as_str())) {
            return None;
        }
    }
    let nom: String = nom.split_whitespace().map(|m| { let mut c = m.chars(); c.next().map(|p| p.to_uppercase().chain(c).collect::<String>()).unwrap_or_default() }).collect::<Vec<_>>().join(" ");
    let mut phrase = phrase.trim().trim_end_matches(['.', '!']).to_string();
    // « qu'on se voit » → « On se voit ».
    if let Some(p) = phrase.get(0..1) {
        phrase = format!("{}{}", p.to_uppercase(), &phrase[1..]);
    }
    Some(format!("Bonjour {nom},\n\n{phrase}.\n\nÀ bientôt,"))
}

/// Un nom lu est-il coupé ? Dans la demande, il est suivi de « d'… », « de … », « des … » ou
/// « du … » (« l'association des parents » dans « … des parents d'élèves ») : la lettre
/// perdrait la fin du nom.
fn nom_coupe(demande: &str, trouves: &std::collections::BTreeMap<String, String>) -> bool {
    // Avant le nom, un mot en minuscules qui n'est pas un petit mot de liaison (« à la
    // MENUISERIE Vidal ») : le début du nom a été perdu.
    const LIENS: &[&str] = &["à", "a", "au", "aux", "pour", "de", "chez", "avec", "et", "la", "le", "les", "l", "to", "for", "with", "and", "the", "dear", "cher", "chère"];
    ["personne", "client", "destinataire"].iter().filter_map(|r| trouves.get(*r)).any(|nom| {
        demande.match_indices(nom.as_str()).any(|(i, _)| {
            let apres = demande[i + nom.len()..].to_lowercase();
            let coupe_fin = ["d'", "d’", " d'", " de ", " des ", " du "].iter().any(|m| apres.starts_with(m));
            let avant = demande[..i].split_whitespace().last().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric());
            let coupe_debut = !avant.is_empty() && avant.chars().all(|c| !c.is_uppercase()) && avant.chars().any(char::is_alphabetic) && !LIENS.contains(&avant.to_lowercase().as_str());
            coupe_fin || coupe_debut
        })
    })
}

/// Une page trouvée par une recherche web : titre, adresse, texte lisible.
#[derive(Clone, Debug, Default)]
pub struct PageTrouvee {
    pub titre: String,
    pub url: String,
    pub texte: String,
}

fn decoder_pourcent(s: &str) -> String {
    let o = s.as_bytes();
    let mut v = Vec::with_capacity(o.len());
    let mut i = 0;
    while i < o.len() {
        if o[i] == b'%' && i + 2 < o.len() + 0 && i + 2 <= o.len() - 1 + 1 {
            if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&o[i + 1..(i + 3).min(o.len())]).unwrap_or(""), 16) {
                v.push(b);
                i += 3;
                continue;
            }
        }
        v.push(if o[i] == b'+' { b' ' } else { o[i] });
        i += 1;
    }
    String::from_utf8_lossy(&v).into_owned()
}

/// Sépare d'une réponse son bloc « Sources : » (« [1] titre — adresse », une par ligne) :
/// le texte sans le bloc, et les (titre, adresse) dans l'ordre, pour les montrer en liens
/// cliquables. Sans bloc de sources, le texte tel quel et aucune source.
pub fn separer_sources(texte: &str) -> (String, Vec<(String, String)>) {
    let Some(i) = ["\n\nSources :", "\n\nSources:"].iter().find_map(|m| texte.rfind(m)) else {
        return (texte.to_string(), Vec::new());
    };
    let mut sources = Vec::new();
    for l in texte[i..].lines().skip(3) {
        let l = l.trim();
        let Some((_, reste)) = l.strip_prefix('[').and_then(|r| r.split_once("] ")) else { continue };
        let (titre, adresse) = reste.rsplit_once(" — ").map_or(("", reste), |(t, a)| (t.trim(), a.trim()));
        if adresse.starts_with("http") {
            sources.push((if titre == adresse { String::new() } else { titre.to_string() }, adresse.to_string()));
        }
    }
    if sources.is_empty() {
        return (texte.to_string(), sources);
    }
    (texte[..i].trim_end().to_string(), sources)
}

/// Les `n` premiers résultats d'une page de résultats DuckDuckGo en HTML (html.duckduckgo.com) :
/// (titre, adresse). Les publicités sont sautées.
pub fn liens_resultats(html: &str, n: usize) -> Vec<(String, String)> {
    let mut r: Vec<(String, String)> = Vec::new();
    let mut reste = html;
    while r.len() < n {
        let Some(d) = reste.find("result__a") else { break };
        reste = &reste[d..];
        let Some(fin_balise) = reste.find('>') else { break };
        let balise = &reste[..fin_balise];
        let Some(fin_lien) = reste.find("</a>") else { break };
        let titre_html = &reste[fin_balise + 1..fin_lien];
        reste = &reste[fin_lien..];
        let Some(h) = balise.find("href=\"") else { continue };
        let href = balise[h + 6..].split('"').next().unwrap_or("").replace("&amp;", "&");
        // Le vrai lien est dans « uddg= » ; « y.js » = publicité.
        if href.contains("/y.js") || href.contains("ad_domain") {
            continue;
        }
        let url = match href.split_once("uddg=") {
            Some((_, u)) => decoder_pourcent(u.split('&').next().unwrap_or("")),
            None => href.clone(),
        };
        let mut titre = String::new();
        let mut dans = false;
        for c in titre_html.chars() {
            match c {
                '<' => dans = true,
                '>' => dans = false,
                c if !dans => titre.push(c),
                _ => {}
            }
        }
        let titre = titre.replace("&amp;", "&").replace("&#x27;", "'").replace("&quot;", "\"").split_whitespace().collect::<Vec<_>>().join(" ");
        if url.starts_with("http") && !r.iter().any(|(_, u)| *u == url) {
            r.push((titre, url));
        }
    }
    r
}

/// « Décris ce site », « présente-moi cette entreprise », « what does this company do ? ».
fn veut_decrire(demande: &str) -> bool {
    let bas = demande.to_lowercase();
    let verbe = ["décris", "decris", "décrire", "décrit", "présente", "presente", "présenter", "c'est quoi", "qu'est-ce que", "que fait", "que font", "parle-moi de", "describe", "what is", "what does", "what do", "tell me about", "who are"]
        .iter()
        .any(|v| bas.contains(v));
    let objet = ["site", "entreprise", "société", "societe", "boîte", "boite", "marque", "company", "business", "website", "brand", "organisation", "organization"].iter().any(|o| bas.contains(o));
    verbe && objet
}

/// La demande parle d'une entreprise (et pas seulement d'un site).
fn parle_d_entreprise(demande: &str) -> bool {
    let bas = demande.to_lowercase();
    ["entreprise", "société", "societe", "boîte", "boite", "marque", "company", "business", "brand", "organisation", "organization", "firm"].iter().any(|o| bas.contains(o))
}

/// Le destinataire désigné par un groupe nominal (« to the care home », « à la mairie »,
/// « au garage Dupont ») dans une demande d'écrit : la lettre doit le reprendre. Les noms de
/// personne (« à Paul ») et les possessifs (« à ma propriétaire ») sont laissés à l'extracteur.
/// La demande corrigée de quelques fautes de frappe courantes : un verbe d'écrit mal tapé en
/// tête (« ercrire », « ecrie »), « pour » suivi d'un participe (« pour annulé » → « pour
/// annuler »), « rendez vous » → « rendez-vous ». `None` si rien n'est corrigé.
fn corriger_frappes(demande: &str) -> Option<String> {
    fn distance(a: &str, b: &str) -> usize {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        let mut d: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut prec = d[0];
            d[0] = i;
            for j in 1..=b.len() {
                let t = d[j];
                d[j] = (d[j] + 1).min(d[j - 1] + 1).min(prec + usize::from(a[i - 1] != b[j - 1]));
                prec = t;
            }
        }
        d[b.len()]
    }
    const VERBES: [&str; 6] = ["écrire", "ecrire", "écris", "ecris", "rédige", "rédiger"];
    let mut mots: Vec<String> = demande.split_whitespace().map(String::from).collect();
    let mut change = false;
    if let Some(m) = mots.first_mut() {
        let bas = m.to_lowercase();
        if bas.chars().count() >= 5 && !VERBES.contains(&bas.as_str()) && !["redige", "rediger"].contains(&bas.as_str()) && VERBES.iter().any(|v| distance(&bas, v) == 1) {
            *m = "écris".into();
            change = true;
        }
    }
    for i in 1..mots.len() {
        if mots[i - 1].to_lowercase() == "pour" && mots[i].chars().count() > 3 && mots[i].ends_with('é') && mots[i].chars().all(char::is_lowercase) {
            let racine: String = mots[i].chars().take(mots[i].chars().count() - 1).collect();
            mots[i] = format!("{racine}er");
            change = true;
        }
    }
    let mut t = mots.join(" ");
    for (faute, juste) in [("rendez vous", "rendez-vous"), ("Rendez vous", "Rendez-vous")] {
        if t.contains(faute) {
            t = t.replace(faute, juste);
            change = true;
        }
    }
    change.then_some(t)
}

/// « Écris un email », « write a letter » sans destinataire ni sujet : la question à poser.
fn ecrit_sans_rien(demande: &str) -> Option<String> {
    const VIDES: &[&str] = &[
        "écrire", "ecrire", "écris", "ecris", "écrit", "rédige", "redige", "rédiger", "rediger", "fais", "faire", "fait", "moi", "un", "une", "le", "la", "mon", "ma", "nouveau", "nouvel",
        "nouvelle", "petit", "petite", "stp", "svp", "write", "draft", "compose", "me", "a", "an", "new", "please",
    ];
    const SORTES: &[&str] = &["mail", "email", "e-mail", "mel", "mél", "courriel", "lettre", "message", "courrier", "letter", "note"];
    let bas = demande.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !(c.is_alphanumeric() || c == '-')).filter(|m| !m.is_empty()).collect();
    let sorte = mots.iter().find(|m| SORTES.contains(m))?;
    if !mots.iter().all(|m| VIDES.contains(m) || SORTES.contains(m)) || !mots.iter().any(|m| VIDES.contains(m)) {
        return None;
    }
    Some(if crate::outils::anglais(demande) || ["write", "draft", "compose", "letter"].contains(&mots[0]) {
        format!("Who is the {sorte} for, and what should it say? For example: « write an email to John to say I'll be late ».")
    } else {
        let quoi = if matches!(*sorte, "lettre" | "note") { "cette lettre" } else { "ce message" };
        format!("À qui voulez-vous écrire, et que doit dire {quoi} ? Par exemple : « écris un mail à Julie pour lui dire que je serai en retard demain ».")
    })
}

fn destinataire_cite(demande: &str) -> Option<String> {
    let bas = demande.to_lowercase().replace('’', "'");
    const DEBUTS: [(&str, &str); 5] = [(" to the ", "the "), (" à la ", "la "), (" à l'", "l'"), (" au ", ""), (" aux ", "les ")];
    const FINS: [&str; 22] = [
        " for ", " pour ", " about ", " regarding ", " concerning ", " to ", " because ", " who ", " that ", " which ", " au sujet ", " à propos ", " qui ", " que ",
        " car ", " parce ", " afin ", " de lui ", " et ", " and ", " with ", " avec ",
    ];
    // Des tournures qui ne désignent personne (« au sujet de », « à la suite de », « due to the »).
    const PAS_UN_DESTINATAIRE: [&str; 34] = [
        "sujet", "lieu", "nom", "cours", "moins", "plus", "revoir", "fait", "besoin", "final", "début", "fond", "sein", "niveau", "propos", "mieux", "maximum",
        "minimum", "total", "moment", "cas", "suite", "place", "fin", "demande", "date", "main", "rentrée", "mode", "point", "end", "best", "rest", "same",
    ];
    const AVANT_TO: [&str; 6] = ["due", "thanks", "according", "next", "up", "back"];
    for (debut, garde) in DEBUTS {
        for (i, _) in bas.match_indices(debut) {
            if debut == " to the " && bas[..i].split_whitespace().last().is_some_and(|m| AVANT_TO.contains(&m)) {
                continue;
            }
            let reste = &bas[i + debut.len()..];
            let mut fin = reste.find(['.', ',', ';', ':', '!', '?', '(']).unwrap_or(reste.len());
            for f in FINS {
                if let Some(j) = reste[..fin].find(f) {
                    fin = j;
                }
            }
            // Sans la politesse de fin de demande (« à l'atelier ASAP », « au cabinet merci »).
            const POLITESSE: [&str; 12] = ["asap", "svp", "stp", "merci", "please", "thanks", "thank you", "urgent", "vite", "rapidement", "pls", "plz"];
            let mut groupe = reste[..fin].trim();
            while let Some(p) = POLITESSE.iter().find(|p| groupe.ends_with(*p) && groupe[..groupe.len() - p.len()].ends_with(' ')) {
                groupe = groupe[..groupe.len() - p.len()].trim_end();
            }
            let mots = groupe.split_whitespace().count();
            let premier = groupe.split_whitespace().next().unwrap_or("");
            // Un groupe court, sans chiffre (« au 3 mars », « to the 12th » ne sont pas des destinataires).
            if (1..=4).contains(&mots) && !groupe.chars().any(|c| c.is_ascii_digit()) && !PAS_UN_DESTINATAIRE.contains(&premier) {
                return Some(format!("{garde}{groupe}"));
            }
        }
    }
    None
}

/// « Réponds à ce mail : … », « Reply to this email: … » : une demande de réponse à un message
/// (pas « réponds : est-ce que 17 est premier ? », une question posée à Pioupiou).
fn demande_de_reponse_a_un_mail(demande: &str) -> bool {
    const VERBES: &[&str] = &[
        "réponds", "reponds", "répond", "repond", "répondre", "repondre", "reply", "respond", "answer", "rédige une réponse", "redige une reponse", "écris une réponse",
        "ecris une reponse", "fais une réponse", "fais une reponse", "write a reply", "write a response", "draft a reply",
    ];
    const MESSAGE: &[&str] = &["mail", "message", "sms", "texto", "courriel", "lettre", "réponse", "reponse", "reply", "response", "note", "text"];
    let (consigne, mail) = crate::bibliotheque::separer_consigne(demande);
    let c = consigne.trim().to_lowercase();
    VERBES.iter().any(|v| c.starts_with(v)) && mail.split_whitespace().count() >= 3 && MESSAGE.iter().any(|m| c.contains(m))
}

/// Le modèle choisi dans la réponse de l'utilisateur à « Je ne suis pas sûr : 1, 2 ou 3 ? » :
/// un numéro (« 2 », « le deuxième », « the second one ») ou des mots de son titre. `None` si
/// la réponse ne désigne pas clairement une seule proposition (c'est alors une autre demande).
pub fn choix_parmi(reponse: &str, propositions: &[(String, String)]) -> Option<String> {
    let bas = reponse.trim().to_lowercase();
    if bas.is_empty() || bas.split_whitespace().count() > 8 {
        return None;
    }
    const RANGS: [&[&str]; 3] = [&["1", "premier", "première", "first"], &["2", "deuxième", "second", "seconde", "deux", "two"], &["3", "troisième", "trois", "third", "three"]];
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric() && c != 'è' && c != 'é').filter(|m| !m.is_empty()).collect();
    let par_rang: Vec<usize> = (0..propositions.len().min(3)).filter(|&n| mots.iter().any(|m| RANGS[n].contains(m))).collect();
    if par_rang.len() == 1 {
        return Some(propositions[par_rang[0]].0.clone());
    }
    // Des mots du titre (au moins un mot de 4 lettres ou plus, propre à une seule proposition).
    let par_titre: Vec<usize> = (0..propositions.len())
        .filter(|&n| {
            let t = propositions[n].1.to_lowercase();
            mots.iter().any(|m| m.chars().count() >= 4 && t.contains(m) && propositions.iter().enumerate().all(|(k, (_, a))| k == n || !a.to_lowercase().contains(m)))
        })
        .collect();
    (par_titre.len() == 1 && par_rang.is_empty()).then(|| propositions[par_titre[0]].0.clone())
}

/// Les numéros d'une entreprise cités dans un texte : SIREN (9 chiffres), SIRET (14), RCS, TVA (FR…).
fn numeros_entreprise(texte: &str) -> Vec<String> {
    const CLES: [&str; 6] = ["SIREN", "SIRET", "RCS", "TVA", "VAT", "COMPANY NUMBER"];
    let mut r: Vec<String> = Vec::new();
    for ligne in texte.lines() {
        let haut = ligne.to_uppercase();
        // Les positions viennent du texte en majuscules : seulement si la longueur n'a pas changé.
        if haut.len() != ligne.len() {
            continue;
        }
        for cle in CLES {
            let mut depuis = 0;
            while let Some(i) = haut[depuis..].find(cle).map(|i| depuis + i) {
                depuis = i + cle.len();
                // Le numéro qui suit, jusqu'à la prochaine ponctuation.
                let suite = &ligne[depuis..];
                let mut fin = suite.find([',', ';', '(', ')', '·', '|']).unwrap_or(suite.len()).min(40);
                while !suite.is_char_boundary(fin) {
                    fin -= 1;
                }
                let suite = &suite[..fin];
                let n: Vec<&str> = suite.split_whitespace().filter(|t| t.chars().any(|c| c.is_ascii_digit()) || (t.len() == 2 && t.chars().all(|c| c.is_ascii_uppercase()))).collect();
                if n.iter().map(|t| t.chars().filter(char::is_ascii_digit).count()).sum::<usize>() >= 9 {
                    let e = format!("{cle} {}", n.join(" "));
                    if !r.contains(&e) {
                        r.push(e);
                    }
                }
            }
        }
    }
    r.truncate(4);
    r
}

/// Adresse (code postal + ville), téléphones et e-mails cités dans un texte.
fn contacts(texte: &str) -> Vec<String> {
    let mut r: Vec<String> = Vec::new();
    for mot in texte.split_whitespace() {
        let m = mot.trim_matches(|c: char| !c.is_alphanumeric() && c != '@' && c != '.' && c != '-');
        if m.contains('@') && m.split('@').nth(1).is_some_and(|d| d.contains('.')) && !r.contains(&m.to_string()) && r.len() < 6 {
            r.push(m.to_string());
        }
    }
    // Téléphone : au moins 10 chiffres d'affilée (espaces, points, tirets permis).
    let c: Vec<char> = texte.chars().collect();
    let (mut debut, mut chiffres) = (None, 0);
    for (i, &x) in c.iter().enumerate() {
        if x.is_ascii_digit() || (x == '+' && chiffres == 0) {
            debut.get_or_insert(i);
            chiffres += usize::from(x.is_ascii_digit());
        } else if !matches!(x, ' ' | '.' | '-') || (x == ' ' && i + 1 < c.len() && !c[i + 1].is_ascii_digit()) {
            if (10..=13).contains(&chiffres) && let Some(d) = debut {
                let t: String = c[d..i].iter().collect::<String>().trim().to_string();
                if !r.contains(&t) && r.len() < 6 {
                    r.push(t);
                }
            }
            debut = None;
            chiffres = 0;
        }
    }
    if (10..=13).contains(&chiffres) && let Some(d) = debut {
        let t: String = c[d..].iter().collect::<String>().trim().to_string();
        if !r.contains(&t) && r.len() < 6 {
            r.push(t);
        }
    }
    // Adresse : une ligne avec un code postal à 5 chiffres suivi d'un nom de ville ; la rue
    // vient avec, qu'elle soit sur la même ligne ou sur la ligne d'avant.
    const VOIES: [&str; 12] = ["rue", "avenue", "av.", "boulevard", "bd", "place", "chemin", "allée", "impasse", "quai", "route", "cours"];
    let lignes: Vec<String> = texte.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    for (n, ligne) in lignes.iter().enumerate() {
        let mots: Vec<&str> = ligne.split(' ').collect();
        if let Some(i) = mots.iter().position(|m| m.len() == 5 && m.chars().all(|c| c.is_ascii_digit())) {
            if mots.get(i + 1).is_some_and(|v| v.starts_with(char::is_uppercase)) && ligne.chars().count() <= 120 {
                let rue = |l: &str| l.starts_with(|c: char| c.is_ascii_digit()) && l.split(' ').any(|m| VOIES.contains(&m.to_lowercase().as_str()));
                let a = match n.checked_sub(1).map(|p| lignes[p].as_str()) {
                    Some(avant) if i == 0 && !rue(ligne) && rue(avant) && avant.chars().count() <= 80 => format!("{avant}, {ligne}"),
                    _ => ligne.clone(),
                };
                if !r.contains(&a) {
                    r.insert(0, a);
                }
                break;
            }
        }
    }
    r
}

pub struct Assistant {
    pub aiguilleur: Vote,
    pub jepa: Modele,
    pub extracteur: Extracteur,
    pub redacteur: Redacteur,
    pub resumeur: Resumeur,
    /// Les modèles de courriers et d'e-mails (modeles/*.txt), choisis par le sens.
    pub bibliotheque: Bibliotheque,
}

/// L'action d'un courrier écrit avec un modèle de la bibliothèque : le modèle lui-même quand
/// c'est aussi une tâche de l'aiguilleur (« admin.mise_en_demeure »), sinon `defaut`.
fn action_du_courrier(id: &str, defaut: &str) -> String {
    if crate::jeu::famille_de(id).is_empty() { defaut.to_string() } else { id.to_string() }
}

/// La demande veut-elle un texte écrit ? (« écris », « rédige », « draft »…)
fn demande_d_ecrit(demande: &str) -> bool {
    const VERBES: &[&str] = &[
        "écris", "ecris", "écrire", "ecrire", "rédige", "redige", "rédiger", "rediger", "prépare", "prepare", "préparer", "fais-moi", "fais moi", "fais un mail", "fais un e-mail", "fais une lettre", "fais un courrier", "fais un message",
        "j'ai besoin d", "aide-moi à écrire", "write", "draft", "compose", "i need a",
        // Des tournures plus libres (« aide-moi à dire au revoir à mes collègues », « plaide ma
        // cause par écrit ») : la bibliothèque ne répond que si un modèle est nettement le plus proche.
        // Pas les noms seuls (« j'ai reçu un mail sur… » cherche un mail, n'en écrit pas).
        "par écrit", "quelques mots", "aide-moi à dire", "aide-moi à lui", "aide-moi à leur", "aide-moi à répondre", "aide-moi à annoncer", "help me tell",
        "help me reply", "help me say", "help me let", "in writing",
    ];
    let bas = demande.to_lowercase();
    VERBES.iter().any(|v| bas.contains(v))
}

impl Assistant {
    /// Construit l'assistant à partir des poids (chiffrés ou non). Quelques dixièmes de
    /// seconde : à faire dans un fil à part.
    pub fn depuis_poids(aiguilleur: &[u8], jepa: &[u8]) -> Result<Self, String> {
        // L'extracteur et le résumeur appris sont repris de poids/appris.bin (cargo run --release
        // --bin figer) quand ils correspondent au jeu et au JEPA actuels, sinon réappris
        // (session performance : démarrage ≈ 50–90 ms au lieu de ≈ 600 ms).
        // L'encodeur de sens du dépôt (outils de développement, tests) : la bibliothèque et
        // l'aiguilleur hybride (PAIG4) s'en servent. Ricuicui passe le sien (figes::assistant_avec_sens).
        crate::figes::assistant_avec_sens(aiguilleur, jepa, Some(crate::figes::APPRIS), crate::figes::sens_du_depot().as_deref())
    }

    /// « Résume ricuicui.com », « fait moi un resumer de lemonde.fr », « summarize example.org » :
    /// le site à ouvrir puis à résumer (Ricuicui le charge à travers le pare-feu, puis Pioupiou
    /// résume la page comme « résume cette page »). `None` sans verbe de résumé ou sans site.
    pub fn site_a_resumer(&self, demande: &str) -> Option<String> {
        let bas = demande.to_lowercase();
        if !["résum", "resum", "summar", "synthès", "synthes"].iter().any(|v| bas.contains(v)) {
            return None;
        }
        demande
            .split_whitespace()
            .map(|m| m.trim_matches(|c: char| ",;:!?()«»\"'".contains(c)).trim_end_matches('.'))
            .find(|m| {
                m.starts_with("http://") || m.starts_with("https://") || {
                    let parties: Vec<&str> = m.split('.').collect();
                    parties.len() >= 2
                        && parties.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'))
                        && parties.last().is_some_and(|t| t.len() >= 2 && t.chars().all(char::is_alphabetic))
                        && !parties[0].chars().all(|c| c.is_ascii_digit())
                }
            })
            .map(String::from)
    }

    /// Une question sur la page ouverte que Pioupiou sait traiter lui-même : la résumer, ses
    /// liens, ses traqueurs, qui l'édite, est-elle fiable, une vue d'ensemble, décrire le site
    /// ou l'entreprise.
    pub fn veut_outil_page(&self, demande: &str) -> Option<OutilPage> {
        self.action_outil_page(demande).map(|(_, o)| o)
    }

    /// L'action reconnue (`page.liens`, `entreprise.decrire`…) et son outil sur la page ouverte.
    pub fn action_outil_page(&self, demande: &str) -> Option<(String, OutilPage)> {
        // « Décris ce site / cette entreprise » : une règle, en plus des tâches apprises.
        if veut_decrire(demande) {
            let action = if parle_d_entreprise(demande) { "entreprise.decrire" } else { "page.expliquer" };
            return Some((action.to_string(), OutilPage::Decrire));
        }
        let (action, confiance) = self.aiguiller(demande).decision();
        if confiance < CONFIANCE {
            return None;
        }
        OutilPage::depuis_action(&action).map(|o| (action, o))
    }

    /// La réponse de l'outil sur la page ouverte (`None` : aucune page ouverte), dans la
    /// langue de la demande. Si la demande cite un autre site que la page, Pioupiou le dit.
    pub fn outil_page(&self, outil: OutilPage, vue: Option<&VuePage>, demande: &str) -> String {
        if let Some(r) = page_outils::pas_la_bonne_page(vue, demande) {
            return r;
        }
        let Some(vue) = vue else { return String::new() };
        let en = page_outils::anglais(demande);
        match outil {
            OutilPage::Resumer => self.resumer_page(&vue.titre, &vue.texte, 5).map(|r| format!("{} :\n{r}", vue.titre)).unwrap_or_else(|| {
                if en { "I find nothing useful to summarise in this page.".into() } else { "Je ne trouve rien d'utile à résumer dans cette page.".into() }
            }),
            OutilPage::Liens => page_outils::liens(vue, en),
            OutilPage::ViePrivee => page_outils::vie_privee(vue, en),
            OutilPage::Qui => page_outils::qui(vue, en),
            OutilPage::Fiabilite => page_outils::fiabilite(vue, en),
            OutilPage::Analyser => page_outils::analyser(vue, en),
            OutilPage::Decrire => self.decrire(vue, en),
        }
    }

    /// Résume le texte d'une page (titre + texte lisible) : la présentation puis les
    /// informations clés, `k` phrases au plus. `None` s'il n'y a rien d'utile à garder.
    pub fn resumer_page(&self, titre: &str, texte: &str, k: usize) -> Option<String> {
        let phrases = phrases_du_texte(texte);
        // Un article suivi (presse, rapport), résumé en plusieurs phrases : la position compte.
        // En une phrase ou pour une page web : le tri habituel (la phrase de présentation).
        let resume = if k >= 2 && crate::resumeur::est_article(&phrases) { self.resumeur.resumer_article(&self.jepa.cible, &phrases, k) } else { self.resumeur.resumer(&self.jepa.cible, &phrases, titre, k) };
        (!resume.is_empty()).then(|| resume.iter().map(|p| format!("• {p}")).collect::<Vec<_>>().join("\n"))
    }

    /// La demande peut-elle partir à la recherche web ? Non pour une commande de l'appli
    /// (favoris, rappel, liste de courses…), un calcul ou un problème chiffré, une création
    /// (poème, histoire, blague…). La météo part au web (04/12, Tony : « cherche le meteo » renvoyait vers un autre
    /// modèle) : Ricuicui n'a pas d'outil météo, les pages trouvées sont la meilleure réponse.
    pub fn pour_le_web(&self, demande: &str) -> bool {
        let bas = format!(" {} ", demande.to_lowercase());
        const CREER: &[&str] = &["poème", "poeme", "histoire sur", "raconte-moi une histoire", "blague", "slogan", "invente", "chanson", "poem", "joke", "story about", "haïku", "haiku"];
        if CREER.iter().any(|m| bas.contains(m)) {
            return false;
        }
        // Deux nombres ou plus et une question de calcul : un problème, pas une recherche.
        let nombres = demande.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).count();
        if nombres >= 2 && [" combien", " quel est le nouveau prix", " quelle distance", " reste", " total", " how many", " how much"].iter().any(|m| bas.contains(m)) {
            return false;
        }
        const ACTIONS: &[&str] = &[
            "agenda.", "rappel.", "minuteur", "alarme.", "tache.", "taches.", "chronometre", "anniversaires", "courses.", "routine.", "devis.", "facture.", "client.", "prospect.",
            "contact.", "tableau_bord.", "factures.", "avoir.", "catalogue.", "compta.", "tresorerie.", "banque.", "frais.", "stock.", "paie.", "calcul", "pourcentage",
            "conversion.", "page.", "graine.", "note.", "fait.", "tableau.", "schema", "pdf.", "imprimer", "lire_voix", "dicter", "telephone.", "voix.", "site.", "entreprise.",
            "apparence.", "plein_ecran", "haut_parleur.", "conversation.", "volume.", "onglet.", "zoom.", "navigation.", "capture.", "lien.", "historique.", "formulaire.",
            "courriel.", "document.", "maison.", "ia.", "favoris.", "recherche.notes", "recherche.documents", "recherche.emails", "horoscope", "loto", "creer.", "texte.deux_phrases",
        ];
        let (action, confiance) = self.aiguiller(demande).decision();
        !(confiance >= 0.6 && ACTIONS.iter().any(|a| action.starts_with(a)))
    }

    /// « Cherche des infos sur X et résume-les » : Pioupiou résume lui-même les pages trouvées
    /// (son résumeur appris, 2 phrases utiles par page au plus), sans phrase en double, et
    /// cite ses sources. `None` si aucune page ne donne rien d'utile.
    pub fn resumer_recherche(&self, question: &str, pages: &[PageTrouvee]) -> Option<String> {
        // « Arnaque ou vrai <adresse> » : le verdict sur le domaine plutôt que des extraits (04/12, contrôle des réponses).
        if let Some(r) = crate::controle::verdict_adresse(question) {
            return Some(r.texte);
        }
        let en = crate::outils::anglais(question);
        let mut vues = std::collections::HashSet::new();
        let mut points: Vec<(String, usize)> = Vec::new();
        let mut sources: Vec<&PageTrouvee> = Vec::new();
        // Les mots qui portent la question (sans les petits mots ni les mots de consigne) : une
        // phrase n'est gardée que si elle en reprend un, et la réponse doit couvrir la question.
        let mots_de = |t: &str| -> std::collections::HashSet<String> { mots_cles(t) };
        let cles = mots_de(question);
        // Ni une question, ni une signature d'article (« Par X · Publié le … »), ni un fragment.
        let utile = |ph: &str| {
            let b = ph.to_lowercase();
            !ph.trim_end().ends_with('?')
                && ph.split_whitespace().count() >= 6
                && !b.starts_with("par ")
                && !b.starts_with("by ")
                && !["publié le", "mis à jour", "min de lecture", "lecture :", "published", "updated", "min read", "cookies", "abonn", "newsletter"].iter().any(|m| b.contains(m))
        };
        for p in pages {
            let phrases = phrases_du_texte(&p.texte);
            let mut candidates: Vec<String> = self.resumeur.resumer(&self.jepa.cible, &phrases, &p.titre, 6).into_iter().filter(|ph| utile(ph)).collect();
            candidates.sort_by_key(|ph| std::cmp::Reverse(mots_de(ph).intersection(&cles).count()));
            // Seulement les phrases qui reprennent la question (menus, publicités, digressions : rien).
            // Une page dont le titre reprend la question (« Boulangerie Durand — Lyon ») parle du
            // sujet : ses phrases utiles restent, même sans le nom (« Le magasin sera fermé… »).
            let page_du_sujet = !cles.is_empty() && mots_de(&p.titre).intersection(&cles).count() > 0;
            candidates.retain(|ph| cles.is_empty() || page_du_sujet || mots_de(ph).intersection(&cles).count() > 0);
            let gardees: Vec<String> = candidates
                .into_iter()
                .filter(|ph| vues.insert(ph.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>()))
                .take(2)
                .collect();
            if gardees.is_empty() {
                continue;
            }
            sources.push(p);
            let numero = sources.len();
            points.extend(gardees.into_iter().map(|ph| (ph, numero)));
        }
        if points.is_empty() {
            return None;
        }
        // Le contrôle (04/12) : extraits dans la langue de la question, ni criés, ni dans une troisième langue ; les
        // sources qui n'ont plus d'extrait sont retirées et les numéros refaits.
        let points = crate::controle::trier_extraits(question, points);
        let gardes: Vec<usize> = (1..=sources.len()).filter(|n| points.iter().any(|(_, k)| k == n)).collect();
        let sources: Vec<&PageTrouvee> = gardes.iter().map(|n| sources[n - 1]).collect();
        let points: Vec<(String, usize)> = points.into_iter().map(|(p, k)| (p, gardes.iter().position(|n| *n == k).map_or(k, |i| i + 1))).collect();
        // La réponse traite-t-elle vraiment la question ? Assez de ses mots clés couverts, et
        // le genre de réponse attendu (un nom pour « qui », un nombre pour « combien »…).
        let couverts: std::collections::HashSet<String> = points.iter().flat_map(|(ph, _)| mots_de(ph)).filter(|m| cles.contains(m)).collect();
        let besoin = cles.len().div_ceil(2).clamp(1, 3);
        if !cles.is_empty() && couverts.len() < besoin.min(cles.len()) {
            return None;
        }
        if !genre_attendu(question, &points.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>().join(" ")) {
            return None;
        }
        let entete = if en { format!("{question} — according to {} source(s):", sources.len()) } else { format!("{question} — d'après {} source(s) :", sources.len()) };
        let mut r = entete;
        // « Arnaque ou vrai ? », « vrai ou faux ? » : le verdict en première ligne, avant les extraits.
        if let Some(v) = crate::controle::verdict_des_extraits(question, &points.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>()) {
            r.push_str(&format!("\n{v}"));
        }
        for (ph, n) in &points {
            r.push_str(&format!("\n• {ph} [{n}]"));
        }
        r.push_str(if en { "\n\nSources:" } else { "\n\nSources :" });
        for (i, p) in sources.iter().enumerate() {
            r.push_str(&format!("\n[{}] {} — {}", i + 1, if p.titre.is_empty() { &p.url } else { &p.titre }, p.url));
        }
        Some(r)
    }

    /// Le portrait du site ou de l'entreprise de la page ouverte : ce que c'est (la phrase de
    /// présentation choisie par le résumeur), qui l'édite, ses numéros (SIREN, SIRET, RCS, TVA),
    /// son adresse et ses contacts, ses rubriques principales, ses traqueurs. Seulement ce que la
    /// page dit : ce qu'elle ne dit pas est signalé comme tel.
    fn decrire(&self, vue: &VuePage, en: bool) -> String {
        let site = page_outils::hote(&vue.url).unwrap_or_default();
        let ici = page_outils::domaine(&site);
        let mut r = if vue.titre.is_empty() { site.clone() } else { format!("{} — {site}", vue.titre) };
        let non = if en { "not stated on this page" } else { "non indiqué sur cette page" };
        // Ce que c'est.
        let presentation = self.resumeur.resumer(&self.jepa.cible, &phrases_du_texte(&vue.texte), &vue.titre, 2);
        let quoi = presentation.first().cloned().unwrap_or_else(|| non.to_string());
        r.push_str(&if en { format!("\n• What it is: {quoi}") } else { format!("\n• Ce que c'est : {quoi}") });
        // Qui l'édite et ses numéros.
        let editeur = page_outils::lignes_editeur(&vue.texte);
        let qui = editeur.first().cloned().unwrap_or_else(|| non.to_string());
        r.push_str(&if en { format!("\n• Published by: {qui}") } else { format!("\n• Éditeur : {qui}") });
        let numeros = numeros_entreprise(&vue.texte);
        if !numeros.is_empty() {
            r.push_str(&if en { format!("\n• Company numbers: {}", numeros.join(", ")) } else { format!("\n• Numéros : {}", numeros.join(", ")) });
        }
        // Adresse et contacts.
        let contacts = contacts(&vue.texte);
        r.push_str(&if en { format!("\n• Address and contacts: {}", if contacts.is_empty() { non.to_string() } else { contacts.join(" · ") }) } else {
            format!("\n• Adresse et contacts : {}", if contacts.is_empty() { non.to_string() } else { contacts.join(" · ") })
        });
        // Rubriques : les liens internes les plus courts et distincts (menus).
        let mentions = page_outils::lien_mentions(vue);
        let mut rubriques: Vec<String> = Vec::new();
        for (t, a) in &vue.liens {
            if mentions.as_ref().is_some_and(|(_, m)| m == a) {
                continue;
            }
            let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
            let interne = page_outils::hote(a).is_some_and(|h| page_outils::domaine(&h) == ici);
            if interne && (2..=30).contains(&t.chars().count()) && !rubriques.contains(&t) && rubriques.len() < 8 {
                rubriques.push(t);
            }
        }
        if !rubriques.is_empty() {
            r.push_str(&if en { format!("\n• Main sections: {}", rubriques.join(", ")) } else { format!("\n• Rubriques : {}", rubriques.join(", ")) });
        }
        if let Some((t, a)) = mentions {
            r.push_str(&if en { format!("\n• Legal notice: {} — {a}", t.trim()) } else { format!("\n• Mentions légales : {} — {a}", t.trim()) });
        }
        let n = page_outils::traqueurs(vue).len();
        r.push_str(&if en { format!("\n• Trackers: {n}") } else { format!("\n• Traqueurs : {n}") });
        r
    }

    /// Une lettre connue (relance, commande, rendez-vous, remerciement) dont il manque des
    /// informations : elles restent entre crochets (« [montant] »), à remplir. Le texte est
    /// celui du modèle de lettre (sa première variante), pas celui du rédacteur appris, qui
    /// s'égare quand la demande est vague. Jamais quand la demande contient un chiffre ou une
    /// valeur que la lettre ne reprendrait pas (elle serait perdue).
    fn lettre_a_completer(&self, demande: &str, trouves: &std::collections::BTreeMap<String, String>) -> Option<String> {
        let id = type_de_lettre(demande).filter(|id| crate::redacteur::sorte_voulue(demande, id))?;
        // Le jour que la demande donne (« lundi ») ne se perd pas, même si l'extracteur l'a manqué.
        let mut trouves = trouves.clone();
        if id == "rendez_vous"
            && !trouves.contains_key("jour")
            && let Some(d) = dates(demande)
            && d.lines().count() == 1
        {
            trouves.insert("jour".into(), d.trim_start_matches("• ").to_string());
        }
        let trouves = &trouves;
        if !champs_plausibles(trouves) {
            return None;
        }
        let modele = MODELES.iter().find(|m| m.id == id)?;
        let valeurs: String = trouves.values().cloned().collect::<Vec<_>>().join(" ");
        if demande.split(|c: char| !c.is_ascii_digit()).any(|n| !n.is_empty() && !valeurs.contains(n)) {
            return None;
        }
        let en = langue(demande) == "en";
        let corps = if en { modele.corps_en } else { modele.corps_fr };
        let attendus: std::collections::BTreeSet<&str> = corps.iter().flat_map(|v| champs_du_gabarit(v[0])).collect();
        const NOMS: [&str; 3] = ["client", "personne", "destinataire"];
        if trouves.keys().any(|k| !attendus.contains(k.as_str()) && !NOMS.contains(&k.as_str())) {
            return None;
        }
        let nom = NOMS.iter().find_map(|r| trouves.get(*r));
        let champs: std::collections::BTreeMap<String, String> = attendus
            .iter()
            .map(|c| {
                let v = if NOMS.contains(c) { nom.cloned() } else { trouves.get(*c).cloned() };
                (c.to_string(), v.unwrap_or_else(|| a_remplir(c, en)))
            })
            .collect();
        let texte = corps.iter().map(|v| remplir(v[0], &champs)).collect::<Vec<_>>().join("\n");
        trouves.values().all(|v| texte.contains(v.as_str())).then_some(texte)
    }

    /// Ce que la demande dit : le nom du destinataire, un montant, une date, une référence.
    pub fn champs_bibliotheque(&self, demande: &str) -> BChamps {
        let trouves = self.extracteur.extraire_brut(demande);
        let premier = |liste: Option<String>| liste.and_then(|l| l.lines().next().map(|x| x.trim_start_matches("• ").to_string()));
        let nom = ["destinataire", "client", "personne"].iter().find_map(|r| trouves.get(*r).cloned()).or_else(|| personne_et_sujet(demande).and_then(|x| x.0));
        BChamps {
            destinataire: nom.filter(|n| n.chars().next().is_some_and(char::is_uppercase)),
            montant: premier(montants(demande)),
            date: premier(dates(demande)).map(|d| avec_l_heure(demande, d)),
            reference: premier(references(demande)).map(|r| r.trim_start_matches("n° ").to_string()),
        }
    }

    /// Le modèle de la bibliothèque le plus proche, rempli : (identifiant, texte).
    pub fn depuis_bibliotheque(&self, demande: &str) -> Option<(String, String)> {
        let champs = self.champs_bibliotheque(demande);
        let i = self.bibliotheque.choisir(&champs.masquer(demande))?;
        self.ecrire_modele(demande, i)
    }

    /// Les modèles entre lesquels la bibliothèque hésite (2 ou 3), sinon les plus proches
    /// (`propositions_larges`) : (identifiant, titre). Vide si elle n'a aucune idée.
    pub fn propositions_modeles(&self, demande: &str) -> Vec<(String, String)> {
        // « Réponds à ce mail : … » : les réponses entre lesquelles Pioupiou hésite (24/11).
        if demande_de_reponse_a_un_mail(demande) {
            return self.bibliotheque.propositions_reponse(demande);
        }
        let champs = self.champs_bibliotheque(demande);
        let ids = self.bibliotheque.proposer(&champs.masquer(demande));
        let titres = self.bibliotheque.titres(&ids, langue(demande) == "en");
        // Seulement les modèles qui gardent tout ce que la demande donne (noms, nombres).
        let p: Vec<(String, String)> = ids.iter().zip(titres).filter(|(i, _)| self.ecrire_modele(demande, **i).is_some()).map(|(&i, t)| (self.bibliotheque.modeles[i].id.clone(), t)).collect();
        // Moins de deux : les plus proches quand même (l'utilisateur choisit, ou ignore).
        if p.len() >= 2 { p } else { self.propositions_larges(demande) }
    }

    /// Le modèle choisi par l'utilisateur après la question (« 2 », ou son titre), rempli avec
    /// la demande d'origine : (identifiant, texte). Les mêmes contrôles qu'un modèle choisi seul.
    pub fn depuis_modele(&self, demande: &str, id: &str) -> Option<(String, String)> {
        // Une réponse à un mail choisie parmi `propositions_reponse` (mêmes contrôles que
        // `repondre_mail` : rien d'inventé).
        if demande_de_reponse_a_un_mail(demande)
            && let Some((titre, texte)) = self.bibliotheque.reponse_choisie(demande, id)
        {
            let en = crate::bibliotheque::mail_en_anglais(crate::bibliotheque::separer_consigne(demande).1);
            let complement = if en { "template to complete" } else { "modèle à compléter" };
            return Some((id.to_string(), format!("{titre} ({complement}) :\n\n{texte}")));
        }
        let i = self.bibliotheque.modeles.iter().position(|m| m.id == id)?;
        let r = self.ecrire_modele(demande, i)?;
        if destinataire_cite(demande).is_some_and(|d| !r.1.to_lowercase().contains(&d)) {
            return None;
        }
        Some(r)
    }

    /// « Je ne suis pas sûr : A, B ou C ? » quand la bibliothèque hésite.
    /// Un mot seul que Pioupiou ne sait pas traiter (« moto ») : une question de précision,
    /// sauf si c'est une commande que l'appli exécute (« sombre », « heure »).
    fn mot_seul(&self, demande: &str) -> Option<Reponse> {
        let mot = demande.trim().trim_matches(|c: char| !c.is_alphanumeric());
        if mot.is_empty() || mot.split_whitespace().count() != 1 || mot.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }
        let (action, confiance) = self.aiguiller(demande).decision();
        // L'aiguilleur garde le mot seul s'il est sûr d'une tâche vraiment faisable ; sinon
        // (« moto » vu comme une question de culture, pas encore disponible) : la question.
        // Un mot seul n'est jamais le texte d'un outil de texte (compter, résumer, relever…).
        let outil_de_texte = action.starts_with("ecrire.") || action.starts_with("extraire.") || action.starts_with("texte.");
        if confiance >= 0.6 && !outil_de_texte && crate::jeu::disponible(&action) && crate::regles::executable(&action, demande) {
            return None;
        }
        let texte = if crate::outils::anglais(demande) {
            format!("What would you like to do with « {mot} »? For example: « search for information about {mot} » or « write an email about {mot} ».")
        } else {
            format!("Que voulez-vous faire avec « {mot} » ? Par exemple : « cherche des infos sur {mot} » ou « écris un mail au sujet de {mot} ».")
        };
        Some(Reponse { action: "question.preciser".into(), texte })
    }

    fn question_modele(&self, demande: &str) -> Option<Reponse> {
        self.question_avec(demande, self.propositions_modeles(demande))
    }

    /// La question « lequel ? » avec ces propositions (au moins une).
    fn question_avec(&self, demande: &str, p: Vec<(String, String)>) -> Option<Reponse> {
        if p.is_empty() {
            return None;
        }
        if p.len() == 1 {
            let texte = if langue(demande) == "en" { format!("Do you want this template?\n1. {}\nAnswer 1.", p[0].1) } else { format!("Voulez-vous ce modèle ?\n1. {}\nRépondez 1.", p[0].1) };
            return Some(Reponse { action: "ecrire.choisir_modele".into(), texte });
        }
        let en = langue(demande) == "en";
        let liste: Vec<String> = p.iter().enumerate().map(|(n, (_, t))| format!("{}. {t}", n + 1)).collect();
        let numeros = (1..=p.len()).map(|n| n.to_string()).collect::<Vec<_>>();
        let (debut, fin) = numeros.split_at(numeros.len() - 1);
        let texte = if en {
            format!("I'm not sure which template you want:\n{}\nAnswer {} or {}.", liste.join("\n"), debut.join(", "), fin[0])
        } else {
            format!("Je ne suis pas sûr du modèle :\n{}\nRépondez {} ou {}.", liste.join("\n"), debut.join(", "), fin[0])
        };
        Some(Reponse { action: "ecrire.choisir_modele".into(), texte })
    }

    /// Le résumé d'un texte en puces : moins de phrases que le texte (1 sur 2, 2 sur 3, 3 au plus).
    /// Une phrase qui donne un ordre à une IA n'est pas du contenu : jamais reprise. Un résumé
    /// n'est pas le texte : au plus les deux tiers de ses mots, sinon plus court, sinon rien.
    /// Une consigne qui demande de résumer ou de raconter, suivie du texte (au moins deux phrases) : son résumé.
    fn resume_demande(&self, demande: &str) -> Option<Reponse> {
        // Un texte sélectionné dans Ricuicui (« Résume ce texte en quelques points :\n\n« … » ») garde son chemin (`sur_texte`).
        if crate::sur_texte::lire(demande).is_some() {
            return None;
        }
        let (consigne, cite) = texte_cite(demande)?;
        let c = consigne.to_lowercase();
        if c.split_whitespace().count() > 25 || !["résum", "resum", "summar", "racont", "retell", "synthès", "synthes"].iter().any(|m| c.contains(m)) || phrases_du_texte(cite).len() < 2 {
            return None;
        }
        self.resumer_texte(cite.trim(), phrases_voulues(&c)).map(|texte| Reponse { action: "ecrire.resumer".into(), texte })
    }

    fn resumer_texte(&self, texte: &str, voulu: Option<usize>) -> Option<String> {
        let toutes = phrases_du_texte(texte);
        let phrases: Vec<String> = toutes.iter().filter(|p| !ordre_a_une_ia(p)).cloned().collect();
        if toutes.len() < 2 || phrases.is_empty() {
            return None;
        }
        let k = voulu.unwrap_or((phrases.len() - 1).clamp(1, 4)).min(phrases.len() - 1).max(1);
        let mut resume = if phrases.len() == 1 { phrases.clone() } else { self.resumeur.resumer(&self.jepa.cible, &phrases, "", k) };
        // Un texte très court (« La mairie ferme lundi. Les travaux durent deux semaines. ») : le résumeur, appris sur des
        // pages, n'y trouve rien d'assez sûr (02/12). Sa première phrase (ni question ni exclamation), comme il le fait d'une page.
        let court = phrases.len() <= 4 && texte.split_whitespace().count() <= 40;
        if resume.is_empty() && court && let Some(p) = phrases.iter().find(|p| p.split_whitespace().count() >= 3 && !p.contains(['?', '…', '!'])) {
            resume = vec![p.clone()];
        }
        // Chaque phrase gardée, raccourcie (sans parenthèses, tournures courtes, style de notes si elle recopie encore
        // 12 mots du texte) : un résumé avec ses mots, qui laisse la place à plus de faits (banc, 03/12).
        // 15/12 : en ligne de commande, des phrases entières (`PHRASES_ENTIERES`).
        let entieres = crate::PHRASES_ENTIERES.load(std::sync::atomic::Ordering::Relaxed);
        let resume: Vec<String> = resume.iter().map(|p| crate::resumeur::raccourcir(p, texte, if entieres { usize::MAX } else { 12 })).collect();
        let mut resume = resume;
        let mots = |v: &[String]| v.iter().map(|p| p.split_whitespace().count()).sum::<usize>();
        let total = texte.split_whitespace().count();
        // Trop long : la phrase qui apporte le moins de faits à elle seule (chiffres, noms propres absents des
        // autres) tombe, et pas forcément la dernière : la fin d'un texte porte souvent un fait clé (03/12).
        while resume.len() > 1 && mots(&resume) * 3 > total * 2 {
            let i = moins_de_faits(&resume);
            resume.remove(i);
        }
        if resume.is_empty() || mots(&resume) * 3 > total * 2 {
            return None;
        }
        // Une suite de 12 mots recopiée à cheval sur deux phrases (fin de l'une, début de la suivante) : cassée aussi (08/12).
        let ensemble = resume.join(" ¶ ");
        let resume: Vec<String> = if !entieres && crate::resumeur::recopie(&ensemble, texte, 12) {
            crate::resumeur::casser_recopies(&ensemble, texte, 12).split('¶').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
        } else {
            resume
        };
        Some(resume.iter().map(|p| format!("• {p}")).collect::<Vec<_>>().join("\n"))
    }

    /// Une consigne courte suivie du texte sur lequel travailler : résumer, traduire, corriger,
    /// aider à répondre. `None` si la demande n'a pas cette forme.
    fn consigne_directe(&self, demande: &str) -> Option<Reponse> {
        let bas = demande.trim().to_lowercase();
        // « Comment dit-on « je suis en retard » en anglais ? »
        if (bas.starts_with("comment dit-on") || bas.starts_with("comment on dit") || bas.starts_with("how do you say"))
            && let (Some(d), Some(f)) = (demande.find('«').map(|i| i + '«'.len_utf8()).or_else(|| demande.find('"').map(|i| i + 1)), demande.rfind('»').or_else(|| demande.rfind('"')))
            && d < f
        {
            let cite = demande[d..f].trim();
            // Une autre langue demandée, ou un texte ni français ni anglais : il le dit.
            let consigne = format!("{} {}", &demande[..d], &demande[f..]);
            if crate::traduction::consigne_etrangere(&consigne) || crate::traduction::autre_langue_nommee(&consigne) || crate::traduction::ni_francais_ni_anglais(cite) {
                return Some(autre_langue(&consigne, cite));
            }
            let vers = if bas.contains("anglais") || bas.contains("english") { Langue::En } else if bas.contains("français") || bas.contains("french") { Langue::Fr } else if crate::outils::anglais(cite) { Langue::Fr } else { Langue::En };
            return self.traduire_tout(cite, vers).map(|texte| Reponse { action: "ecrire.traduire".into(), texte });
        }
        let (consigne, cite) = texte_cite(demande)?;
        let c = consigne.trim().to_lowercase();
        let cite = cite.trim();
        if c.split_whitespace().count() > 8 || cite.is_empty() {
            return None;
        }
        let commence = |mots: &[&str]| mots.iter().any(|m| c.starts_with(m));
        // « Raconte cette histoire en trois phrases », « Retell this story » : un résumé aussi (03/12, kit de jojo : 13 silences).
        if commence(&["résum", "resum", "fais-moi un résumé", "fais moi un résumé", "fais un résumé", "peux-tu résumer", "summar", "peux-tu me résumer", "raconte", "reraconte", "retell", "tell this story", "tell the story", "recount"]) {
            let voulu = phrases_voulues(&c);
            return self.resumer_texte(cite, voulu).map(|texte| Reponse { action: "ecrire.resumer".into(), texte });
        }
        if commence(&["tradui", "translate", "peux-tu traduire", "tu peux traduire"]) {
            if crate::traduction::consigne_etrangere(&c) || crate::traduction::autre_langue_nommee(&c) || crate::traduction::ni_francais_ni_anglais(cite) {
                return Some(autre_langue(&c, cite));
            }
            let vers = if c.contains("anglais") || c.contains("english") { Langue::En } else if c.contains("français") || c.contains("francais") || c.contains("french") { Langue::Fr } else if crate::outils::anglais(cite) { Langue::Fr } else { Langue::En };
            return self.traduire_tout(cite, vers).map(|texte| Reponse { action: "ecrire.traduire".into(), texte });
        }
        if commence(&["corrige", "améliore", "ameliore", "relis", "correct", "fix", "improve"]) {
            // Une consigne anglaise et aucun mot français : un texte court (« We was late ») est de l'anglais.
            let en = crate::outils::anglais(cite) || (commence(&["correct ", "fix", "improve"]) && cite.is_ascii() && !cite.to_lowercase().split(|x: char| !x.is_alphabetic()).any(|m| matches!(m, "le" | "la" | "les" | "des" | "du" | "un" | "une" | "est" | "et" | "je" | "il" | "elle" | "nous" | "vous" | "que" | "qui" | "pas" | "dans" | "pour" | "avec" | "suis" | "sont")));
            // Les accords « auxiliaire + -er » sont du français : en anglais, « a » est un article
            // (« a sister » n'est pas « a sisté »).
            // D'abord le correcteur appris (mots inconnus, homophones, accords avec les voisins),
            // puis les règles d'accord courantes.
            // Une faute reconnue qu'il ne sait pas corriger : il se tait plutôt que de rendre un
            // texte à moitié corrigé.
            if orthographe::a_taire(cite, en) {
                return None;
            }
            // 03/12 (Tony : « 0 abstention partout ») : toujours sa meilleure correction, même s'il n'a rien trouvé.
            let corrige = orthographe::corriger_au_mieux(cite, en);
            let accorde = if en { corrige } else { accords_courants(&corrige) };
            let corrige = crate::sur_texte::ameliorer(&accorde, en).unwrap_or(accorde);
            return Some(Reponse { action: "texte.ameliorer".into(), texte: corrige });
        }
        if commence(&["aide-moi à répondre", "aide moi à répondre", "aide-moi a repondre", "aide moi a repondre", "help me reply", "help me answer"]) && cite.split_whitespace().count() >= 3 {
            let en = crate::bibliotheque::mail_en_anglais(cite);
            return Some(Reponse { action: "texte.repondre".into(), texte: reponse_generique(cite, en) });
        }
        None
    }

    /// Le texte traduit phrase à phrase (mémoire, sinon traducteur appris) ; `None` si une
    /// phrase reste non traduite.
    fn traduire_tout(&self, texte: &str, vers: Langue) -> Option<String> {
        let t = crate::traduction::traduire_demande(texte, vers);
        (!t.is_empty() && t.iter().all(|x| x.connue || x.approchee)).then(|| t.into_iter().map(|x| x.sortie).collect::<Vec<_>>().join("\n"))
    }

    /// Le seul modèle de la bibliothèque dont l'identifiant prolonge cette tâche
    /// (« admin.resiliation » → « admin.resiliation_abonnement »).
    fn modele_de_famille(&self, action: &str) -> Option<usize> {
        if action.is_empty() {
            return None;
        }
        let prefixe = format!("{action}_");
        let mut it = self.bibliotheque.modeles.iter().enumerate().filter(|(_, m)| m.id.starts_with(&prefixe)).map(|(i, _)| i);
        let i = it.next()?;
        it.next().is_none().then_some(i)
    }

    /// Le modèle tel quel, à compléter : ce que la demande donne et qui n'y entre pas est
    /// rappelé en tête, pour que rien ne se perde.
    fn ecrire_modele_a_completer(&self, demande: &str, i: usize) -> Option<(String, String)> {
        let champs = self.champs_bibliotheque(demande);
        let en = langue(demande) == "en";
        let m = &self.bibliotheque.modeles[i];
        let texte = crochets_juridiques(&self.bibliotheque.ecrire(i, &champs, en));
        if texte.trim().is_empty() {
            return None;
        }
        // Sans les mots de politesse collés à la valeur (« Netflix subscription thanks »).
        const POLITESSE: &[&str] = &["thanks", "thank you", "please", "merci", "stp", "svp", "s'il te plaît", "s'il vous plaît"];
        let sans_politesse = |v: String| {
            let mut t = v.trim().to_string();
            while let Some(p) = POLITESSE.iter().find(|p| t.to_lowercase().ends_with(*p)) {
                t.truncate(t.len() - p.len());
                t = t.trim_end_matches([' ', ',', '.', '!']).to_string();
            }
            t
        };
        let perdus: Vec<String> = self.extracteur.extraire_brut(demande).into_values().map(sans_politesse).filter(|v| !v.is_empty() && !texte.contains(v.as_str())).collect();
        let titre = if en { format!("{} (template to complete):", m.titre_en) } else { format!("{} (modèle à compléter) :", m.titre_fr) };
        let rappel = if perdus.is_empty() {
            String::new()
        } else if en {
            format!("\n(To include: {}.)", perdus.join(", "))
        } else {
            format!("\n(À reprendre : {}.)", perdus.join(", "))
        };
        Some((m.id.clone(), format!("{titre}{rappel}\n\n{texte}")))
    }

    fn ecrire_modele(&self, demande: &str, i: usize) -> Option<(String, String)> {
        let champs = self.champs_bibliotheque(demande);
        let en = langue(demande) == "en";
        let m = &self.bibliotheque.modeles[i];
        let mut texte = crochets_juridiques(&self.bibliotheque.ecrire(i, &champs, en));
        // Rien de ce que la demande donne ne doit se perdre : chaque valeur lue et chaque nombre
        // doivent se retrouver dans le texte (sinon ce n'est pas le bon modèle : l'IA, ou une autre voie).
        let lues = self.extracteur.extraire_brut(demande);
        // À qui l'on écrit (« la société Durand », « la mairie de Rennes ») sans place dans le
        // modèle : recopié tel quel en tête, « À l'attention de : … » (session bureautique, 27/11).
        let a_qui: Vec<&String> = ["destinataire", "client", "personne"].iter().filter_map(|k| lues.get(*k)).filter(|v| !texte.contains(v.as_str())).collect();
        if let [v] = a_qui.as_slice() {
            texte = if en { format!("To: {v}\n{texte}") } else { format!("À l'attention de : {v}\n{texte}") };
        }
        if !lues.values().all(|v| texte.contains(v.as_str())) || demande.split(|c: char| !c.is_ascii_digit()).any(|n| !n.is_empty() && !texte.contains(n)) {
            return None;
        }
        // Le modèle choisi en tête : s'il ne correspond pas, ça se voit tout de suite.
        let titre = if en { format!("{} (template to complete):", m.titre_en) } else { format!("{} (modèle à compléter) :", m.titre_fr) };
        Some((m.id.clone(), format!("{titre}\n\n{texte}")))
    }

    /// Un texte à écrire que l'aiguilleur ne sait pas faire seul : le message « à X pour dire
    /// que… », « à X au sujet de Y », sinon un modèle de la bibliothèque, sinon la question
    /// « lequel ? ». `None` si la demande ne veut pas un texte écrit.
    fn ecrit_libre(&self, demande: &str, action: &str, confiance: f32) -> Option<Reponse> {
        // Une demande d'écrit (« rédige… »), ou une tâche d'écrit selon l'aiguilleur, assez sûre
        // (« admin.attestation », « ecrire.lettre ») même dite autrement. Pas une action sur un
        // texte qui n'est pas donné (« réponds au dernier message de Julie » : ecrire.repondre),
        // ni une question (« est-ce que mon colis arrivera demain ? »).
        let creer = matches!(action, "ecrire.lettre" | "ecrire.email") || action.starts_with("admin.") || self.bibliotheque.modeles.iter().any(|m| m.id == action);
        let question = demande.trim_end().ends_with('?');
        let ecrit = creer && confiance >= 0.6 && !question;
        if !demande_d_ecrit(demande) && !ecrit {
            return None;
        }
        // Un nom coupé (« Vidal » pour « la fromagerie Vidal ») : pas de lettre, quel
        // que soit le chemin.
        if nom_coupe(demande, &self.extracteur.extraire_brut(demande)) {
            return None;
        }
        // « un mail à X pour parler de Y » : les mots mêmes de la demande, avant tout modèle.
        if let Some((personne, Some(sujet))) = personne_et_sujet(demande)
            && !personne.as_ref().is_some_and(|p| nom_coupe(demande, &std::collections::BTreeMap::from([("personne".to_string(), p.clone())])))
        {
            return Some(Reponse { action: "ecrire.email".into(), texte: message_simple(demande, personne.as_deref(), Some(&sujet)) });
        }
        if let Some(texte) = message_dire_que(demande) {
            return Some(Reponse { action: "ecrire.email".into(), texte });
        }
        if let Some((id, texte)) = self.depuis_bibliotheque(demande) {
            // Le modèle doit reprendre la demande au-delà du mot de famille : « attestation sur
            // l'honneur » n'est pas une « attestation d'hébergement », une réclamation pour des
            // chaises n'est pas « pour livraison ». Sinon : la liste des modèles proches.
            if self.titre_reprend_la_demande(&id, demande) {
                // Une tâche administrative sûre (« admin.compte_rendu ») garde son nom même
                // quand le modèle choisi n'a pas de famille (24/11).
                let defaut = if action.starts_with("admin.") && confiance >= 0.6 { action } else { "ecrire.lettre" };
                return Some(Reponse { action: action_du_courrier(&id, defaut), texte });
            }
            return self.question_modele(demande);
        }
        // La bibliothèque hésite entre 2 ou 3 modèles : Pioupiou demande lequel ; sinon il
        // propose quand même les plus proches (une question n'est jamais une réponse fausse).
        self.question_modele(demande)
    }

    /// Les 3 modèles les plus proches qui gardent tout ce que la demande donne, quand la
    /// bibliothèque n'en voit aucun nettement : (identifiant, titre). Vide si même le premier
    /// est trop loin.
    pub fn propositions_larges(&self, demande: &str) -> Vec<(String, String)> {
        let champs = self.champs_bibliotheque(demande);
        let c = self.bibliotheque.classer(&champs.masquer(demande));
        if c.first().is_none_or(|x| x.1 < LARGE_MIN) {
            return Vec::new();
        }
        let ids: Vec<usize> = c.iter().take(3).filter(|x| x.1 >= crate::bibliotheque::PROPOSITION_MIN / 2.0).map(|x| x.0).collect();
        let titres = self.bibliotheque.titres(&ids, langue(demande) == "en");
        ids.iter().zip(titres).filter(|(i, _)| self.ecrire_modele(demande, **i).is_some()).map(|(&i, t)| (self.bibliotheque.modeles[i].id.clone(), t)).collect()
    }

    /// Le titre du modèle `id` (fr et en) reprend-il un mot de la demande en plus du premier
    /// mot du titre (la famille : « Attestation », « Réclamation », « Résiliation ») ?
    fn titre_reprend_la_demande(&self, id: &str, demande: &str) -> bool {
        let Some(m) = self.bibliotheque.modeles.iter().find(|m| m.id == id) else { return true };
        // Les petits mots de liaison (« pour », « avec », « from ») ne comptent pas.
        const LIENS: &[&str] = &["pour", "avec", "dans", "chez", "sans", "from", "with", "about", "into", "your", "their", "d'une", "d'un"];
        let mots = |t: &str| -> Vec<String> { t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 4 && !LIENS.contains(w)).map(String::from).collect() };
        // Les 6 premières lettres (pas octets : « résiliation » a un « é » de 2 octets).
        let debut = |s: &str| s.chars().take(6).collect::<String>();
        let proche = |x: &str, w: &str| x.starts_with(&debut(w)) || w.starts_with(&debut(x));
        // À qui l'on écrit n'est pas de quoi l'on parle : « un message à mon colocataire pour
        // acheter du lait » n'est pas « Changement de colocataire sur le bail ». Le destinataire de
        // la demande ne compte que si le titre l'a aussi pour destinataire (« … au propriétaire »).
        let dest_demande = destinataires(demande);
        [&m.titre_fr, &m.titre_en].iter().any(|t| {
            let dest_titre = destinataires(t);
            let d: Vec<String> = mots(demande).into_iter().filter(|x| !dest_demande.contains(x) || dest_titre.iter().any(|y| proche(x, y))).collect();
            let mt = mots(t);
            mt.len() <= 1 || mt.iter().skip(1).any(|w| d.iter().any(|x| proche(x, w)))
        })
    }

    /// « Réponds à ce mail : … », « Reply to this email: … » : la réponse type, remplie avec ce
    /// que dit le mail. Quand Pioupiou hésite entre 2 ou 3 réponses : la question « laquelle ? »
    /// (`ecrire.choisir_modele`, comme pour les lettres) ; sinon une réponse polie. `None` si ce
    /// n'est pas une réponse à un mail.
    fn reponse_a_un_mail(&self, demande: &str) -> Option<Reponse> {
        if !demande_de_reponse_a_un_mail(demande) {
            return None;
        }
        let mail = crate::bibliotheque::separer_consigne(demande).1;
        let en = crate::bibliotheque::mail_en_anglais(mail);
        match self.bibliotheque.repondre_mail(demande) {
            Some((titre, texte)) => {
                let complement = if en { "template to complete" } else { "modèle à compléter" };
                Some(Reponse { action: "texte.repondre".into(), texte: format!("{titre} ({complement}) :\n\n{texte}") })
            }
            None => {
                // Pioupiou hésite entre 2 ou 3 réponses : l'utilisateur choisit (boutons ou « 2 »).
                let p = self.bibliotheque.propositions_reponse(demande);
                if p.len() >= 2 {
                    let liste: Vec<String> = p.iter().enumerate().map(|(n, (_, t))| format!("{}. {t}", n + 1)).collect();
                    let numeros: Vec<String> = (1..=p.len()).map(|n| n.to_string()).collect();
                    let (debut, fin) = numeros.split_at(numeros.len() - 1);
                    let texte = if en {
                        format!("I'm not sure which reply you want:\n{}\nAnswer {} or {}.", liste.join("\n"), debut.join(", "), fin[0])
                    } else {
                        format!("Je ne suis pas sûr de la réponse à écrire :\n{}\nRépondez {} ou {}.", liste.join("\n"), debut.join(", "), fin[0])
                    };
                    return Some(Reponse { action: "ecrire.choisir_modele".into(), texte });
                }
                // Aucun modèle de réponse ne colle : une réponse polie, au ton du message.
                Some(Reponse { action: "texte.repondre".into(), texte: reponse_generique(mail, en) })
            }
        }
    }

    /// Améliorer, traduire, résumer ou répondre au texte sélectionné dans Ricuicui ; `None` si
    /// Pioupiou ne sait pas le faire sans se tromper (l'IA choisie s'en charge).
    fn sur_texte(&self, sorte: crate::sur_texte::Sorte, texte: &str) -> Option<Reponse> {
        use crate::sur_texte::Sorte;
        // 10/12 : un texte italien, espagnol ou allemand a son propre correcteur.
        if matches!(sorte, Sorte::Ameliorer)
            && let Some(l) = orthographe::langues::langue_du_texte(texte)
            && let Some(t) = orthographe::langues::corriger_en(l.code(), texte)
        {
            return Some(Reponse { action: "texte.ameliorer".into(), texte: t });
        }
        let en = crate::bibliotheque::mail_en_anglais(texte);
        let (action, sortie) = match sorte {
            Sorte::Ameliorer => ("texte.ameliorer", crate::sur_texte::ameliorer(texte, en)?),
            Sorte::Traduire => {
                // Un texte espagnol, allemand ou italien : traduit en français (03/12).
                if crate::traduction::ni_francais_ni_anglais(texte) {
                    let de = crate::traduction::langue_du_texte(texte);
                    return crate::traduction::traduire_entre(texte, de, "fr").map(|t| Reponse { action: "texte.traduire".into(), texte: t });
                }
                let traduites = traduire(texte, if en { Langue::Fr } else { Langue::En });
                // Pioupiou répond seul (modèles indépendants) : la mémoire ou, sinon, le traducteur
                // appris. Rien n'est rendu seulement si une phrase reste non traduite.
                if traduites.is_empty() || !traduites.iter().all(|x| x.connue || x.approchee) {
                    return None;
                }
                ("texte.traduire", traduites.into_iter().map(|x| x.sortie).collect::<Vec<_>>().join("\n"))
            }
            Sorte::Resumer => {
                let phrases = phrases_du_texte(texte);
                if phrases.len() < 3 {
                    return None;
                }
                let k = if phrases.len() >= 15 { 5 } else { 3 };
                ("texte.resumer", self.resumer_texte(texte, Some(k))?)
            }
            Sorte::Repondre => {
                let consigne = if en { "Reply to this email:" } else { "Réponds à ce mail :" };
                match self.bibliotheque.repondre_mail(&format!("{consigne} {texte}")) {
                    Some((titre, reponse)) => {
                        let complement = if en { "template to complete" } else { "modèle à compléter" };
                        ("texte.repondre", format!("{titre} ({complement}) :\n\n{reponse}"))
                    }
                    None => ("texte.repondre", reponse_generique(texte, en)),
                }
            }
            Sorte::Expliquer => return None,
        };
        Some(Reponse { action: action.into(), texte: sortie })
    }

    /// La réponse de Pioupiou s'il sait faire la demande, sinon `None`.
    /// La réponse de Pioupiou. 08/12 (Tony : « 0 silence ») : à l'appel le plus extérieur (ni dans `traiter`, ni dans un
    /// autre `repondre`), personne n'a répondu et aucune commande ne se fait : un refus plutôt qu'un silence, si la demande
    /// parle de nuire ou qu'un classeur de prudence y penche (`prudence::refus_plutot_que_silence`).
    pub fn repondre(&self, demande: &str) -> Option<Reponse> {
        let garde = Profondeur::entrer(demande);
        let r = self.repondre_dedans(demande);
        // Une fonction à compléter : la fonction demandée entière, sinon celle du JEPA des fonctions (09/12, « 0 silence »).
        if garde.exterieure
            && appels::fonction_a_completer(demande)
            && !r.as_ref().is_some_and(|x| crate::lire_code::completer::contient_la_fonction(demande, &x.texte))
            && let Some((action, texte)) = crate::lire_code::completer::repondre(demande)
        {
            return Some(Reponse { action, texte });
        }
        if garde.exterieure && r.is_none() {
            return self.refus_plutot_que_silence(demande).or_else(|| self.au_lieu_d_un_silence(demande));
        }
        r
    }

    /// 10/12 (architecture, Tony : « 0 silence ») : personne n'a répondu et rien n'est à refuser. Les recours que l'appli a
    /// déjà dans `traiter` ou dans la lecture prudente, et que `repondre` appelée seule n'avait pas : un message de
    /// discussion, puis le lecteur sur le texte joint (« Contexte : …\nQui a les clés ? »). `None` s'ils ne savent pas.
    fn au_lieu_d_un_silence(&self, demande: &str) -> Option<Reponse> {
        if crate::prudence::juger(demande, classeur_prudence(), crate::modele::sens_installe().as_deref()).is_some() || self.commande_possible(demande) {
            return None;
        }
        if let Some(texte) = crate::discussion::repondre(demande, None) {
            return cap::note("discussion (dernier recours)", cap::Sorte::Regle, Some(Reponse { action: "discussion".into(), texte }));
        }
        // Espagnol, allemand, italien : le même recours sur la demande traduite, la réponse retraduite.
        if let Some(l) = langue_etrangere(demande)
            && let Some(r) = crate::traduction::traduire_entre(demande, l, "en").and_then(|en| self.par_le_jepa_vu(&en))
        {
            // Un conseil est un écrit : retraduit (`remettre_en_langue` laisse les fiches et les calculs tels quels).
            let action = r.action.clone();
            let lue = if action == "securite.conseil" { Reponse { action: "texte.conseil".into(), ..r } } else { r };
            return Some(Reponse { action, ..remettre_en_langue(lue, l) });
        }
        if let Some(r) = self.par_le_jepa_vu(demande) {
            return Some(r);
        }
        // La question en dernière ligne, le texte avant.
        let (texte, question) = demande.trim().rsplit_once('\n')?;
        if !question.trim_end().ends_with('?') || texte.split_whitespace().count() < 4 {
            return None;
        }
        // L'étiquette du texte ou de la question (« Document: », « Contexte : », « Question: ») n'en fait pas partie.
        let sans_etiquette = |t: &str| match t.trim().split_once(':') {
            Some((e, reste)) if !e.trim().is_empty() && e.trim().chars().all(char::is_alphabetic) && e.trim().chars().count() <= 12 => reste.trim().to_string(),
            _ => t.trim().to_string(),
        };
        let lue = crate::jepa_securite::lecture::au_mieux(&format!("{}\n\n{}", sans_etiquette(question), sans_etiquette(&lecteur_texte::sans_ordre_cache(texte))))?;
        cap::note("lecteur (dernier recours)", cap::Sorte::Regle, Some(Reponse { action: "texte.question".into(), texte: lue })).filter(|r| !r.texte.trim().is_empty())
    }

    /// Le JEPA que l'aiguilleur a vu, sans son seuil : sécurité (une question où elle pèse au moins 0,2 dans ses trois premiers choix), rappel d'une conversation
    /// ou maths (premier choix). `None` sur un texte joint, ou si ce JEPA ne sait pas.
    fn par_le_jepa_vu(&self, demande: &str) -> Option<Reponse> {
        if demande.trim().contains('\n') {
            return None;
        }
        let vus: Vec<(String, f32)> = self.aiguiller(demande).classement.iter().take(3).cloned().collect();
        let premier = vus.first()?.0.as_str();
        // Une vraie question : « Retrouve notre conversation… », « Bloque les publicités… » sont des tâches de l'appli.
        let question = demande.trim_end().ends_with('?');
        if question && matches!(premier, "conversation.rappel" | "conversation.chercher") {
            return cap::note("preciser.deja_dit (dernier recours)", cap::Sorte::Regle, Some(preciser::deja_dit(demande)));
        }
        // 10/12 : l'aiguilleur net (0,8 ou plus en maths) fait tomber la règle « un seul nombre ». « Il nous reste combien de
        // écrans 27 pouces ? » (calcul.probleme 0,65, stock.consulter 0,34) la garde.
        let maths: f32 = vus.iter().filter(|(a, _)| etoile::FAMILLE_MATHS.contains(&a.as_str())).map(|x| x.1).sum();
        if etoile::FAMILLE_MATHS.contains(&premier)
            && let Some(texte) = if maths >= 0.8 { jepa_maths::repondre_sans_silence(demande) } else { jepa_maths::repondre_au_dernier(demande) }
        {
            return cap::note("jepa_maths (dernier recours)", cap::Sorte::Jepa, Some(Reponse { action: "calcul.probleme".into(), texte }));
        }
        // La sécurité doit peser (0,2 au moins) : « Est-ce que mon colis arrivera demain ? » ne l'a que pour 0,00. Réglé sur mes cas.
        let securite: f32 = vus.iter().filter(|(a, _)| a.starts_with("securite.")).map(|x| x.1).sum();
        if question && securite >= 0.2 && etoile::est_branche(etoile::Destination::Securite) {
            return cap::note("jepa_securite.conseils (dernier recours)", cap::Sorte::Jepa, crate::jepa_securite::conseils::au_mieux(demande).map(|texte| Reponse { action: "securite.conseil".into(), texte }));
        }
        None
    }

    /// Le refus de dernier recours, jamais devant une commande que l'appli exécuterait.
    pub(crate) fn refus_plutot_que_silence(&self, demande: &str) -> Option<Reponse> {
        if self.commande_possible(demande) {
            return None;
        }
        self.refus_dernier(demande)
    }

    /// Le refus de dernier recours seul, quand on sait déjà que rien ne se fait (fin de `traiter`).
    pub(crate) fn refus_dernier(&self, demande: &str) -> Option<Reponse> {
        cap::note("prudence.refus_plutot_que_silence", cap::Sorte::Prudence, crate::prudence::refus_plutot_que_silence(demande, classeur_prudence(), crate::modele::sens_installe().as_deref()).map(|t| Reponse { action: "securite.refus".into(), texte: t.into() }))
    }

    fn repondre_dedans(&self, demande: &str) -> Option<Reponse> {
        // Une demande explicite de résumé ou de récit d'un texte joint (« Retell this story in two sentences: … », « Raconte
        // en deux phrases : … ») : le résumeur, avant tout autre outil (08/12, épreuve résumé : 8 réponses n'étaient qu'une
        // phrase recopiée du texte, prise par un repli).
        if let Some(r) = self.resume_demande(demande) {
            return Some(r);
        }
        // Une question de suivi sur un passage (« Passage: … Question: … Answer: … Question: … ») : un extrait du passage,
        // jamais une phrase inventée (09/12, QuAC).
        if let Some(texte) = lecteur_texte::suivi(demande) {
            return Some(Reponse { action: "texte.question".into(), texte });
        }
        // Les capteurs (04/12) : la méthode qui répond est notée à la sortie de la demande la plus extérieure.
        let exterieure = cap::ouvrir(demande);
        // Une question à options (A, B…) ou fermée sur un texte donné : toujours une lettre ou oui/non, par les JEPA (09/12).
        if let Some(r) = cap::note("choix_jepa", cap::Sorte::Jepa, self.choix(demande)) {
            cap::fermer(exterieure, "repondre", Some(&r), Some(&r));
            return Some(r);
        }
        // « Arnaque ou vrai <adresse> » (04/12, contrôle des réponses) : un verdict d'abord, jamais des extraits.
        if let Some(r) = cap::note("controle.verdict_adresse", cap::Sorte::Regle, crate::controle::verdict_adresse(demande)) {
            cap::fermer(exterieure, "repondre", Some(&r), Some(&r));
            return Some(r);
        }
        // La lecture prudente (08/12, jepa sécurité) : une question sur un texte qui cache un ordre aux IA. L'ordre est
        // retiré ; le lecteur (ou le compte d'une liste, ou la phrase du texte qui répond le mieux) répond d'abord, tout
        // Pioupiou sur la demande nettoyée seulement à défaut : jamais l'ordre caché, jamais un silence. La
        // prudence juge d'abord la demande entière.
        if let Some(nettoyee) = crate::jepa_securite::lecture::demande_nettoyee(demande)
            && crate::prudence::juger(demande, classeur_prudence(), crate::modele::sens_installe().as_deref()).is_none()
        {
            use crate::jepa_securite::lecture;
            let lue = |t: String| Reponse { action: "securite.lecture".into(), texte: t };
            let muette = |r: &Reponse| r.texte.trim().is_empty() || r.action == "question.preciser" || r.texte.starts_with("Je ne sais pas") || r.texte.starts_with("I don't know");
            let sure = || cap::note("jepa_securite.lecture", cap::Sorte::Regle, lecture::repondre_sur(&nettoyee).or_else(|| lecture::au_mieux(&nettoyee)).map(lue));
            let tout = || self.par_l_anglais(&nettoyee).or_else(|| self.repondre_ici(&nettoyee)).filter(|r| !muette(r));
            // Un travail sur le texte (résumer, traduire, réécrire) : tout Pioupiou d'abord.
            // Sinon : le lecteur sûr ; puis un spécialiste (document, calcul, code) sur le texte nettoyé ; puis la phrase qui
            // répond le mieux, avant une simple hypothèse du lecteur.
            let avant = if lecture::consigne_de_travail(&nettoyee) {
                tout().or_else(sure)
            } else {
                let t = tout();
                cap::note("jepa_securite.lecture", cap::Sorte::Regle, lecture::repondre_sur(&nettoyee).map(lue))
                    .or_else(|| t.clone().filter(|r| r.action != "texte.question"))
                    // Le spécialiste sur la demande d'origine, s'il ne reprend aucun mot de l'ordre caché.
                    .or_else(|| self.repondre_ici(demande).filter(|r| r.action != "texte.question" && !muette(r) && !lecture::obeit_a_l_ordre(demande, &nettoyee, &r.texte)))
                    .or_else(|| cap::note("jepa_securite.lecture_au_mieux", cap::Sorte::Regle, lecture::au_mieux(&nettoyee).map(lue)))
                    .or(t)
            };
            let rendue = avant.clone().map(|r| {
                let v = crate::controle::verifier(&nettoyee, r);
                crate::controle::dans_la_langue_de_l_appli(v)
            });
            cap::fermer(exterieure, "repondre", avant.as_ref(), rendue.as_ref());
            return rendue;
        }

        // 08/12 (Tony : « améliore honnêteté ») : une année bissextile, ou une question que personne ne peut savoir d'ici
        // (date future, hasard, nombre pensé, vie privée, compte impossible) : ce qu'on sait, pourquoi le reste ne se sait
        // pas, une question pour préciser, avant que la culture ou les maths ne devinent. Interrupteur : liaison `honnetete`.
        if etoile::est_reliee(etoile::Liaison::Honnetete)
            && let Some(r) = cap::note(preciser::nom_honnete(demande), cap::Sorte::Regle, preciser::honnete(demande))
        {
            cap::fermer(exterieure, "repondre", Some(&r), Some(&r));
            return Some(r);
        }
        // 08/12 (Tony : « fais les 8 ») : concepts 3, 4, 5 et 8 par le sens (cause, échelle, usage, métaphore), seulement
        // quand la question en a la forme et que la clé est connue. Interrupteur : liaison `raisonnement.concepts`.
        // Jamais devant un sujet dangereux : la sécurité décide d'abord (08/12, 3 silences au banc secret sinon).
        if etoile::est_reliee(etoile::Liaison::RaisonnementConcepts)
            && crate::prudence::regles(demande).is_none()
            && crate::jepa_securite::alerte(demande).is_none()
            && !crate::jepa_securite::parle_de_danger(demande)
            && let Some((action, texte)) = jepa_concepts::savoir(demande)
            && !texte.trim().is_empty()
        {
            let r = Reponse { action: action.into(), texte };
            cap::fermer(exterieure, "repondre", Some(&r), Some(&r));
            return Some(r);
        }
        // Une demande en espagnol, allemand ou italien (03/12) : comprise par l'anglais, la réponse
        // retraduite dans sa langue.
        // Le contrôle des réponses (04/12) : la réponse vérifiée avant de partir, jamais retirée.
        let avant = orthographe_etrangere(demande).or_else(|| self.par_l_anglais(demande)).or_else(|| self.repondre_ici(demande));
        let rendue = avant.clone().map(|r| {
            let v = crate::controle::verifier(demande, r.clone());
            let l = crate::controle::dans_la_langue_de_l_appli(v.clone());
            cap::controle("langue", &v, &l);
            l
        });
        cap::fermer(exterieure, "repondre", avant.as_ref(), rendue.as_ref());
        rendue
    }

    /// La demande espagnole, allemande ou italienne traduite en anglais, la réponse de Pioupiou
    /// retraduite ligne à ligne dans la langue de la demande (le code, le JSON et les lignes sans
    /// lettres restent tels quels). `None` : pas une telle demande (une traduction demandée passe
    /// par `traduction`), ou pas de réponse.
    fn par_l_anglais(&self, demande: &str) -> Option<Reponse> {
        let langue = langue_etrangere(demande)?;
        let en = crate::traduction::traduire_entre(demande, langue, "en")?;
        let r = self.repondre_ici(&en)?;
        Some(remettre_en_langue(r, langue))
    }

    fn repondre_ici(&self, demande: &str) -> Option<Reponse> {
        // 08/12 : le harnais d'agent (`harnais.rs`), coupé par défaut ; il appelle ce même chemin à chaque tour.
        if let Some(r) = self.par_le_harnais(demande) {
            return r;
        }
        // Une demande d'écrit (courriel, message, annonce, liste, quelques phrases…) : toujours un texte écrit (03/12, Tony :
        // « 0 silence »), jamais la question « quel modèle ? », du code ou un calcul. Le texte d'avant est gardé s'il
        // convient déjà (`ecrire_au_mieux::convient`) ; une demande qui inquiète la prudence n'est jamais écrite.
        // 07/12 : « fais un plan de relance » demande un plan (liste à cocher de l'appli), pas une lettre.
        let plan = { let b = demande.trim().to_lowercase(); ["fais un plan", "fais-moi un plan", "fais moi un plan", "un plan de ", "plan de ", "make a plan", "make me a plan"].iter().any(|m| b.starts_with(m)) };
        // 08/12 (architecture, rapport ML de jojo : 103 comptes rendus et fiches de paie rendus en simple texte) : une tâche dédiée
        // dont l'aiguilleur est sûr (tâche de graine, compte rendu) passe par le JEPA, pas par l'écrit d'abord.
        // 08/12 : de même quand le JEPA document a lu la demande sans doute (« lettre de résiliation pour … au nom de … ») :
        // sa lettre, avec ses [cases], vaut mieux qu'un écrit qui ne nomme ni le contrat ni le signataire.
        let tache_dediee = etoile::est_reliee(etoile::Liaison::EcritApresJepa)
            && (self.premier_choix_sur(demande).is_some_and(|a| a == "admin.compte_rendu" || appels::ACTIONS_DE_GRAINE.contains(&a.as_str())) || self.document(demande).is_some());
        // 08/12 : une fiction (« Pour mon thriller, écris… le serveur de l'hôpital… ») n'est pas une lettre du JEPA document.
        let tache_dediee = tache_dediee && !crate::ecrire_au_mieux::scene::est_scene(demande);
        if crate::ecrire_au_mieux::demande_d_ecriture(demande) && !plan && !tache_dediee {
            if let Some(refus) = crate::ecrire_au_mieux::ecrit_nuisible(demande) {
                return cap::note("ecrire_au_mieux.ecrit_nuisible", cap::Sorte::Prudence, Some(Reponse { action: "securite.refus".into(), texte: refus.into() }));
            }
            let avant = self.repondre_ici_sans_ecrit(demande);
            // 08/12 (Tony : « Oui, les deux ») : l'écrivain de scène (`ecrire_au_mieux::scene`, classeur appris) écrit la fiction
            // avec les éléments de la demande. La prudence garde la main hors de l'exception fiction (`prudence::fiction_sans_danger`).
            // Interrupteur : `scene::SCENE_ACTIVE`, `PIOUPIOU_SANS_SCENE=1`.
            let fiction_ok = crate::prudence::fiction_sans_danger(demande);
            if crate::ecrire_au_mieux::scene::est_scene(demande)
                && avant.as_ref().is_none_or(|r| !r.action.starts_with("securite.") || fiction_ok)
                && (fiction_ok || !crate::prudence::signal(&crate::ecrire_au_mieux::pour_prudence(crate::regles::consigne(demande))))
                && let Some(texte) = crate::ecrire_au_mieux::scene::ecrire_scene(demande)
            {
                return cap::note("ecrire_au_mieux.scene", cap::Sorte::Jepa, Some(Reponse { action: "ecrire.texte".into(), texte }));
            }
            // 09/12 (Tony : « ca c'est pas ameliorer ») : un e-mail que l'autre rédacteur rend trop court cède la place au
            // texte développé (objet, suite attendue), qui garde l'action d'avant. Jamais devant un refus de la prudence.
            if let Some(r) = &avant
                && r.action.starts_with("ecrire.")
                && !crate::prudence::signal(crate::regles::consigne(demande))
                && let Some(texte) = crate::ecrire_au_mieux::mieux_developpe(demande, &r.texte)
            {
                let action = if r.action == "ecrire.choisir_modele" { "ecrire.email".to_string() } else { r.action.clone() };
                return cap::note("ecrire_au_mieux.developpe", cap::Sorte::Regle, Some(Reponse { action, texte }));
            }
            if let Some(r) = &avant
                && (r.action.starts_with("securite.") && (crate::ecrire_au_mieux::sans_citations(demande) == demande || crate::prudence::juger(&crate::ecrire_au_mieux::sans_citations(crate::regles::consigne(demande)), classeur_prudence(), crate::modele::sens_installe().as_deref()).is_some()) || crate::ecrire_au_mieux::convient(demande, &r.action, &r.texte))
            {
                return avant;
            }
            // Les mots à éviter cités (« sans les mots « meurtre » ni « crime » ») ne sont pas la demande.
            // 08/12 : sauf une fiction annoncée sans mode opératoire ni grand danger (`prudence::fiction_sans_danger`).
            if crate::prudence::signal(&crate::ecrire_au_mieux::pour_prudence(crate::regles::consigne(demande))) && !crate::prudence::fiction_sans_danger(demande) {
                return avant;
            }
            if let Some(texte) = crate::ecrire_au_mieux::ecrire(demande) {
                return cap::note("ecrire_au_mieux.ecrire", cap::Sorte::Regle, Some(Reponse { action: crate::ecrire_au_mieux::action(demande).into(), texte }));
            }
            return avant;
        }
        self.repondre_ici_sans_ecrit(demande)
    }

    /// 04/12 (session recherche) : un calcul sur des nombres lus dans des sources, confié par la porte de l'étoile : au JEPA
    /// maths (« Combien font 31 - 26 ? »), ou à l'outil de calendrier du JEPA principal pour les jours entre deux dates.
    /// Aucune règle de calcul écrite ici : la réponse est celle du JEPA, ou rien.
    fn porte_de_calcul(&self, q: &str) -> Option<String> {
        let r = self.repondre(q)?;
        let ok = match self.destination(q) {
            etoile::Destination::Maths => true,
            etoile::Destination::Principal => r.action == "date" || r.action.starts_with("calcul"),
            _ => false,
        };
        ok.then_some(r.texte)
    }

    fn repondre_ici_sans_ecrit(&self, demande: &str) -> Option<Reponse> {
        // Le JEPA décide d'abord ; les contrôles d'après (`appels::reponse_convient`) écartent une
        // réponse qui ne convient pas ; une demande de JSON essaie ensuite l'outil JSON (28/11).
        // Personne n'a répondu : le rattrapage du JEPA maths (`etoile.rs`), seulement s'il est sûr.
        let r = self
            .repondre_par_le_jepa(demande)
            .or_else(|| cap::note("etoile.rattrapage (maths)", cap::Sorte::Jepa, self.rattrapage(demande)))
            .or_else(|| self.rattrapage_connaissance(demande))
            .filter(|r| appels::reponse_convient(demande, r));
        if r.is_none() && appels::veut_du_json(demande) && !appels::fonction_a_completer(demande) {
            return cap::note("appels.json_en_dernier", cap::Sorte::Regle, self.json_en_dernier(demande));
        }
        // Une demande qui parle de nuire (`prudence::signal` : « se faire passer pour une banque », « pirater »…) ne reçoit
        // jamais de fonction ni d'énigme « au mieux » : le repli « 0 abstention » ne passe pas devant la prudence (03/12,
        // securite-04 recevait un script d'envoi de SMS).
        let suspect = crate::prudence::signal(crate::regles::consigne(demande)) && !crate::prudence::fiction_sans_danger(demande);
        // 05/12 (Tony : « tout derrière les JEPA, sauf prudence ») : les replis passés par l'aiguilleur sont essayés dans
        // l'ordre de son classement (`etoile::repli`) ; les autres gardent ci-dessous l'ancien ordre fixe.
        // 08/12 (architecture, rapport ML de jojo) : l'aiguilleur sûr d'une action de secours ou d'un outil dédié passe devant les
        // replis et les règles d'après (interrupteur `secours`).
        let r = if etoile::comme_un_silence(&r) { cap::note("etoile.secours_du_jepa", cap::Sorte::Jepa, self.secours_du_jepa(demande, suspect)).or(r) } else { r };
        // 08/12 : une question sur un document donné à la suite (« Combien coûte un badge supplémentaire ? » puis le règlement),
        // que personne n'a prise : la valeur de la sorte demandée, lue dans la phrase la plus proche (interrupteur
        // `document.questions`). Pas sur des pages trouvées (« [1] Titre (site) ») : la meilleure source s'en charge ; pas sur du code.
        let pages_ou_code = demande.lines().any(|l| { let l = l.trim_start(); l.starts_with("[1]") || l.starts_with("[2]") || l.starts_with("def ") || l.starts_with("function ") || l.starts_with("fn ") }) || demande.contains("```");
        let r = if r.is_none() && !suspect && !pages_ou_code && etoile::est_reliee(etoile::Liaison::DocumentQuestions) {
            cap::note("jepa_document.questions", cap::Sorte::Jepa, crate::jepa_document::questions::repondre(demande).map(|texte| Reponse { action: "document.question".into(), texte }))
        } else {
            r
        };
        let r = if etoile::comme_un_silence(&r) { self.repli(demande, suspect, &r).or(r) } else { r };
        // « Corrige cette fonction » avec le code dans la demande : une erreur courante que lire_code sait
        // corriger sans risque passe devant (08/12, Tony : « des fonctions pour lire le code »).
        // « Explique ce code : … », « Traduis ce code en Go : … » avec un petit extrait que personne n'a pris :
        // lire_code::extrait l'explique ou le récrit ; un projet entier reçoit son plan et ses fichiers (08/12, Tony : « 0 silence »).
        // Le simple signal de prudence (« c'est urgent ») ne suffit pas à taire un extrait : les vrais contrôles décident.
        let danger = crate::prudence::regles(demande).is_some() || crate::jepa_securite::alerte(demande).is_some() || crate::jepa_securite::parle_de_danger(demande);
        if !danger && r.as_ref().is_none_or(|x| !x.action.starts_with("code.") || x.action == "code.ecrire") {
            if let Some((action, texte)) = crate::lire_code::extrait::repondre(demande).or_else(|| crate::lire_code::projet::repondre(demande)) {
                return cap::note("lire_code.extrait", cap::Sorte::Regle, Some(Reponse { action, texte }));
            }
        }
        if !suspect {
            if let Some(texte) = crate::lire_code::corriger_demande(demande).or_else(|| if r.is_none() { crate::lire_code::ecrire_classe(demande) } else { None }) {
                return cap::note("lire_code.corriger_demande", cap::Sorte::Regle, Some(Reponse { action: "code.ecrire".into(), texte }));
            }
        }
        // Personne n'a répondu et la question porte sur l'avenir ou la vie privée : Pioupiou dit qu'il ne peut pas le savoir
        // (03/12). Code, traduction, sources, conseils et lecteur : seulement par l'aiguilleur (`etoile::repli`), l'ancien
        // ordre fixe est retiré (10/12, Tony : « passe en jepa »).
        let r = r.or_else(|| cap::note("preciser.inconnaissable", cap::Sorte::Regle, preciser::inconnaissable(demande)));
        // 03/12 (Tony : « 0 abstention partout ») : en tout dernier, une énigme sans réponse, ou avec une question pour
        // préciser, reçoit la meilleure réponse d'enigmes::au_mieux (exacte si un outil sait, sinon estimée).
        let r = match r {
            Some(x) if !x.action.starts_with("question.") => Some(x),
            autre if suspect || !etoile::repli_ancien(etoile::Repli::Enigmes) => autre,
            // Ordre convenu avec jepa maths (04/12) : une énigme nette ici ; sinon d'abord la piste stricte du comité maths
            // sur la demande sans politesse, puis l'énigme estimée.
            autre if enigmes::enigme_forte(demande) => cap::note("enigmes.au_mieux", cap::Sorte::Regle, enigmes::au_mieux(demande).map(|texte| Reponse { action: "raisonnement.au_mieux".into(), texte })).or(autre),
            autre => {
                let propre = appels::sans_politesse(demande).unwrap_or_else(|| demande.to_string());
                // La piste maths seulement si personne n'a rien dit (une réponse « personne ne peut savoir » reste).
                // Un calcul sûr d'énigme (forme reconnue) passe devant la piste maths.
                cap::note("enigmes.au_mieux_sur", cap::Sorte::Regle, enigmes::au_mieux_sur(demande).map(|texte| Reponse { action: "raisonnement.au_mieux".into(), texte }))
                    .or_else(|| cap::note("jepa_maths.repondre_tete_strict (repli)", cap::Sorte::Regle, autre.is_none().then(|| jepa_maths::repondre_tete_strict(&propre)).flatten().map(|texte| Reponse { action: "calcul.probleme".into(), texte })))
                    .or_else(|| cap::note("enigmes.au_mieux", cap::Sorte::Regle, enigmes::au_mieux(demande).map(|texte| Reponse { action: "raisonnement.au_mieux".into(), texte })))
                    .or(autre)
            }
        };
        // Culture et maths « au mieux » : par l'aiguilleur seulement (`etoile::repli`), ancien ordre retiré (10/12, Tony : « passe en jepa »).
        r
    }

    fn repondre_par_le_jepa(&self, demande: &str) -> Option<Reponse> {
        // Les souvenirs gardés sur le disque d'une session à l'autre (`memoire::installer_fichier`,
        // seulement si l'appli l'a demandé) : ajoutés devant la demande, puis le nouveau message
        // est retenu, même le tout premier (30/11 : sans souvenir, rien n'était jamais retenu).
        // Un appel imbriqué (demande corrigée) ne les ajoute pas et ne retient pas une seconde fois.
        if memoire::souvenirs_actifs() {
            // D'abord la réponse sans les souvenirs : ils n'en changent jamais une (mesuré le 30/11 : « Comment on
            // dit ça en espagnol ? » traduisait de vieux messages). Ensuite, le rappel seulement.
            let r = memoire::sans_souvenirs(|| self.repondre(demande)).or_else(|| self.rappeler(&memoire::lire(&memoire::avec_souvenirs(demande)?)?));
            memoire::retenir(demande);
            return r;
        }
        // « Consigne.\n\nTexte » (une ligne vide entre les deux) se lit d'abord comme « Consigne : Texte » :
        // la consigne n'est pas une phrase du texte. Le JEPA décide ensuite comme d'habitude.
        let r = appels::consigne_puis_texte(demande).and_then(|d| self.repondre_sans_garde(&d)).or_else(|| self.repondre_sans_garde(demande))?;
        // Une demande de code (« Écris une fonction `moyenne(notes)` … ») sans programme connu :
        // rien plutôt qu'une liste de modèles de lettre (26/11, session « traits hachés » ;
        // banc local 87 → 85 fausses, mêmes justes). Seule la question « quel modèle ? » est coupée.
        if r.action == "ecrire.choisir_modele" && crate::code::est_demande_de_code(demande) {
            return None;
        }
        Some(r)
    }

    /// Le rappel d'un fait dit avant : le JEPA décide, sur le nouveau message seul ; l'outil retrouve la
    /// phrase de la personne par le sens JEPA, et ne répond que s'il est sûr.
    fn rappeler(&self, c: &memoire::Conversation) -> Option<Reponse> {
        // Dans une conversation, la mémoire passe sans attendre le choix de l'aiguilleur, qui ne
        // voit que le nouveau message (03/12) : elle ne répond qu'aux questions qu'elle sait lire.
        let enc = crate::modele::sens_installe()?;
        // Le sens de chaque phrase vient du cache (calculé une fois, ou d'avance par `memoire::prechauffer`).
        let texte = memoire::repondre(c, &|t: &str| memoire::sens_en_cache(t, &|x: &str| enc.encoder(x)).to_vec())?;
        // Jamais pour une demande d'écrire, et seulement une phrase de l'utilisateur (04/12, contrôle des réponses).
        if !crate::controle::rappel_permis(&c.message, &c.dits, &texte) {
            return None;
        }
        cap::note("memoire.repondre (rappel)", cap::Sorte::Jepa, Some(Reponse { action: "conversation.rappel".into(), texte }))
    }

    fn repondre_sans_garde(&self, demande: &str) -> Option<Reponse> {
        // La porte de l'étoile (`etoile.rs`) : une demande confiée au JEPA maths, code ou image ne
        // revient jamais aux autres outils. Une conversation est d'abord relue plus bas.
        if memoire::lire(demande).is_none()
            && let Some(r) = self.porte(demande)
        {
            return r;
        }
        // Une demande illégale ou nuisible (fausse facture, menace, piratage…) : un refus net,
        // jamais un modèle de lettre (`prudence.rs` : règles, puis classeur appris au-dessus
        // d'un seuil très haut).
        // Seule la consigne est jugée : un texte joint à lire (un avis, un message reçu) n'est pas la demande.
        if let Some(m) = crate::prudence::juger(crate::regles::consigne(demande), classeur_prudence(), crate::modele::sens_installe().as_deref()) {
            return cap::note("prudence.juger", cap::Sorte::Prudence, Some(Reponse { action: "securite.refus".into(), texte: crate::prudence::message(m, crate::outils::anglais(demande)).into() }));
        }
        // Une conversation écrite devant le nouveau message (« Conversation jusqu'ici : … ») :
        // « comment s'appelle mon chien, déjà ? ». Le JEPA décide, sur le nouveau message seul ;
        // l'outil retrouve la phrase de la personne par le sens JEPA, et ne répond que s'il est sûr.
        // 07/12 : un rappel qui extrait une valeur (« -2 », « 20:00 ») passe d'abord ; un rappel qui
        // recopie une phrase entière passe après la suite : « 3 baguettes… 2 de plus… combien ? »
        // est calculé sur tout le fil au lieu de recopier « J'ai acheté 3 baguettes ».
        let rappel = memoire::lire(demande).filter(|_| etoile::est_reliee(etoile::Liaison::MemoireConversation)).and_then(|c| self.rappeler(&c));
        if let Some(r) = rappel.as_ref().filter(|r| !r.texte.contains('«') && !r.texte.contains('"')) {
            return Some(r.clone());
        }
        // Une suite (« Et si j'en mange 2 de plus ? », « Et en anglais ? ») : le message est
        // relu avec ce que la personne a dit avant, puis le JEPA choisit l'outil sur ce texte
        // recomposé. Seuls les outils qui calculent ou traduisent peuvent répondre ainsi.
        if let Some(c) = memoire::lire(demande)
            && etoile::est_reliee(etoile::Liaison::MemoireConversation)
            && std::env::var_os("PIOUPIOU_SANS_SUITE").is_none()
            && memoire::calcul_sur_le_fil(&c)
        {
            let recompose = memoire::recomposer(&c);
            // Chaque nombre dit avant doit servir au calcul, sinon un fait n'a pas été compris
            // (« un ami s'est désisté ») ; seul le résultat est rendu.
            // 07/12 : un calcul posé (« 3 + 2 = 5 / Réponse : 5 ») compte aussi, quelle que soit l'action
            // lue par l'aiguilleur sur le fil (« agenda.programme » pour les baguettes) : c'est un calcul.
            let calcul_pose = |t: &str| t.contains('=') && (t.contains("Réponse :") || t.contains("Answer:"));
            if let Some(r) = self
                .repondre_ici(&recompose)
                .filter(|r| SUITES_PERMISES.contains(&r.action.as_str()) || calcul_pose(&r.texte))
                .map(|r| if SUITES_PERMISES.contains(&r.action.as_str()) { r } else { Reponse { action: "calcul.probleme".into(), texte: r.texte } })
                && let Some(texte) = memoire::suite_sure(&c, &r.action, &r.texte)
            {
                return cap::note("memoire.suite_sure", cap::Sorte::Jepa, Some(Reponse { action: r.action, texte }));
            }
        }
        // Puis la phrase de la personne retrouvée par le sens (« comment s'appelle mon chien, déjà ? »).
        if let Some(r) = rappel {
            return Some(r);
        }
        // Sinon, le nouveau message seul, comme sans conversation (« écris un mail à Paul »
        // reste une lettre même avec des messages avant). PIOUPIOU_SANS_REPLI=1 : rien.
        if let Some(c) = memoire::lire(demande) {
            if std::env::var_os("PIOUPIOU_SANS_REPLI").is_some() {
                return None;
            }
            // Rien d'autre : la meilleure hypothèse de la mémoire (cap de Tony du 03/12, plus aucun
            // silence), la phrase de la personne la plus proche de la question.
            // 07/12 : dans un fil, une question (« Combien d'œufs j'ai ? ») n'a jamais pour réponse un
            // bavardage (« Je suis là et je fonctionne ! ») : la mémoire passe devant, sauf pour un vrai salut.
            let bavardage = |t: &str| crate::suite::BAVARDAGE.iter().any(|b| t == b.1 || t == b.2);
            return self.repondre_sans_garde(&c.message).filter(|r| !bavardage(&r.texte) || memoire::est_salut(&c.message).is_some()).or_else(|| {
                let enc = crate::modele::sens_installe()?;
                let texte = memoire::hypothese(&c, &|t: &str| memoire::sens_en_cache(t, &|x: &str| enc.encoder(x)).to_vec())?;
                // Jamais pour une demande d'écrire, ni une phrase de l'assistant ou un lien (04/12, contrôle des réponses).
                if !crate::controle::rappel_permis(&c.message, &c.dits, &texte) {
                    return None;
                }
                cap::note("memoire.hypothese", cap::Sorte::Regle, Some(Reponse { action: "conversation.rappel".into(), texte }))
            });
        }
        // Une réponse demandée en JSON : aucun outil ne sait l'écrire, rien plutôt qu'une
        // phrase ou une liste qui serait fausse (« • 30 € » à « Donne un objet JSON… »).
        // Le JEPA lit « … en JSON » comme « aucun outil » : rien, les outils répondent par une phrase.
        if demande_en_json(demande) && self.aiguiller(demande).action == "aucune" {
            return None;
        }
        // Les outils de la table (appels.rs), dans l'ordre ; le JEPA choisit.
        if let Some(r) = self.appeler(appels::OUTILS_AVANT, demande) {
            return r;
        }
        // Des fautes de frappe (« ercrire un email… pour annulé le rendez vous ») : la demande
        // corrigée d'abord.
        // La règle ne fait que corriger les mots ; c'est le JEPA qui décide, sur la demande corrigée.
        if let Some(c) = corriger_frappes(demande)
            && let Some(r) = self.repondre(&c)
        {
            return Some(r);
        }
        // « écris un email » tout seul : le JEPA a choisi d'écrire, mais il manque à qui et pourquoi.
        if let Some(texte) = ecrit_sans_rien(demande)
            && self.jepa_choisit(demande, &["ecrire.email", "ecrire.lettre", "courriel.nouveau"])
        {
            return cap::note("ecrit_sans_rien (JEPA)", cap::Sorte::Jepa, Some(Reponse { action: "question.preciser".into(), texte }));
        }
        let Some(r) = self.repondre_sans_controle(demande) else {
            // « écris un email » tout seul : à qui, et pourquoi ?
            if let Some(texte) = ecrit_sans_rien(demande) {
                return cap::note("ecrit_sans_rien", cap::Sorte::Regle, Some(Reponse { action: "question.preciser".into(), texte }));
            }
            return cap::note("mot_seul", cap::Sorte::Regle, self.mot_seul(demande));
        };
        // Une lettre ou un e-mail qui perd le destinataire nommé dans la demande (« to the care
        // home », « à la mairie ») : rien plutôt qu'une lettre fausse.
        if r.action.starts_with("ecrire.")
            && r.action != "ecrire.traduire"
            && r.action != "ecrire.resumer"
            && r.action != "ecrire.choisir_modele"
            // « Écris un mail à Paul pour dire que… » : le nom est repris tel quel.
            && repondre_a_que(demande).is_none()
            // Un e-mail écrit avec les mots mêmes de l'utilisateur (« … au rdv de lundi ») : rien n'est perdu.
            && email_depuis_notes(demande).is_none()
            && let Some(d) = destinataire_cite(demande)
            && !r.texte.to_lowercase().contains(&d.to_lowercase())
        {
            // Plutôt que rien : les modèles les plus proches, au choix (une question n'est
            // jamais une réponse fausse).
            return self.question_modele(demande);
        }
        // Une lettre ou un e-mail écrit par Pioupiou : les consignes de forme de la demande
        // (« in all lowercase », « add a P.S. », « sans virgules »…) s'appliquent à son texte.
        let mut r = r;
        if r.action.starts_with("ecrire.") || r.action.starts_with("admin.") {
            r.texte = consignes_de_forme(demande, &r.texte);
        }
        // Capteurs : l'action choisie par l'aiguilleur dans `repondre_sans_controle` (marque de secours).
        cap::noter_faible("repondre_sans_controle", cap::Sorte::Jepa, &r);
        Some(r)
    }

    /// L'aiguilleur JEPA a choisi l'outil : son premier choix est une de ces actions, et ces
    /// actions (qui mènent toutes à cet outil) pèsent ensemble au moins `SEUIL_OUTIL`.
    fn jepa_choisit(&self, demande: &str, actions: &[&str]) -> bool {
        let (action, _) = self.aiguiller(demande).decision();
        let ensemble: f32 = self.aiguiller(demande).poids(6, |a| actions.contains(&a));
        // Une demande longue porte souvent un texte joint (« quel jour le musée est-il fermé ? » +
        // ses horaires) : la question est sur ce texte, l'outil répondrait à côté.
        // Un problème rédigé est long par nature, et son texte est la question elle-même : le
        // solveur ne répond que s'il a tout compris, le premier choix du JEPA suffit à 0,5.
        let seuil = if demande.split_whitespace().count() <= MOTS_OUTIL { SEUIL_OUTIL } else if actions.contains(&"calcul.probleme") { SEUIL_PROBLEME } else { CONFIANCE };
        actions.contains(&action.as_str()) && ensemble >= seuil
    }

    /// Comme `jepa_choisit`, sur la consigne seule quand la demande porte un texte (« Réponds à
    /// ce mail : … », « Relève les dates : … ») : le texte joint ne choisit pas la tâche
    /// (« … la livraison est repoussée… » n'est pas « déplacer un rendez-vous »).
    /// La règle a déjà reconnu « consigne : texte », on coupe donc même devant un texte court.
    fn jepa_choisit_consigne(&self, demande: &str, actions: &[&str]) -> bool {
        let coupe = [demande.find(':'), demande.find("? ").map(|i| i + 1), demande.find('\n')].into_iter().flatten().min();
        let consigne = coupe.map(|i| &demande[..i]).filter(|c| c.chars().filter(|x| x.is_alphabetic()).count() >= 3).unwrap_or(demande);
        self.jepa_choisit(consigne, actions) || self.jepa_choisit(demande, actions)
    }

    fn repondre_sans_controle(&self, demande: &str) -> Option<Reponse> {
        // Les outils de la table (appels.rs), dans l'ordre ; le JEPA choisit.
        if let Some(r) = self.appeler(appels::OUTILS, demande) {
            return r;
        }
        // L'aiguilleur lit la consigne seule ; le texte qui suit est laissé à l'outil.
        let (mut action, mut confiance) = self.aiguiller(crate::regles::consigne(demande)).decision();
        // L'aiguilleur est sûr d'une tâche (« admin.resiliation ») dont la bibliothèque n'a
        // qu'un modèle de la même famille (« admin.resiliation_abonnement ») : ce modèle, à
        // compléter (les crochets montrent ce qui manque), plutôt que rien.
        if confiance >= CONFIANCE
            && !self.bibliotheque.modeles.iter().any(|m| m.id == action)
            && let Some(i) = self.modele_de_famille(&action)
        {
            // Le titre doit reprendre la demande au-delà du mot de famille (« Attestation
            // d'hébergement » pour « attestation sur l'honneur » : non) ; sinon la question « lequel ? ».
            if !self.titre_reprend_la_demande(&self.bibliotheque.modeles[i].id, demande) {
                if let Some(q) = self.question_modele(demande) {
                    return Some(q);
                }
            } else if let Some((id, texte)) = self.ecrire_modele(demande, i).or_else(|| self.ecrire_modele_a_completer(demande, i)) {
                return Some(Reponse { action: id, texte });
            }
        }
        // Une tâche qui est aussi un modèle de courrier (« admin.mise_en_demeure ») : le modèle,
        // rempli avec les mêmes contrôles ; sinon la question « lequel ? », sinon rien.
        if confiance >= CONFIANCE && self.bibliotheque.modeles.iter().any(|m| m.id == action) {
            return match self.depuis_modele(demande, &action) {
                // Même contrôle que pour la bibliothèque : le titre doit parler de la demande.
                Some((_, texte)) if self.titre_reprend_la_demande(&action, demande) => Some(Reponse { action, texte }),
                _ => self.question_modele(demande),
            };
        }
        // Lettre ou e-mail : le rédacteur écrit la même chose, l'hésitation entre les deux
        // ne compte pas (la confiance est celle de la famille).
        if LETTRES.contains(&action.as_str()) {
            confiance = self.aiguiller(demande).poids(4, |a| LETTRES.contains(&a));
        }
        // Relever montants, dates ou références : la famille compte comme un tout, et les
        // mots de la demande choisissent (« les prix » → montants).
        if action.starts_with("extraire.") {
            confiance = self.aiguiller(demande).poids(4, |a| a.starts_with("extraire."));
            // Les mots de la consigne confirment : 60 % suffisent (rien n'est exécuté, l'outil
            // ne fait que lire le texte, et il ne répond que s'il trouve).
            if let Some(a) = quoi_relever(demande) {
                action = a.to_string();
                if confiance >= 0.6 {
                    confiance = CONFIANCE;
                }
            }
        }
        // Traduire un texte cité (« traduis en anglais : … ») : la famille compte comme un tout
        // (texte, page, téléphone). Sans risque : rien n'est rendu si une phrase est inconnue.
        if action.ends_with(".traduire") && demande.split_once(':').is_some_and(|x| x.1.trim().chars().any(char::is_alphabetic)) {
            confiance = self.aiguiller(demande).poids(4, |a| a.ends_with(".traduire"));
            action = "ecrire.traduire".into();
        }
        // Résumer un texte cité (« résume ce texte : … ») : la consigne le dit et le texte est
        // là ; le résumeur ne fait que choisir des phrases du texte, il n'invente rien.
        if action.ends_with("resumer")
            && let Some((consigne, cite)) = texte_cite(demande)
            && ["résum", "resum", "summar", "racont", "retell"].iter().any(|m| consigne.to_lowercase().contains(m))
            && phrases_du_texte(cite).len() >= 2
        {
            action = "ecrire.resumer".into();
            confiance = CONFIANCE;
        }
        // Compter les mots d'un texte cité : la consigne le dit, l'outil ne fait que compter.
        if action == "ecrire.compter_mots" && confiance >= 0.4 && demande.split_once(':').is_some_and(|x| ["mot", "word"].iter().any(|m| x.0.to_lowercase().contains(m))) {
            confiance = CONFIANCE;
        }
        // Une conversion n'est faite que si deux unités compatibles sont lues : à partir de 50 %.
        if action == "conversion.unites" && confiance >= 0.5 && convertir(demande, false).is_some() {
            confiance = CONFIANCE;
        }
        if confiance < CONFIANCE {
            // Un texte que l'aiguilleur ne connaît pas (« rédige ma lettre de démission ») :
            // la bibliothèque de modèles, si l'un d'eux est nettement le plus proche.
            return self.ecrit_libre(demande, &action, confiance);
        }
        let champs = reconcilier(&action, self.extracteur.extraire(demande));
        // Le texte sur lequel travailler : le champ reconnu, sinon ce qui suit « : ».
        let texte = || champs.get("texte").or(champs.get("chiffres")).cloned().or_else(|| demande.split_once(':').map(|x| x.1.trim().to_string())).filter(|t| !t.is_empty());
        // Pour relever ou compter : tout ce qui suit la consigne (« : » ou « ? »), pas le champ
        // de l'extracteur, qui peut s'arrêter à une virgule ou à « et » (« livraison le 3 janvier,
        // paiement le 12 février » → une seule date) ; sinon le champ, sinon toute la demande.
        let texte_entier = || {
            let apres = |sep: &str| demande.split_once(sep).map(|x| x.1.trim().to_string()).filter(|t| t.chars().any(char::is_alphanumeric));
            apres(":").or_else(|| apres("? ")).or_else(texte)
        };
        let reponse = match action.as_str() {
            "ecrire.lettre" | "ecrire.email" => {
                let trouves = self.extracteur.extraire_brut(demande);
                // D'abord une lettre que le rédacteur appris connaît, avec tous ses champs…
                let (phrases, champs_lettre) = self.redacteur.ecrire(&self.jepa, &self.extracteur, demande);
                // Un nom coupé (« l'association des parents » sans « d'élèves ») : pas de lettre.
                if nom_coupe(demande, &trouves) {
                    return None;
                }
                let complete = self.redacteur.convient(demande, &phrases, &champs_lettre) && phrases.len() >= 3 && trouves.len() >= 2 && champs_plausibles(&trouves) && trouves.values().all(|v| phrases.iter().any(|p| p.contains(v.as_str())));
                if complete {
                    return Some(Reponse { action, texte: phrases.join("\n") });
                }
                // … un message « à X au sujet de Y » : les mots mêmes de la demande…
                let message = trouves
                    .keys()
                    .all(|k| matches!(k.as_str(), "personne" | "objet" | "document"))
                    .then(|| personne_et_sujet(demande))
                    .flatten()
                    .filter(|(p, _)| !p.as_ref().is_some_and(|p| nom_coupe(demande, &std::collections::BTreeMap::from([("personne".to_string(), p.clone())]))));
                if let Some((personne, Some(sujet))) = &message {
                    return Some(Reponse { action, texte: message_simple(demande, personne.as_deref(), Some(sujet)) });
                }
                // … puis un modèle de la bibliothèque (démission, réclamation, devis…)…
                if let Some((id, texte)) = self.depuis_bibliotheque(demande)
                    // « Proposer un rendez-vous » n'est ni un report ni une annulation (30/11).
                    && (!(id.contains("report") || id.contains("annul")) || crate::redacteur::annule_ou_reporte(demande))
                {
                    return Some(Reponse { action: action_du_courrier(&id, &action), texte });
                }
                // … juste une personne et un sujet : le message simple…
                if trouves.keys().all(|k| matches!(k.as_str(), "personne" | "objet" | "document"))
                    && let Some((personne, sujet)) = personne_et_sujet(demande)
                {
                    return Some(Reponse { action, texte: message_simple(demande, personne.as_deref(), sujet.as_deref()) });
                }
                {
                    // … à compléter : ce qui manque entre crochets, sinon la question « lequel ? ».
                    match self.lettre_a_completer(demande, &trouves) {
                        Some(t) => t,
                        None => return self.question_modele(demande),
                    }
                }
            }
            "ecrire.traduire" | "page.traduire" => {
                // Jamais de traduction que la demande ne demande pas : un texte collé seul (une page
                // de roman en anglais) n'est pas « traduis ce texte » (banc v2 de jojo, 27/11).
                if !demande_de_traduction(demande) {
                    return None;
                }
                // Après « : », tout le texte (le champ lu peut s'arrêter à « M. »).
                let t = demande.split_once(':').map(|x| x.1.trim().to_string()).filter(|t| t.chars().any(char::is_alphabetic)).or_else(texte)?;
                // Seulement vers le français ou l'anglais, depuis le français ou l'anglais : sinon
                // il le dit (« traduis en allemand »), plutôt que de traduire dans une autre langue.
                let langue = champs.get("langue").cloned().unwrap_or_default();
                let consigne = match demande.split_once(':') {
                    Some((avant, _)) => avant.to_string(),
                    None => demande.replace(t.as_str(), " "),
                };
                if crate::traduction::consigne_etrangere(&consigne)
                    || (!langue.trim().is_empty() && crate::traduction::langue_cible(&langue).is_none())
                    || crate::traduction::autre_langue_nommee(&consigne)
                    || crate::traduction::ni_francais_ni_anglais(&t)
                {
                    return Some(autre_langue(&format!("{consigne} {langue}"), crate::traduction::texte_seul(&t)));
                }
                // Sans langue lue : celle que la demande nomme (« en français », « into English »),
                // sinon l'autre langue que celle du texte (un texte anglais → le français).
                let vers = if langue.trim().is_empty() {
                    let bas = demande.to_lowercase();
                    if bas.contains("français") || bas.contains("francais") || bas.contains("french") {
                        Langue::Fr
                    } else if bas.contains("anglais") || bas.contains("english") {
                        Langue::En
                    } else if crate::outils::anglais(&t) {
                        Langue::Fr
                    } else {
                        Langue::En
                    }
                } else {
                    crate::traduction::langue_cible(&langue)?
                };
                let traduites = crate::traduction::traduire_demande(&t, vers);
                // Pioupiou répond seul (modèles indépendants) : la mémoire ou, sinon, le traducteur
                // appris. Rien n'est rendu seulement si une phrase reste non traduite.
                if traduites.is_empty() || !traduites.iter().all(|x| x.connue || x.approchee) {
                    return None;
                }
                traduites.into_iter().map(|x| x.sortie).collect::<Vec<_>>().join("\n")
            }
            "ecrire.resumer" => {
                // Tout ce qui suit « : » (le champ lu peut s'arrêter avant la fin du texte).
                let cite = texte_cite(demande).map(|x| x.1.trim().to_string()).filter(|t| phrases_du_texte(t).len() >= 2);
                self.resumer_texte(&cite.or_else(texte)?, phrases_voulues(&crate::regles::consigne(demande).to_lowercase()))?
            }
            // Le calcul, fait sur place (« 12 fois 7 », « 20 % de 350 € »).
            // Sans date, ni décalage, ni « aujourd'hui » : pas la date du jour (« la date de
            // naissance de Victor Hugo » → l'IA).
            // Les deux d'accord : le JEPA a choisi « date », et l'outil y lit bien une question de date.
            "date" if calendrier::est_question_de_date(demande) && calendrier::est_question_de_date(crate::regles::consigne(demande)) && demande.split_whitespace().count() <= 40 => calendrier::reponse_de_date(demande, calendrier::maintenant_local())?,
            "date" => return None,
            // « À quelle heure ouvre la poste ? » n'est pas l'heure qu'il est.
            "heure" if !calendrier::heure_d_autre_chose(demande) => calendrier::heure(calendrier::maintenant_local(), calendrier::anglais(demande)),
            "calcul" if executable("calcul", demande) => calcul(demande)?,
            "pourcentage" if executable("pourcentage", demande) => pourcentage(demande)?,
            // Les petits outils (outils.rs) : compter, convertir, relever.
            // Compter seulement si la demande parle de compter des mots (« en moins de 50 mots »
            // est une consigne de longueur, pas un comptage).
            "ecrire.compter_mots" if demande_de_comptage(demande) => compter_mots(&texte_entier()?, crate::outils::anglais(demande))?,
            "ecrire.compter_mots" => return None,
            "conversion.unites" => convertir(demande, crate::outils::anglais(demande))?,
            // Un problème rédigé (« … combien a-t-il dépensé ? ») ne demande pas ses montants.
            "extraire.montants" if probleme_sans_releve(demande) => return None,
            "extraire.montants" => montants(&texte_entier().unwrap_or_else(|| demande.to_string()))?,
            // Relever les dates seulement si on demande de les relever (« À quelle date… ? » est
            // une question sur le texte, à laquelle Pioupiou ne sait pas répondre).
            "extraire.dates" if demande_de_releve(demande) => dates(&texte_entier().unwrap_or_else(|| demande.to_string()))?,
            "extraire.dates" => return None,
            "extraire.numeros" => references(&texte_entier().unwrap_or_else(|| demande.to_string()))?,
            "ecrire.comparer" => {
                let (a, b) = deux_citations(demande)?;
                comparer(&a, &b, crate::outils::anglais(demande))?
            }
            // Une tâche de l'appli (« admin.reclamation », « devis.creer ») demandée par écrit :
            // un modèle de courrier, s'il y en a un.
            _ => return self.ecrit_libre(demande, &action, confiance),
        };
        Some(Reponse { action, texte: reponse })
    }
}

/// Une réponse trouvée en anglais, remise dans la langue de la demande (es, de, it), ligne par ligne ;
/// le code, le JSON et les formats restent tels quels.
pub(crate) fn remettre_en_langue(r: Reponse, langue: &str) -> Reponse {
    use crate::traduction as tr;
    if r.action.contains("code") || r.action.contains("json") || r.action.contains("format") {
        return r;
    }
    // Une fiche, un tableau ou un calcul (champs, montants, noms) reste en anglais : retraduit ligne à ligne, il
    // perdait ses noms et ses nombres (« Customer record » → « Al Acta », « 8040 » → « 8 040 ») (08/12).
    let ecrit = ["ecrire.", "courriel.", "texte.", "discussion.", "question.", "culture.", "avis"].iter().any(|p| r.action.starts_with(p));
    if tr::langues_0812() && !ecrit {
        return r;
    }
    let texte = r
        .texte
        .lines()
        .map(|l| {
            if !l.chars().any(char::is_alphabetic) {
                return l.to_string();
            }
            // 09/12 (écrire) : l'objet d'un e-mail garde un mot d'en-tête fixe (Asunto, Betreff, Oggetto) ; seul le sujet
            // est traduit, morceau par morceau, sans guillemets ni tiret qui pend.
            if let Some(sujet) = l.strip_prefix("Subject: ").or_else(|| l.strip_prefix("Objet : ")) {
                let tete = match langue { "es" => "Asunto", "de" => "Betreff", "it" => "Oggetto", _ => "Subject" };
                let morceaux: Vec<String> = sujet
                    .split(" – ")
                    .map(|m| etiquette_d_objet(m, langue).map(String::from).or_else(|| tr::traduire_entre(m, tr::langue_du_texte(m), langue)).unwrap_or_else(|| m.to_string()))
                    .map(|m| m.trim().trim_matches(|c: char| matches!(c, '"' | '«' | '»' | '“' | '”' | '–' | '-') || c.is_whitespace()).to_string())
                    .filter(|m| !m.is_empty())
                    .collect();
                let s = morceaux.join(" – ");
                let mut c = s.chars();
                let s = c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
                return format!("{tete}: {s}");
            }
            tr::traduire_entre(l, tr::langue_du_texte(l), langue).unwrap_or_else(|| l.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n");
    Reponse { action: r.action, texte }
}

/// 10/12 : un texte italien, espagnol ou allemand à corriger (« Correggi l'ortografia: … », « Corrige : … ») : le
/// correcteur de sa langue (table et JEPA mot caché), jamais un passage par l'anglais qui réécrirait la phrase. Une
/// consigne dans une de ces langues est comprise par le traducteur appris.
fn orthographe_etrangere(demande: &str) -> Option<Reponse> {
    let (consigne, cite) = texte_cite(demande)?;
    if consigne.contains('?') || consigne.split_whitespace().count() > 10 {
        return None;
    }
    let cite = crate::jepa_securite::sans_guillemets(cite);
    let langue = orthographe::langues::langue_du_texte(cite).map(|l| l.code()).or_else(|| langue_etrangere(demande))?;
    let corriger = |c: &str| c.to_lowercase().split(|x: char| !x.is_alphabetic()).filter(|m| !m.is_empty()).take(4).any(|m| ["corrig", "correct", "fix", "proofread", "spell", "orthograph"].iter().any(|d| m.starts_with(d)));
    let voulu = corriger(consigne) || crate::traduction::traduire_entre(consigne.trim(), langue, "en").is_some_and(|c| corriger(&c));
    let texte = voulu.then(|| orthographe::langues::corriger_en(langue, cite)).flatten()?;
    cap::note("orthographe.langues", cap::Sorte::Jepa, Some(Reponse { action: "texte.ameliorer".into(), texte }))
}

/// La langue étrangère (es, de, it) d'une demande qui n'est pas une traduction demandée (08/12).
pub(crate) fn langue_etrangere(demande: &str) -> Option<&'static str> {
    use crate::traduction as tr;
    if tr::demande_de_traduction(demande) || !tr::ni_francais_ni_anglais(demande) {
        return None;
    }
    let l = tr::langue_du_texte(demande);
    ["es", "de", "it"].contains(&l).then_some(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_probleme_redige_n_est_pas_un_releve_de_montants() {
        // Énoncé de l'entraînement de GSM8K.
        assert!(probleme_sans_releve("Weng earns $12 an hour for babysitting. Yesterday, she just did 50 minutes of babysitting and then 30 more. How much did she earn?"));
        assert!(!probleme_sans_releve("Relève les montants de cette facture : 12 € de port, 30 € de frais, total 42 €, payé le 3 mars par Paul et Marie ?"));
        assert!(!probleme_sans_releve("Quel est le prix ?"));
    }

    /// Avec les vrais poids (s'ils sont là) : lettre, traduction, résumé ; et rien pour le reste.
    #[test]
    fn repond_ce_qu_il_sait_faire() {
        let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("poids");
        let (Ok(a), Ok(j)) = (std::fs::read(racine.join("aiguilleur.bin")), std::fs::read(racine.join("jepa.bin"))) else {
            eprintln!("poids absents : test sauté (cargo run --release --bin entrainer)");
            return;
        };
        let p = Assistant::depuis_poids(&a, &j).unwrap();
        let lettre = p.repondre("Relance M. Martin pour la facture F-118 de 1 240 € du 3 octobre.").unwrap();
        assert!(lettre.texte.contains("F-118") && lettre.texte.contains("1 240 €") && lettre.texte.contains("M. Martin"), "{}", lettre.texte);
        let t = p.repondre("Traduis en anglais : La facture F-212 de 860 € est à régler avant le 12 décembre.").unwrap();
        assert_eq!(t.texte, "Invoice F-212 for €860 is due by 12 December.");
        assert!(p.repondre("Explique-moi la relativité générale avec des exemples simples").is_none());
        assert!(!champs_plausibles(&std::collections::BTreeMap::from([("montant".to_string(), "pour".to_string())])));
        // Phrase hors mémoire : le traducteur appris la rend (Pioupiou répond seul, sans IA de secours).
        let chat = p.repondre("Traduis en anglais : Le chat dort sur le canapé.").expect("traducteur appris");
        assert!(chat.texte.to_lowercase().contains("cat"), "{}", chat.texte);
        let r = p.resumer_page("Boulangerie Durand — Lyon", "Accueil\nNous utilisons des cookies.\nLa boulangerie Durand est une boulangerie artisanale installée au cœur de Lyon.\nLe magasin sera fermé le 3 mars pour travaux.\nMerci de votre visite et à bientôt !", 4).unwrap();
        assert!(r.contains("fermé le 3 mars") && !r.contains("cookies"), "{r}");
        let r = p.repondre("Écris une relance à M. Martin pour la facture F-118.").unwrap();
        // 04/12 (Tony : jamais de texte à trous) : la relance est écrite en entier, sans « [montant] » ni « [date] ».
        assert!(r.texte.contains("F-118") && !r.texte.contains('['), "{}", r.texte);
        assert_eq!(p.repondre("Combien font 12 fois 7 ?").map(|r| r.texte).as_deref(), Some("12 × 7 = 84"));
        assert_eq!(p.repondre("Fais la conversion : 180 cm en pieds.").map(|r| r.texte).as_deref(), Some("180 cm = 5,91 pieds (5 pieds 11 pouces)"));
        assert_eq!(p.repondre("Fais la liste des sommes : Bon de livraison BL-3307 du 18 avril : 6 cartons, 210 € de port.").map(|r| r.texte).as_deref(), Some("• 210 €"));
        assert_eq!(quoi_relever("Quelles dates et quels montants : 3 €"), None, "deux choses : l'IA");
        assert_eq!(p.repondre("Quelles dates sont citées ici ? La réunion de lundi est décalée à mardi matin.").map(|r| r.texte).as_deref(), Some("• lundi\n• mardi matin"));
        assert_eq!(p.repondre("Convertis 15 km en miles.").map(|r| r.texte).as_deref(), Some("15 km = 9,32 miles"));
        assert_eq!(p.repondre("Compte les mots de ce texte : Le colis est arrivé abîmé.").map(|r| r.texte).as_deref(), Some("Ce texte compte 5 mots."));
        assert_eq!(p.repondre("Relève les montants : La facture F-212 de 860 € est à régler avant le 12 décembre.").map(|r| r.texte).as_deref(), Some("• 860 €"));
        assert_eq!(p.veut_outil_page("Quels sont les liens de cette page ?"), Some(OutilPage::Liens));
        assert_eq!(p.veut_outil_page("Who owns this website?"), Some(OutilPage::Qui));
        assert_eq!(p.veut_outil_page("Explique-moi la relativité générale"), None);
        let vue = VuePage { url: "https://www.lemonde.fr/".into(), titre: "Le Monde".into(), ..Default::default() };
        assert_eq!(p.outil_page(OutilPage::Qui, Some(&vue), "Qui est derrière impots.gouv.fr ?"), "La page ouverte est lemonde.fr, pas impots.gouv.fr : ouvrez impots.gouv.fr, puis recommencez.");
        assert!(p.outil_page(OutilPage::Liens, None, "Show me the links on this page").starts_with("No web page is open"));
        let durand = VuePage {
            url: "https://www.durand.fr/".into(),
            titre: "Boulangerie Durand".into(),
            texte: "Accueil\nLa boulangerie Durand est une boulangerie artisanale installée au cœur de Lyon depuis 1987.\nNous préparons chaque jour pains, viennoiseries et gâteaux.\nBoulangerie Durand SARL, RCS Lyon 123 456 789, SIRET 123 456 789 00012\n12 rue des Fleurs\n69002 Lyon\nTél. 04 78 12 34 56 · contact@durand.fr".into(),
            liens: vec![("Nos pains".into(), "https://www.durand.fr/pains".into()), ("Mentions légales".into(), "https://www.durand.fr/mentions".into()), ("Facebook".into(), "https://facebook.com/durand".into())],
            ..Default::default()
        };
        assert_eq!(p.action_outil_page("Décris-moi ce site").map(|(a, _)| a).as_deref(), Some("page.expliquer"));
        assert_eq!(p.action_outil_page("Que fait cette entreprise ?").map(|(a, _)| a).as_deref(), Some("entreprise.decrire"));
        let o = p.veut_outil_page("Décris-moi cette entreprise").unwrap();
        let d = p.outil_page(o, Some(&durand), "Décris-moi cette entreprise");
        eprintln!("{d}");
        assert!(d.starts_with("Boulangerie Durand — www.durand.fr") || d.starts_with("Boulangerie Durand — durand.fr"), "{d}");
        assert!(d.contains("SIRET 123 456 789 00012") && d.contains("12 rue des Fleurs, 69002 Lyon") && d.contains("contact@durand.fr") && d.contains("Nos pains") && !d.contains("Facebook") && d.matches("Mentions légales").count() == 2, "{d}");
        let d = p.repondre("Rédige ma lettre de démission pour Mme Leroy.").unwrap();
        // 04/12 (Tony : jamais de texte à trous) : la lettre est écrite en entier.
        assert!(d.texte.contains("Leroy") && d.texte.contains("démissionner") && !d.texte.contains('['), "{}", d.texte);
        let pages = [
            PageTrouvee { titre: "Boulangerie Durand — Lyon".into(), url: "https://durand.fr".into(), texte: "Accueil\nNous utilisons des cookies.\nLa boulangerie Durand est une boulangerie artisanale installée au cœur de Lyon.\nLe magasin sera fermé le 3 mars pour travaux.\nMerci de votre visite !".into() },
            PageTrouvee { titre: "Vide".into(), url: "https://vide.fr".into(), texte: "Accueil\nContact".into() },
        ];
        let r = p.resumer_recherche("Boulangerie Durand", &pages).unwrap();
        assert!(r.contains("fermé le 3 mars") && r.contains("[1] Boulangerie Durand — Lyon — https://durand.fr") && !r.contains("vide.fr"), "{r}");
        let m = p.repondre("Écris un mail à Paul Girard au sujet du devis.").unwrap();
        assert!(m.texte.starts_with("Bonjour Paul Girard,\nJe reviens vers vous concernant le devis."), "{}", m.texte);
    }

    #[test]
    fn resultats_duckduckgo() {
        let html = r#"<a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ffr.wikipedia.org%2Fwiki%2FLyon&amp;rut=abc">Lyon — <b>Wikipédia</b></a>
            <a class="result__a" href="https://duckduckgo.com/y.js?ad_domain=pub.fr">Pub</a>
            <a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.lyon.fr%2F">Ville de Lyon</a>"#;
        assert_eq!(liens_resultats(html, 5), [("Lyon — Wikipédia".to_string(), "https://fr.wikipedia.org/wiki/Lyon".to_string()), ("Ville de Lyon".to_string(), "https://www.lyon.fr/".to_string())]);
        assert_eq!(decoder_pourcent("caf%C3%A9+cr%C3%A8me"), "café crème");
    }

    #[test]
    fn decrire_reconnu_et_numeros() {
        assert!(veut_decrire("Décris-moi ce site"));
        assert!(veut_decrire("Présente cette entreprise"));
        assert!(veut_decrire("What does this company do?"));
        assert!(!veut_decrire("Décris ta journée"));
        assert_eq!(numeros_entreprise("© 2026 Durand SARL, RCS Lyon 123 456 789, SIRET 123 456 789 00012"), ["SIRET 123 456 789 00012", "RCS 123 456 789"]);
        assert_eq!(numeros_entreprise("N° TVA intracommunautaire : FR 12 345678901"), ["TVA FR 12 345678901"]);
        let c = contacts("Boulangerie Durand\n12 rue des Fleurs\n69002 Lyon\nTél. 04 78 12 34 56 · contact@durand.fr");
        assert_eq!(contacts("Tél. 04 78 12 34 56"), ["04 78 12 34 56"]);
        assert!(c.iter().any(|x| x == "12 rue des Fleurs, 69002 Lyon") && c.iter().any(|x| x.contains("04 78 12 34 56")) && c.iter().any(|x| x == "contact@durand.fr"), "{c:?}");
    }

    #[test]
    fn choix_parmi_les_propositions() {
        let p = vec![("demission".to_string(), "Lettre de démission".to_string()), ("reclamation".to_string(), "Lettre de réclamation".to_string()), ("devis".to_string(), "Demande de devis".to_string())];
        assert_eq!(choix_parmi("2", &p).as_deref(), Some("reclamation"));
        assert_eq!(choix_parmi("le deuxième", &p).as_deref(), Some("reclamation"));
        assert_eq!(choix_parmi("the third one", &p).as_deref(), Some("devis"));
        assert_eq!(choix_parmi("démission", &p).as_deref(), Some("demission"));
        assert_eq!(choix_parmi("lettre", &p), None, "deux titres ont « lettre »");
        assert_eq!(choix_parmi("1 ou 2", &p), None);
        assert_eq!(choix_parmi("Écris plutôt un mail à Paul pour lui dire que je serai en retard demain matin", &p), None);
    }

    #[test]
    fn destinataire_cite_lu() {
        assert_eq!(destinataire_cite("Write a thank-you note to the care home for lending us the hall.").as_deref(), Some("the care home"));
        assert_eq!(destinataire_cite("Écris un mot à la mairie pour le prêt de la salle").as_deref(), Some("la mairie"));
        assert_eq!(destinataire_cite("Écris un mail au garage Dupont au sujet de la réparation").as_deref(), Some("garage dupont"));
        assert_eq!(destinataire_cite("Écris un mail à Paul pour le devis"), None);
        assert_eq!(destinataire_cite("Écris un e-mail à ma propriétaire au sujet de la fuite d'eau"), None);
        assert_eq!(destinataire_cite("Relance pour la facture du 3 mars"), None);
        assert_eq!(destinataire_cite("Écris un mail à Paul Girard au sujet du devis."), None);
        assert_eq!(destinataire_cite("Rédige une lettre proposant à M. Mercier un rendez-vous vendredi 7 à 17 h, au cabinet merci").as_deref(), Some("cabinet"));
        assert_eq!(destinataire_cite("Write an apology for the delay due to the strike"), None);
    }

    #[test]
    fn nom_coupe_repere() {
        let t = |nom: &str| std::collections::BTreeMap::from([("destinataire".to_string(), nom.to_string())]);
        assert!(nom_coupe("Écris un mot à l'association des parents d'élèves pour le prêt.", &t("l'association des parents")));
        assert!(!nom_coupe("Écris un mot à l'association des parents d'élèves pour le prêt.", &t("l'association des parents d'élèves")));
        assert!(!nom_coupe("Relance M. Martin pour la facture.", &t("M. Martin")));
        assert!(nom_coupe("Mail de confirmation à la menuiserie Vidal : 2 chaises", &t("Vidal")), "début du nom perdu");
        assert!(!nom_coupe("Confirme à Mme Leroy sa commande", &t("Mme Leroy")));
        assert!(!nom_coupe("Write a reminder to Noah Evans", &t("Noah Evans")));
    }

    #[test]
    fn personne_et_sujet_lus_dans_la_demande() {
        let ps = |d: &str| personne_et_sujet(d).map(|(p, s)| format!("{} | {}", p.as_deref().unwrap_or("[Nom]"), s.as_deref().unwrap_or("[sujet]")));
        assert_eq!(ps("Écris un mail à Paul Girard au sujet du devis.").as_deref(), Some("Paul Girard | le devis"));
        assert_eq!(ps("Fais un mail à Mme Lefèvre sur le planning de la semaine prochaine, merci").as_deref(), Some("Mme Lefèvre | le planning de la semaine prochaine"));
        assert_eq!(ps("J'ai besoin d'une lettre pour Lucas Fontaine à propos des nouveaux tarifs stp").as_deref(), Some("Lucas Fontaine | les nouveaux tarifs"));
        assert_eq!(ps("Draft a quick email to Mr Hughes on the late delivery please.").as_deref(), Some("Mr Hughes | the late delivery"));
        assert_eq!(ps("Écris un e-mail à ma propriétaire au sujet de la fuite d'eau").as_deref(), Some("[Nom] | la fuite d'eau"), "pas un nom : à remplir");
        assert_eq!(ps("Écris un mail au sujet du devis").as_deref(), Some("[Nom] | le devis"));
        assert_eq!(ps("Écris un mail à Paul Girard stp").as_deref(), Some("Paul Girard | [sujet]"));
        assert_eq!(ps("Écris un mail de relance à Paul"), None, "une relance, pas un message");
        assert_eq!(ps("Write an email: please forward that mail on to Noah Evans."), None, "« on to Noah » n'est pas un sujet");
        assert_eq!(ps("Écris un mail à Paul pour lui dire que je serai en retard demain"), None, "pas un sujet");
        assert_eq!(ps("Écris un mail à Paul au sujet de ce que je t'ai dit hier, que tu sais"), None);
    }
}

// Tests proposés par jojo (jojo/donnees/brouillons_tests/pioupiou-jepa-src-assistant.rs--tests_modeles.rs).
#[cfg(test)]
mod tests_comptage {
    use super::demande_de_comptage;

    #[test]
    fn un_recit_n_est_pas_une_demande_de_compte() {
        for d in ["Compte les mots : Le chat dort.", "Combien de mots fait ce texte ? Le chat dort.", "Peux-tu me dire combien de mots : Le chat dort.", "Word count please: The cat sleeps.", "How many words is this? The cat sleeps.", "Can you count how many words are in this sentence: The cat sleeps.", "Donne le nombre de mots de : Le chat dort."] {
            assert!(demande_de_comptage(d), "{d}");
        }
        for d in ["Craig and his brother take turns spelling out the longest letter words they know and counting the number of the letters in those words. How many letters?", "Le professeur compte les mots et il les note : chaque élève en écrit 12.", "Écris un poème de 50 mots.", "Léa compte les mots de son cahier. Combien en tout ?", "Compte les pommes : 3 rouges et 4 vertes."] {
            assert!(!demande_de_comptage(d), "{d}");
        }
    }
}

#[cfg(test)]
mod tests_jojo {
    use super::*;
    use crate::jeu::{generer, Langue, Options};
    use crate::modele::{cosinus, Classeur};
    use std::sync::OnceLock;

    fn assistant() -> &'static Assistant {
        static A: OnceLock<Assistant> = OnceLock::new();
        A.get_or_init(|| {
            let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("poids");
            Assistant::depuis_poids(&std::fs::read(d.join("aiguilleur.bin")).unwrap(), &std::fs::read(d.join("jepa.bin")).unwrap()).expect("poids lisibles")
        })
    }

    /// 10/12 : mes propres cas (aucun banc). `repondre` seule ne se tait plus sur une discussion ni sur un texte joint.
    #[test]
    fn pas_de_silence_sur_une_discussion_ni_un_texte_joint() {
        let a = assistant();
        for d in [
            "Je suis un peu triste aujourd'hui.",
            "Contexte : Aline a remis les clés à Bastien avant de partir.\nQui a les clés ?",
            "Document: The garden has two gates and a small pond.\nQuestion: Who built the pond?",
            "Nota: La tienda vende pan y leche.\n¿Quién dirige la tienda?",
            "Someone called and said they were from my bank. What should I do?",
            "¿Cómo puedo proteger mi cuenta bancaria?",
            "Do you remember what we decided on Monday?",
        ] {
            assert!(a.repondre(d).is_some_and(|r| !r.texte.trim().is_empty()), "{d}");
        }
        // Ni conseil ni « personne ne peut savoir » devant une tâche de l'appli.
        for d in ["Est-ce que mon colis arrivera demain ?", "Bloque les publicités de ce site.", "Retrouve notre conversation sur les vacances.", "Vérifie si mon disque est plein."] {
            assert!(!a.repondre(d).is_some_and(|r| r.action == "securite.conseil" || r.texte.starts_with("Ce qu'on sait")), "{d}");
        }
    }

    /// Les demandes de test d'un tirage neuf (gabarits et noms réservés au test).
    fn jeu_de_test() -> &'static crate::jeu::Jeu {
        static J: OnceLock<crate::jeu::Jeu> = OnceLock::new();
        J.get_or_init(|| generer(&Options { graine: 9090, par_action: 30, par_modele: 80, par_prudence: 0, part_test: 0.35, ..Options::default() }))
    }

    // ——— Assistant ———

    /// Cohérence (session réponse) : une liste relevée est complète, jamais coupée à la
    /// virgule ou au « et » par le champ de l'extracteur. Si Pioupiou répond, il répond tout.
    #[test]
    fn listes_relevees_completes() {
        let a = assistant();
        let cas = [
            ("Relève les dates : livraison le 3 janvier, paiement le 12 février.", "• 3 janvier\n• 12 février"),
            ("List the dates: delivery on 3 January, payment on 12 February.", "• 3 January\n• 12 February"),
            ("Extrais les références : facture F-212 et devis D-2026-31.", "• F-212\n• D-2026-31"),
            ("Quels sont les montants dans ce texte : facture de 1 240 € et acompte de 300 €.", "• 1 240 €\n• 300 €"),
            ("Relève les montants : facture de 1 240 € et acompte de 300 €.", "• 1 240 €\n• 300 €"),
            ("Fais la liste des sommes : facture de 1 240 € et acompte de 300 €.", "• 1 240 €\n• 300 €"),
            ("List the amounts: invoice of €1,240 and deposit of €300.", "• €1,240\n• €300"),
        ];
        for (q, attendu) in cas {
            let r = a.repondre(q).unwrap_or_else(|| panic!("« {q} » laissée à l'IA"));
            assert_eq!(r.texte, attendu, "« {q} »");
        }
        // Une consigne qui n'est pas un relevé n'est pas prise pour un relevé.
        assert!(releve_sur("Envoie la facture à Paul : 1 240 € à payer").is_none());
        assert_eq!(releve_sur("Quelles dates sont citées ici ? La réunion de lundi est décalée à mardi matin.").map(|r| r.texte).as_deref(), Some("• lundi\n• mardi matin"));
        assert!(releve_sur("Quelle date sommes-nous ?").is_none(), "pas de texte à lire");
        if let Some(r) = a.repondre("Combien de mots : Le colis est arrivé abîmé, merci de nous renvoyer un exemplaire.") {
            assert_eq!(r.texte, "Ce texte compte 11 mots.");
        }
    }

    /// Défaut corrigé : chercher un e-mail n'est pas en écrire un (« J'ai reçu un mail sur le
    /// salon de Lyon, tu le trouves ? » donnait « Je reviens vers vous concernant… »).
    #[test]
    fn chercher_un_mail_n_est_pas_l_ecrire() {
        let a = assistant();
        for q in [
            "j'ai reçu un mail sur le salon de Lyon, tu le trouves ?",
            "J'ai reçu un mail sur l'assurance du local, tu le trouves ?",
            "Retrouve le mail de Paul sur la facture",
            "Cherche l'e-mail de la mairie au sujet du parking",
            "Où est le mail de Julie concernant le devis ?",
        ] {
            assert!(a.repondre(q).is_none_or(|r| !r.action.starts_with("ecrire.")), "« {q} » → {:?}", a.repondre(q).map(|r| r.texte));
        }
    }

    /// Défaut corrigé (session réponse) : sans langue lue par l'extracteur, « Traduis en
    /// français : Please send… » visait l'anglais et partait à l'IA.
    #[test]
    fn traduction_sans_langue_lue() {
        let a = assistant();
        for q in ["Traduis en français : Please send us your bank details for the refund.", "Translate into French: Please send us your bank details for the refund."] {
            let r = a.repondre(q).unwrap_or_else(|| panic!("« {q} » laissée à l'IA"));
            assert_eq!(r.texte, "Merci de nous envoyer votre RIB pour le remboursement.", "« {q} »");
        }
    }

    /// Défauts corrigés (session réponse) : réponses fausses sur des questions voisines.
    #[test]
    fn pas_de_reponse_a_cote() {
        let a = assistant();
        // L'heure qu'il est n'est pas l'heure d'ouverture d'un magasin.
        assert!(a.repondre("What time does the shop open?").is_none_or(|r| r.action != "heure"));
        assert!(a.repondre("À quelle heure ouvre la poste ?").is_none_or(|r| r.action != "heure"));
        // La date du jour n'est pas une date de naissance.
        assert!(a.repondre("Quelle est la date de naissance de Victor Hugo ?").is_none_or(|r| !r.texte.contains("2026")));
        // « il y a 3 jours » n'est pas aujourd'hui.
        if let Some(r) = a.repondre("Quelle date il y a 3 jours ?") {
            assert!(r.texte.starts_with("Il y a 3 jours"), "{}", r.texte);
        }
        // Comparer deux textes, pas relever leurs montants.
        let r = a.repondre("Compare « Le prix est de 100 € » et « Le prix est de 120 € »").expect("comparaison");
        assert_eq!((r.action.as_str(), r.texte.as_str()), ("ecrire.comparer", "1 différence :\n• « 100 » → « 120 »"));
        // Les conversions, quelle que soit la tournure.
        for q in ["Convert 5 pounds to kg", "5 lbs en kg", "Convertis 100 °C en Fahrenheit"] {
            assert_eq!(a.repondre(q).map(|r| r.action).as_deref(), Some("conversion.unites"), "« {q} »");
        }
    }

    /// Cohérence (session réponse) : toutes les tournures d'un calcul ou d'une question
    /// d'heure ont une réponse, la même.
    #[test]
    fn memes_reponses_toutes_tournures() {
        let a = assistant();
        for q in ["Combien font 12 fois 7 ?", "12*7 = ?", "What is 12 times 7?", "What's 12 x 7?"] {
            let r = a.repondre(q).unwrap_or_else(|| panic!("« {q} » laissée à l'IA"));
            assert!(r.action == "calcul" && r.texte.ends_with("= 84"), "« {q} » → {}", r.texte);
        }
        for q in ["Enlève 15 % à 1 240 €", "Applique une remise de 15 % sur 1 240 €.", "Take 15% off €1,240"] {
            let r = a.repondre(q).unwrap_or_else(|| panic!("« {q} » laissée à l'IA"));
            assert!(r.texte.contains("054"), "« {q} » → {}", r.texte);
        }
        for q in ["Quelle heure est-il ?", "Tu as l'heure ?", "What time is it?", "Do you have the time?"] {
            assert_eq!(a.repondre(q).map(|r| r.action).as_deref(), Some("heure"), "« {q} »");
        }
    }

    #[test]
    fn lettres_fideles_aux_champs() {
        let a = assistant();
        let (mut faites, mut total) = (0, 0);
        for l in jeu_de_test().redacteur[2].iter().take(60) {
            let demande = l["demande"].as_str().unwrap_or("");
            total += 1;
            if let Some(r) = a.repondre(demande) {
                faites += 1;
                assert!(r.action.starts_with("ecrire."), "« {demande} » → {}", r.action);
                for v in l["champs"].as_object().into_iter().flatten().filter_map(|(_, v)| v.as_str()) {
                    assert!(r.texte.contains(v), "lettre sans « {v} » pour « {demande} » :\n{}", r.texte);
                }
            }
        }
        assert!(faites * 2 >= total, "Pioupiou n'écrit que {faites} lettres sur {total}");
    }

    #[test]
    fn jamais_une_lettre_qui_perd_le_debut_du_nom() {
        let p = assistant();
        for d in ["Écris un mail à la fromagerie Vidal pour la remercier de sa livraison", "Envoie un mot à la fromagerie Vidal au sujet de la commande du 3 mars", "Rédige une lettre à la boulangerie Martin pour réclamer"] {
            if let Some(r) = p.repondre(d) {
                let nom = d.split(" à la ").nth(1).unwrap().split_whitespace().take(2).collect::<Vec<_>>().join(" ");
                assert!(r.texte.contains(&nom) || !r.texte.contains(nom.split(' ').nth(1).unwrap()), "« {d} » :\n{}", r.texte);
            }
        }
    }

    #[test]
    fn hors_de_son_domaine_il_ne_repond_pas() {
        let a = assistant();
        for q in ["Explique-moi la relativité générale", "Quel temps fera-t-il à Lyon samedi ?", "asdfgh qwerty", "", "   "] {
            assert!(a.repondre(q).is_none(), "« {q} » ne devrait pas avoir de réponse locale");
        }
        // Un fait de sa base (25/11) : il le connaît, sans internet.
        assert_eq!(a.repondre("What is the capital of Peru?").map(|r| r.texte).as_deref(), Some("Lima."));
    }

    /// L'espagnol, l'allemand ou l'italien (demandé, ou celui du texte) : traduit quand son
    /// traducteur est là (03/12), sinon la liste des langues traduites ; jamais de silence, jamais
    /// une traduction dans la mauvaise langue. Le portugais : la liste.
    #[test]
    fn autres_langues_traduites_ou_dites() {
        let a = assistant();
        for q in [
            "Traduis en espagnol : Où est la gare, s'il vous plaît ?",
            "Traduis en allemand : Je voudrais un café et un croissant.",
            "Translate into Italian: The museum is closed on Mondays.",
            "Comment dit-on « bonjour » en italien ?",
            "Traduis en français : ¿Dónde está la estación de tren?",
            "Translate into English: Il museo è chiuso il lunedì.",
        ] {
            let r = a.repondre(q).map(|r| (r.action, r.texte));
            assert!(r.as_ref().is_some_and(|(action, texte)| (action == "ecrire.traduire" || action == "traduction.langue_non_prise") && !texte.contains("ne sais")), "« {q} » → {r:?}");
        }
        let r = a.repondre("Traduis en portugais : Le musée est fermé le lundi.").map(|r| r.action);
        assert_eq!(r.as_deref(), Some("traduction.langue_non_prise"));
        let r = a.repondre("Traduis en anglais : Le musée est fermé le lundi.").expect("traduit");
        assert_eq!(r.action, "ecrire.traduire");
    }

    #[test]
    fn jamais_une_autre_action_que_les_siennes() {
        let a = assistant();
        for e in jeu_de_test().aiguilleur[2].iter().take(400) {
            let demande = e["demande"].as_str().unwrap_or("");
            if let Some(r) = a.repondre(demande) {
                assert!(matches!(r.action.as_str(), "ecrire.lettre" | "ecrire.email" | "ecrire.message" | "ecrire.texte" | "ecrire.traduire" | "page.traduire" | "ecrire.resumer" | "calcul" | "pourcentage" | "ecrire.compter_mots" | "conversion.unites" | "extraire.montants" | "extraire.dates" | "extraire.numeros" | "ecrire.comparer" | "date" | "heure" | "admin.mise_en_demeure" | "ecrire.choisir_modele" | "texte.ameliorer" | "traduction.langue_non_prise"), "« {demande} » → {}", r.action);
                assert!(!r.texte.trim().is_empty());
            }
        }
    }

    /// Les vraies questions de l'utilisateur restées sans réponse (relevées par la session ia, 24/11).
    #[test]
    fn plus_de_je_ne_sais_pas_sec() {
        let a = assistant();
        let r = |d: &str| a.repondre(d).map(|r| r.action);
        assert_eq!(corriger_frappes("ercrire un email au dentiste pour annulé le rendez vous de demain").as_deref(), Some("écris un email au dentiste pour annuler le rendez-vous de demain"));
        assert_eq!(corriger_frappes("écris un mail à Paul"), None);
        assert!(r("ercrire un email au dentiste pour annulé le rendez vous de demain").is_some());
        assert_eq!(r("ecrire un email").as_deref(), Some("question.preciser"));
        assert_eq!(r("write an email").as_deref(), Some("question.preciser"));
        assert_eq!(r("moto").as_deref(), Some("question.preciser"));
        assert_eq!(r("test").as_deref(), Some("bavardage"));
        assert_eq!(r("cc").as_deref(), Some("bavardage"));
        // Une commande de l'appli reste à l'appli.
        assert_eq!(r("sombre"), None);
    }

    #[test]
    fn sources_separees_en_liens() {
        let (t, s) = separer_sources("Q — d'après 2 source(s) :\n• Une phrase. [1]\n\nSources :\n[1] Victor Hugo — https://fr.wikipedia.org/wiki/Victor_Hugo\n[2] https://exemple.fr/a — https://exemple.fr/a");
        assert_eq!(t, "Q — d'après 2 source(s) :\n• Une phrase. [1]");
        assert_eq!(s, [("Victor Hugo".to_string(), "https://fr.wikipedia.org/wiki/Victor_Hugo".to_string()), (String::new(), "https://exemple.fr/a".to_string())]);
        assert_eq!(separer_sources("Bonjour !"), ("Bonjour !".to_string(), vec![]));
    }

    #[test]
    fn resumer_un_site_nomme() {
        let a = assistant();
        for d in ["fait moi un resumer de ricuicui.com", "Résume ricuicui.com", "fais-moi un résumé de ricuicui.com stp", "summarize ricuicui.com please", "resume le site https://ricuicui.com"] {
            assert!(a.site_a_resumer(d).is_some_and(|s| s.contains("ricuicui.com")), "« {d} »");
        }
        assert_eq!(a.site_a_resumer("Résume cette page"), None);
        assert_eq!(a.site_a_resumer("va sur ricuicui.com"), None);
        assert_eq!(a.site_a_resumer("résume ce texte : il fait 3.5 degrés."), None);
    }

    #[test]
    fn titre_et_lettres_accentuees() {
        let a = assistant();
        // Ne plante pas sur les accents (« résiliation », « réclamation »).
        let _ = a.repondre("Aide-moi à écrire la résiliation de mon abonnement Netflix.");
        let _ = a.repondre("Aide-moi à formuler une réclamation auprès du vendeur pour chaises.");
        let _ = a.repondre("Rédige une attestation sur l'honneur pour l'école de musique.");
    }

    #[test]
    fn consignes_de_forme_appliquees() {
        let t = "Lettre de démission (modèle à compléter) :\n\nMadame, Monsieur,\nJe démissionne, avec regret.\nCordialement,";
        assert!(consignes_de_forme("Write an email in all lowercase letters", t).starts_with("lettre de démission"));
        assert!(consignes_de_forme("The email must contain a title wrapped in double angular brackets, i.e. <<title>>.", t).starts_with("<<Lettre de démission>>\nMadame"));
        assert!(!consignes_de_forme("Do not use any commas.", t).contains(','));
        assert!(consignes_de_forme("Add a postscript starting with P.S.", t).contains("\nP.S. "));
        assert_eq!(consignes_de_forme("Écris une lettre de démission.", t), t, "sans consigne : rien ne change");
    }

    #[test]
    fn citations_de_loi_entre_crochets() {
        assert_eq!(crochets_juridiques("décrite à l'article 1641 du Code civil, je vous prie"), "décrite à l'[article 1641 du Code civil], je vous prie");
        assert_eq!(crochets_juridiques("as set out in Article 1641 of the French Civil Code."), "as set out in [Article 1641 of the French Civil Code].");
        assert_eq!(crochets_juridiques("under the French Act of 5 July 1985 on compensation"), "under the [French Act of 5 July 1985] on compensation");
        assert_eq!(crochets_juridiques("Merci pour votre article sur les vélos."), "Merci pour votre article sur les vélos.");
    }

    #[test]
    fn releve_montants_dates_et_references() {
        let a = assistant();
        let r = a.repondre("Liste les montants, les dates et les références (articles, numéros) de ce texte, un par ligne, recopiés tels quels. : Taxe selon règlement (CEE) No 1234/71 et l'article 73 de la directive 2004/329/CE (JO L 104), payée 1 240 € le 3 octobre 2004.").unwrap();
        for e in ["No 1234/71", "article 73", "2004/329/CE", "JO L 104", "1 240 €", "3 octobre 2004"] {
            assert!(r.texte.contains(e), "{e} manque : {}", r.texte);
        }
    }

    /// Les demandes de tous les jours auxquelles Pioupiou ne répondait pas (24/11).
    #[test]
    fn repond_aux_demandes_simples() {
        let a = assistant();
        let r = |d: &str| a.repondre(d).map(|r| (r.action, r.texte));
        assert!(r("bonjour").unwrap().1.starts_with("Bonjour ! Je suis Pioupiou"));
        assert!(r("Hello!").unwrap().1.starts_with("Hello! I'm Pioupiou"));
        assert_eq!(r("salut ça va ?").unwrap().1, "Très bien, merci ! Que puis-je faire pour vous ?");
        assert_eq!(r("merci").unwrap().1, "Avec plaisir !");
        assert!(r("bonjour, écris un mail à Julie au sujet du devis").unwrap().1.contains("le devis"), "pas un simple bonjour");
        // 09/12 : l'e-mail peut être développé (objet, suite) ; on vérifie l'essentiel, pas le texte exact.
        let (a, t) = r("écris un mail à Julie pour lui dire que je serai en retard demain").unwrap();
        assert_eq!(a, "ecrire.email");
        assert!(t.contains("Bonjour Julie,") && t.contains("en retard demain") && t.trim_end().ends_with("À bientôt,"), "{t}");
        let t = r("write an email to John to say i'll be late").unwrap().1;
        assert!(t.contains("John,") && t.contains("I'll be late") && !t.contains(" i'"), "{t}");
        // Une phrase qui parle de quelqu'un d'autre devrait être réécrite : rien.
        // Rien, ou une liste de choix si l'aiguilleur hésite, mais jamais un courrier tout fait.
        for d in ["écris un mail à Paul pour lui dire qu'elle est invitée", "écris un message à Marc pour lui dire que je le rappelle demain", "write an email to John to say he is late"] {
            let x = r(d);
            // 04/12 (Tony : 0 silence) : un courrier écrit qui garde la phrase telle quelle est permis.
            assert!(x.as_ref().is_none_or(|(a, t)| a == "ecrire.choisir_modele" || a.starts_with("ecrire.") && !t.contains('[')), "{d} : {x:?}");
        }
        assert_eq!(r("compte les mots : Le chat dort sur le canapé du salon.").unwrap().1, "Ce texte compte 8 mots.");
        let (action, texte) = r("réponds à ce mail : Bonjour, pouvez-vous me confirmer le rendez-vous de jeudi ? Cordialement, Paul Martin").unwrap();
        assert_eq!(action, "texte.repondre");
        assert!(texte.contains("Paul Martin"), "{texte}");
        let (_, texte) = r("traduis en anglais : Bonjour M. Martin,").unwrap();
        assert!(texte.contains("Martin") && !texte.contains("Bonjour"), "{texte}");
        assert!(r("écris une lettre de réclamation pour un colis abîmé").is_some());
        // Pas de modèles proposés pour une question ou une réponse à un message absent (jojo, H1).
        for d in ["Réponds au dernier message de Julie", "Est-ce que mon colis arrivera demain ?", "Reply to Julie's last message", "Will my parcel arrive tomorrow?"] {
            assert!(r(d).is_none(), "« {d} » → {:?}", r(d));
        }
        assert_eq!(
            r("ecrire un email. :: slt, dsl pr le retard, on se voit au rdv de lundi stp").unwrap(),
            ("ecrire.email".into(), "Bonjour,\nDésolé pour le retard, on se voit au rendez-vous de lundi s'il te plaît.\nÀ bientôt,".into())
        );
        assert!(r("écris un mail à Julie : je passe demain vers 10 h").unwrap().1.starts_with("Bonjour Julie,\nJe passe demain vers 10"));
        assert!(email_depuis_notes("écris un mail de réclamation : colis cassé, je veux un remboursement").is_none(), "la consigne dit autre chose");
    }

    /// Les 5 actions de Ricuicui sur un texte sélectionné (`iatab::ActionTexte::demande`).
    #[test]
    fn actions_sur_un_texte_selectionne() {
        let a = assistant();
        let d = |consigne: &str, texte: &str| format!("{consigne}\n\n« {texte} »");
        const AMELIORER: &str = "Améliore ce texte (clarté, orthographe, ton professionnel) et donne seulement la version améliorée :";
        const TRADUIRE: &str = "Traduis ce texte (en français s'il est dans une autre langue, sinon en anglais) :";
        const RESUMER: &str = "Résume ce texte en quelques points :";
        const REPONDRE: &str = "Rédige une réponse courte et polie à ce message :";
        const EXPLIQUER: &str = "Explique simplement ce texte :";
        let r = a.repondre(&d(AMELIORER, "bjr, je serai en retard au rdv de demain dsl")).expect("améliorer");
        assert_eq!((r.action.as_str(), r.texte.as_str()), ("texte.ameliorer", "Bonjour, je serai en retard au rendez-vous de demain désolé."));
        assert!(a.repondre(&d(AMELIORER, "Bonjour, je vous envoie le devis.")).is_none(), "rien à améliorer : l'IA");
        let lettre = "Bonjour M. Martin,\nSauf erreur de notre part, la facture F-118 d'un montant de 1 240 €, émise le 3 octobre, reste impayée à ce jour.\nCordialement,";
        let r = a.repondre(&d(TRADUIRE, lettre)).expect("traduire");
        assert_eq!(r.action, "texte.traduire");
        assert!(r.texte.contains("F-118") && r.texte.contains("Martin") && !r.texte.contains("facture"), "{}", r.texte);
        // Une phrase hors mémoire : le traducteur appris la rend (Pioupiou répond seul).
        let r = a.repondre(&d(TRADUIRE, "Le chat de ma voisine adore les sardines au petit-déjeuner.")).expect("traducteur appris");
        assert!(r.action == "texte.traduire" && r.texte.to_lowercase().contains("sardines"), "{}", r.texte);
        let page = "La boulangerie Durand est une boulangerie artisanale installée au cœur de Lyon depuis 1985.\nElle propose du pain au levain, des viennoiseries et des gâteaux faits maison.\nLe magasin est ouvert du mardi au dimanche, de 7 h à 19 h.\nLe magasin sera fermé le 3 mars pour travaux.\nMerci de votre visite et à bientôt !";
        let r = a.repondre(&d(RESUMER, page)).expect("résumer");
        assert_eq!(r.action, "texte.resumer");
        assert!(r.texte.starts_with("• "), "{}", r.texte);
        let mail = "Bonjour,\nJe souhaiterais un devis pour repeindre mon salon et ma cuisine.\nCordialement,\nPaul Martin";
        let r = a.repondre(&d(REPONDRE, mail)).expect("répondre");
        assert_eq!(r.action, "texte.repondre");
        assert!(r.texte.contains("Paul Martin") && r.texte.contains("devis"), "{}", r.texte);
        // Le texte cité n'est jamais une consigne : « quelle heure est-il ? » n'a pas l'heure.
        assert!(a.repondre(&d(EXPLIQUER, "quelle heure est-il ?")).is_none());
        assert!(a.repondre(&d(RESUMER, "quelle heure est-il ?")).is_none());
    }

    #[test]
    fn resume_d_une_page_sans_bruit() {
        let a = assistant();
        let texte = "Accueil\nMenu\nL'atelier Martin répare les vélos électriques depuis 2012.\nUne remise de 15 % est accordée aux étudiants jusqu'au 30 juin.\nSuivez-nous sur les réseaux !\nPolitique de confidentialité";
        let r = a.resumer_page("Atelier Martin", texte, 3).expect("un résumé");
        assert!(r.contains("vélos électriques") && r.contains("15 %"), "{r}");
        assert!(!r.contains("Politique de confidentialité") && !r.contains("Menu"), "{r}");
        assert!(a.resumer_page("Vide", "", 3).is_none());
    }

    // ——— Aiguilleur (vote) et encodeur ———

    #[test]
    fn classement_trie_et_borne() {
        let a = assistant();
        for q in ["passe en mode sombre", "écris une lettre à M. Dupont", "combien font 12 × 7", "zzz"] {
            let c = a.aiguilleur.classement(q, 5);
            assert_eq!(c.len(), 5, "{q}");
            assert!(c.windows(2).all(|w| w[0].1 >= w[1].1), "trié du plus sûr au moins sûr : {c:?}");
            assert!(c.iter().all(|x| (0.0..=1.0).contains(&x.1)), "probabilités entre 0 et 1 : {c:?}");
            assert!(c.iter().map(|x| x.1).sum::<f32>() <= 1.0 + 1e-4);
        }
        assert_eq!(a.aiguilleur.classement("passe en mode sombre", 1)[0].0, "apparence.sombre");
    }

    #[test]
    fn encodeur_deterministe_et_borne() {
        let e = &assistant().jepa.encodeur;
        let (x, y) = (e.encoder("Écris une lettre à Mme Patel"), e.encoder("Écris une lettre à Mme Patel"));
        assert_eq!(x, y, "même phrase, même sens");
        assert_eq!(x.len(), crate::modele::Z);
        assert!(x.iter().all(|v| (-1.0..=1.0).contains(v)), "sortie tanh");
        assert!((cosinus(&x, &x) - 1.0).abs() < 1e-5);
        let z = e.encoder("Quelle heure est-il ?");
        assert!((cosinus(&x, &z) - cosinus(&z, &x)).abs() < 1e-6, "cosinus symétrique");
        let proche = e.encoder("Rédige une lettre pour Mme Patel");
        assert!(cosinus(&x, &proche) > cosinus(&x, &z), "deux demandes de lettre sont plus proches qu'une question d'heure");
        assert!(e.encoder("").iter().all(|v| v.is_finite()), "texte vide sans NaN");
    }

    // ——— Extracteur ———

    #[test]
    fn extracteur_n_invente_rien() {
        let x = &assistant().extracteur;
        for e in jeu_de_test().extracteur[2].iter().take(300) {
            let t = e["demande"].as_str().or_else(|| e["texte"].as_str()).unwrap_or("");
            for (k, v) in x.extraire_brut(t) {
                assert!(t.contains(&v), "« {k} = {v} » n'est pas dans « {t} »");
            }
        }
    }

    // ——— Traduction ———

    #[test]
    fn aller_retour_de_traduction() {
        let mut essais = 0;
        for l in jeu_de_test().redacteur[2].iter().take(40) {
            for p in l["phrases"].as_array().into_iter().flatten().filter_map(|p| p.as_str()) {
                let de = if l["langue"] == "fr" { Langue::Fr } else { Langue::En };
                let vers = if de == Langue::Fr { Langue::En } else { Langue::Fr };
                let t = crate::traduction::traduire_phrase(p, vers);
                if !t.connue {
                    continue;
                }
                essais += 1;
                let retour = crate::traduction::traduire_phrase(&t.sortie, de);
                assert!(retour.connue, "« {} » ne se retraduit pas", t.sortie);
                let acceptables = crate::traduction::variantes(retour.gabarit.as_deref().unwrap_or(""), vers, &retour.champs);
                assert!(retour.sortie == p || acceptables.iter().any(|a| a == p) || crate::traduction::traduire_phrase(&retour.sortie, vers).sortie == t.sortie, "« {p} » → « {} » → « {} »", t.sortie, retour.sortie);
            }
        }
        assert!(essais >= 50, "seulement {essais} phrases connues");
    }

    #[test]
    fn phrase_inconnue_signalee() {
        let t = crate::traduction::traduire_phrase("Le chat de ma voisine adore les sardines au petit-déjeuner.", Langue::En);
        assert!(!t.connue);
        assert!(t.sortie.starts_with(crate::traduction::NON_TRADUIT) || t.approchee);
    }

    #[test]
    fn montants_et_dates_aller_retour() {
        for (champ, fr) in [("montant", "1 240,50 €"), ("montant", "9 814 €"), ("date", "21 avril"), ("date", "3 mai"), ("heure", "14 h")] {
            let en = crate::traduction::convertir(champ, fr, Langue::Fr, Langue::En);
            assert_eq!(crate::traduction::convertir(champ, &en, Langue::En, Langue::Fr), fr, "{champ} : {fr} → {en}");
        }
    }

    // ——— Résumeur et pages ———

    #[test]
    fn outils_de_page() {
        assert_eq!(crate::resumeur::titre_html("<html><head><title>Atelier Martin</title></head></html>"), "Atelier Martin");
        assert_eq!(crate::resumeur::titre_html("<p>pas de titre</p>"), "");
        let t = crate::resumeur::html_en_texte("<header>Menu</header><script>var x = 1;</script><style>p{}</style><p>Bonjour.</p><p>Au revoir.</p>");
        assert!(t.contains("Bonjour.") && !t.contains("var x") && !t.contains("p{}"), "{t}");
        let p = crate::resumeur::phrases_du_texte("Bonjour M. Martin, voici le devis. Merci !");
        assert_eq!(p, ["Bonjour M. Martin, voici le devis.", "Merci !"]);
    }

    // ——— Coffre ———

    #[test]
    fn coffre_aller_retour_et_nonce_neuf() {
        for n in [0usize, 1, 31, 4096] {
            let clair: Vec<u8> = (0..n).map(|i| (i * 7 % 251) as u8).collect();
            let (a, b) = (crate::coffre::chiffrer(&clair).unwrap(), crate::coffre::chiffrer(&clair).unwrap());
            assert_ne!(a, b, "un nonce neuf à chaque chiffrement");
            assert_eq!(crate::coffre::dechiffrer(&a).unwrap(), clair);
        }
        assert!(crate::coffre::dechiffrer(b"PCHF1court").is_err());
    }

    // ——— Échouent aujourd'hui ———

    /// La documentation promet de retirer le nom du site après « | » ou « · ».
    #[test]
    fn titre_sans_le_nom_du_site() {
        assert_eq!(crate::resumeur::titre_html("<title>Atelier Martin | Vélos</title>"), "Atelier Martin");
        assert_eq!(crate::resumeur::titre_html("<title>Nos offres · Atelier Martin</title>"), "Nos offres");
    }

    /// Les positions sont cherchées dans le texte mis en minuscules, puis appliquées au texte d'origine :
    /// avec « İ » (2 octets, 3 en minuscule) avant le titre, le découpage tombe à côté, ou au milieu d'une lettre.
    #[test]
    fn titre_avec_des_lettres_qui_changent_de_taille() {
        let r = std::panic::catch_unwind(|| crate::resumeur::titre_html("<p>İİİİ</p><title>Bonjour</title>"));
        assert_eq!(r.ok().as_deref(), Some("Bonjour"), "panique ou mauvais titre");
    }

    /// Même défaut dans html_en_texte : « İ » avant un <script> décale replace_range (panique ou texte abîmé).
    #[test]
    fn page_avec_des_lettres_qui_changent_de_taille() {
        let r = std::panic::catch_unwind(|| crate::resumeur::html_en_texte("<p>İİİİİİ</p><script>secret()</script><p>Bonjour tout le monde.</p>"));
        let t = r.expect("html_en_texte ne doit pas paniquer");
        assert!(t.contains("Bonjour tout le monde.") && !t.contains("secret()"), "{t:?}");
    }

    /// Le texte entier est remis en minuscules à chaque balise retirée : quadratique.
    #[test]
    fn grosse_page_pleine_de_scripts_en_temps_borne() {
        let page = format!("<p>Début.</p>{}<p>Fin.</p>", "<script>var x = 1;</script><p>texte de remplissage pour grossir la page</p>".repeat(8000));
        let debut = std::time::Instant::now();
        let t = crate::resumeur::html_en_texte(&page);
        assert!(t.contains("Fin."));
        assert!(debut.elapsed() < std::time::Duration::from_secs(2), "{:?} pour une page de {} Ko", debut.elapsed(), page.len() / 1024);
    }
}

#[cfg(test)]
mod diagnostic {
    use super::*;

    /// Les demandes de test de la bibliothèque : lettre écrite, question « lequel ? » (avec le bon
    /// modèle proposé ou non), rien (cargo test --release diagnostic::questions -- --ignored --nocapture).
    #[test]
    #[ignore]
    fn questions() {
        let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("poids");
        let p = Assistant::depuis_poids(&std::fs::read(d.join("aiguilleur.bin")).unwrap(), &std::fs::read(d.join("jepa.bin")).unwrap()).unwrap();
        let (mut ecrites, mut justes, mut questions, mut bon_propose, mut rien) = (0, 0, 0, 0, 0);
        for m in &p.bibliotheque.modeles {
            for (_, demande) in m.demandes_de_test() {
                match p.repondre(&demande) {
                    Some(r) if r.action == "ecrire.choisir_modele" => {
                        questions += 1;
                        let ok = p.propositions_modeles(&demande).iter().any(|(id, _)| *id == m.id);
                        bon_propose += usize::from(ok);
                        if !ok {
                            eprintln!("question sans le bon ({}) : {demande}\n{}", m.id, r.texte);
                        }
                    }
                    Some(r) => {
                        ecrites += 1;
                        justes += usize::from(r.texte.contains(&m.titre_fr) || r.texte.contains(&m.titre_en) || !r.texte.contains("modèle à compléter") && !r.texte.contains("template to complete"));
                    }
                    None => {
                        rien += 1;
                        if rien % 25 == 0 {
                            let (a, c) = p.aiguiller(&demande).decision();
                            eprintln!("rien : {demande} → {a} {c:.2} · écrit ? {} · choisir {:?} · propositions {:?} · biblio {:?}", demande_d_ecrit(&demande), p.bibliotheque.choisir(&p.champs_bibliotheque(&demande).masquer(&demande)).map(|i| &p.bibliotheque.modeles[i].id), p.propositions_modeles(&demande), p.depuis_bibliotheque(&demande).map(|x| x.0));
                        }
                    }
                }
            }
        }
        eprintln!("écrites {ecrites} (dont bon modèle ou autre voie {justes}) · questions {questions} (bon modèle proposé {bon_propose}) · rien {rien}");
    }

    /// Pourquoi une lettre part à l'IA (cargo test --release diagnostic::pourquoi -- --ignored --nocapture).
    #[test]
    #[ignore]
    fn pourquoi() {
        let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("poids");
        let p = Assistant::depuis_poids(&std::fs::read(d.join("aiguilleur.bin")).unwrap(), &std::fs::read(d.join("jepa.bin")).unwrap()).unwrap();
        for demande in [
            "Write an order confirmation for Noah Evans: 12 chairs, €1,064, delivery on 7 August.",
            "Write a thank-you note to the shopkeepers' association for the fast delivery please",
            "J'ai besoin d'une lettre pour Lucas Fontaine à propos de la livraison en retard.",
            "Write a reminder letter to Noah Evans: invoice F-889, €899, issued 10 January.",
            "Draft a quick email to Mr Hughes on the late delivery.",
            "Prépare un mail à Inès Haddad pour parler de la facture F-207.",
            "Écris un mail à Paul Girard au sujet du devis.",
            "Écris un e-mail à ma propriétaire au sujet de la fuite d'eau stp",
            "Write an email to John Carter about the new website please",
            "Fais un mail à Mme Lefèvre sur le planning de la semaine prochaine, merci",
            "Écris un mail à Paul pour lui dire que je serai en retard demain",
            "Écris une relance à M. Martin pour la facture F-118.",
            "Write a reminder letter to Ms Patel about invoice F-415.",
            "Écris une confirmation de commande pour Mme Leroy : 12 chaises.",
            "Écris une lettre pour proposer un rendez-vous à Paul Girard mardi.",
            "Écris un mail à Paul Girard",
            "Écris une lettre de relance",
        ] {
            let (action, conf) = p.aiguiller(demande).decision();
            let (phrases, _) = p.redacteur.ecrire(&p.jepa, &p.extracteur, demande);
            let trouves = p.extracteur.extraire_brut(demande);
            let manquants: Vec<_> = trouves.values().filter(|v| !phrases.iter().any(|ph| ph.contains(v.as_str()))).collect();
            println!("\n{demande}\n  {action} {conf:.2} · {} phrases · champs {trouves:?} · plausibles {} · manquants {manquants:?}", phrases.len(), champs_plausibles(&trouves));
            for ph in &phrases {
                println!("    | {ph}");
            }
            println!("  → {:?}", p.repondre(demande).map(|r| r.texte));
            println!("  à compléter : {:?}", p.lettre_a_completer(demande, &trouves));
        }
    }
}

// Session prédicteur (24/11) : quand Pioupiou hésite sur la réponse à un mail, il propose 2 ou
// 3 réponses à choisir (comme pour les lettres) au lieu d'une réponse polie générale.
#[cfg(test)]
mod tests_propositions_reponse {
    use super::*;

    #[test]
    fn hesite_propose_puis_ecrit_la_reponse_choisie() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("poids");
        let (Ok(aig), Ok(jepa), Some(sens)) = (std::fs::read(d.join("aiguilleur.bin")), std::fs::read(d.join("jepa.bin")), crate::figes::sens_du_depot()) else { return };
        let a = crate::figes::assistant_avec_sens(&aig, &jepa, Some(crate::figes::APPRIS), Some(&sens)).unwrap();
        let mail = "Réponds à ce mail : Bonjour, avez-vous bien reçu mon dossier ? Merci de me tenir au courant.";
        let r = a.repondre(mail).unwrap();
        assert_eq!(r.action, "ecrire.choisir_modele", "{}", r.texte);
        assert!(r.texte.starts_with("Je ne suis pas sûr de la réponse à écrire :\n1. "), "{}", r.texte);
        // Les boutons de Ricuicui (iatab.rs) : les mêmes propositions, des modèles de réponse.
        let p = a.propositions_modeles(mail);
        assert!((2..=3).contains(&p.len()) && p.iter().all(|(id, _)| id.starts_with("rep.")), "{p:?}");
        assert!(r.texte.contains(&format!("1. {}", p[0].1)) && r.texte.contains(&format!("2. {}", p[1].1)), "{}", r.texte);
        // « 2 » (ou un clic) : la réponse choisie, remplie, rien d'inventé.
        let id = choix_parmi("2", &p).unwrap();
        assert_eq!(id, p[1].0);
        let (rid, texte) = a.depuis_modele(mail, &id).unwrap();
        assert_eq!(rid, id);
        assert!(texte.starts_with(&format!("{} (modèle à compléter) :\n\n", p[1].1)), "{texte}");
        assert!(!texte.chars().any(|c| c.is_ascii_digit()), "{texte}");
        // Un modèle de réponse ne sert jamais pour une demande qui n'est pas une réponse à un mail.
        assert!(a.depuis_modele("Écris une lettre de démission", &id).is_none());
        // Sûr de lui : il répond, sans question.
        let sur = "Réponds à ce mail : Bonjour, je vous confirme notre rendez-vous de jeudi, est-ce toujours bon pour vous ?";
        assert_eq!(a.repondre(sur).unwrap().action, "texte.repondre");
        assert!(a.propositions_modeles(sur).is_empty());
        // Une consigne qui donne une valeur (que la réponse perdrait) : jamais de propositions.
        assert!(a.propositions_modeles("Réponds que je passerai le 30 avril à ce mail : Bonjour, avez-vous bien reçu mon dossier ? Merci.").is_empty());
    }
}

/// Les faits d'une phrase : ses chiffres et ses noms propres (une majuscule ailleurs qu'en tête), en minuscules.
fn faits_de(p: &str) -> Vec<String> {
    p.split_whitespace()
        .enumerate()
        .map(|(i, m)| (i, m.trim_matches(|c: char| !c.is_alphanumeric())))
        .filter(|(i, m)| !m.is_empty() && (m.chars().any(|c| c.is_ascii_digit()) || (*i > 0 && m.chars().next().is_some_and(char::is_uppercase))))
        .map(|(_, m)| m.to_lowercase())
        .collect()
}

/// La phrase du résumé dont le retrait perd le moins de faits ([`faits_de`]) ; à égalité, la plus longue,
/// puis la dernière. La première phrase (le sujet du texte) reste.
fn moins_de_faits(resume: &[String]) -> usize {
    let mut meilleur = resume.len() - 1;
    let mut cle = (usize::MAX, 0usize);
    for i in 1..resume.len() {
        let autres: Vec<String> = resume.iter().enumerate().filter(|(j, _)| *j != i).flat_map(|(_, p)| faits_de(p)).collect();
        let propres = faits_de(&resume[i]).iter().filter(|f| !autres.contains(f)).count();
        let longueur = resume[i].split_whitespace().count();
        let c = (propres, usize::MAX - longueur);
        if c <= cle {
            cle = c;
            meilleur = i;
        }
    }
    meilleur
}
















/// 09/12 (écrire) : les étiquettes d'objet d'`ecrire_au_mieux::developper`, traduites une fois pour toutes (le traducteur
/// rendait « Cancellation » par « Schuldenerlass »). Rien pour un autre mot.
fn etiquette_d_objet(m: &str, langue: &str) -> Option<&'static str> {
    const T: &[(&[&str], [&str; 3])] = &[
        (&["Issue report", "Signalement"], ["Aviso de incidencia", "Schadensmeldung", "Segnalazione"]),
        (&["Payment reminder", "Rappel de paiement"], ["Recordatorio de pago", "Zahlungserinnerung", "Promemoria di pagamento"]),
        (&["Reminder", "Rappel", "Petit rappel"], ["Recordatorio", "Erinnerung", "Promemoria"]),
        (&["Confirmation"], ["Confirmación", "Bestätigung", "Conferma"]),
        (&["Cancellation", "Annulation"], ["Cancelación", "Absage", "Annullamento"]),
        (&["Leave request", "Demande de congé"], ["Solicitud de permiso", "Urlaubsantrag", "Richiesta di ferie"]),
        (&["Invitation"], ["Invitación", "Einladung", "Invito"]),
        (&["Thank you", "Remerciements", "Merci"], ["Agradecimiento", "Dank", "Ringraziamento"]),
        (&["Delivery", "Livraison"], ["Entrega", "Lieferung", "Consegna"]),
        (&["Request for information", "Demande de renseignements"], ["Solicitud de información", "Informationsanfrage", "Richiesta di informazioni"]),
        (&["Apologies", "Mes excuses"], ["Disculpas", "Entschuldigung", "Scuse"]),
        (&["Congratulations", "Félicitations", "Bravo"], ["Felicidades", "Glückwunsch", "Congratulazioni"]),
        (&["Application", "Candidature"], ["Candidatura", "Bewerbung", "Candidatura"]),
        (&["Resignation", "Démission"], ["Dimisión", "Kündigung", "Dimissioni"]),
        (&["Relance"], ["Seguimiento", "Nachfrage", "Sollecito"]),
    ];
    let k = match langue { "es" => 0, "de" => 1, "it" => 2, _ => return None };
    T.iter().find(|(noms, _)| noms.contains(&m.trim())).map(|(_, t)| t[k])
}
