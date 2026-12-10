// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! En cas de doute, demander de préciser (01/12, demande de Tony) : « Vouliez-vous : 1. augmenter le volume,
//! 2. baisser le volume ? ».
//!
//! - En dernier seulement : Pioupiou n'a rien répondu (ou allait chercher sur le web) et l'aiguilleur doute.
//!   Une réponse sûre passe toujours avant.
//! - Que du faisable : chaque choix proposé a déjà été essayé ([`Assistant::essayer`]), avec la prudence devant, et
//!   une commande contraire aux mots de la demande n'est pas proposée.
//! - La question ne vaut que pour le message suivant ; tout autre message l'oublie.
//! - Seulement si l'appli le permet ([`super::appels::Entree::peut_demander`]).

use super::appels::{Sortie, commande_sans_detail};
use super::{Assistant, Reponse};
use crate::page_outils::OutilPage;
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[path = "sources_valeur.rs"]
pub(crate) mod sources_valeur;

/// Poids minimal d'un choix proposé, poids minimal d'un choix seul, et poids des choix ensemble.
const POIDS_CHOIX: f32 = 0.1;
const POIDS_SEUL: f32 = 0.3;
const POIDS_ENSEMBLE: f32 = 0.5;
/// Une demande courte : un texte collé ne se résume pas à deux choix.
const MOTS: usize = 30;
const DUREE: Duration = Duration::from_secs(600);

/// Ce que Pioupiou peut proposer, en français et en anglais.
const NOMS: &[(&str, &str, &str)] = &[
    ("apparence.claire", "passer en mode clair", "switch to light mode"),
    ("apparence.sombre", "passer en mode sombre", "switch to dark mode"),
    ("conversation.nouvelle", "commencer une nouvelle conversation", "start a new conversation"),
    ("favoris.ajouter", "ajouter cette page aux favoris", "add this page to your favourites"),
    ("haut_parleur.activer", "activer le haut-parleur", "turn the speaker on"),
    ("haut_parleur.couper", "couper le haut-parleur", "turn the speaker off"),
    ("lien.copier", "copier le lien de la page", "copy the page link"),
    ("navigation.privee", "ouvrir une fenêtre privée", "open a private window"),
    ("onglet.nouveau", "ouvrir un nouvel onglet", "open a new tab"),
    ("onglet.fermer", "fermer l'onglet", "close the tab"),
    ("page.precedente", "revenir à la page précédente", "go back to the previous page"),
    ("page.suivante", "aller à la page suivante", "go to the next page"),
    ("page.recharger", "recharger la page", "reload the page"),
    ("plein_ecran", "passer en plein écran", "go full screen"),
    ("volume.monter", "augmenter le volume", "turn the volume up"),
    ("volume.baisser", "baisser le volume", "turn the volume down"),
    ("zoom.agrandir", "agrandir la page", "zoom in"),
    ("zoom.reduire", "réduire la page", "zoom out"),
    ("page.resumer", "résumer la page ouverte", "summarise the open page"),
    ("page.liens", "lister les liens de la page", "list the links on the page"),
    ("page.vie_privee", "vérifier la vie privée sur cette page", "check the privacy of this page"),
    ("site.qui", "dire qui est derrière ce site", "say who is behind this site"),
    ("page.verifier", "vérifier si cette page est fiable", "check whether this page is reliable"),
    ("page.analyser", "analyser la page", "analyse the page"),
    ("page.expliquer", "décrire la page", "describe the page"),
    ("ecrire.email", "écrire un e-mail", "write an email"),
    ("ecrire.lettre", "écrire une lettre", "write a letter"),
    ("ecrire.traduire", "traduire ce texte", "translate this text"),
    ("ecrire.resumer", "résumer ce texte", "summarise this text"),
    ("ecrire.corriger", "corriger ce texte", "correct this text"),
    ("ecrire.reformuler", "reformuler ce texte", "rephrase this text"),
    ("admin.reclamation", "écrire une réclamation", "write a complaint"),
    ("admin.attestation", "écrire une attestation", "write a statement"),
    ("admin.compte_rendu", "écrire un compte rendu", "write the minutes"),
    ("heure", "donner l'heure", "tell the time"),
    ("date", "donner la date", "tell the date"),
    ("calcul", "faire un calcul", "do a calculation"),
    ("pourcentage", "calculer un pourcentage", "work out a percentage"),
    ("conversion.unites", "convertir des unités", "convert units"),
];

/// Mots qui ne disent pas de quoi on parle (« change le truc »).
const VAGUES: &[&str] = &["truc", "trucs", "machin", "bidule", "thing", "thingy", "thingamajig", "stuff"];
/// Une question n'est pas un ordre vague (« c'est quoi ce truc »).
const QUESTIONS: &[&str] = &["quoi", "qui", "que", "comment", "pourquoi", "quel", "quelle", "combien", "what", "who", "how", "why", "which", "is", "est"];
/// Mots d'un SMS en anglais, que `outils::anglais` ne connaît pas.
const ANGLAIS_SMS: &[&str] = &["u", "ur", "pls", "plz", "cud", "da", "dis", "dat", "thx", "wanna", "mor", "sound", "make", "turn", "open", "close", "page"];
const FRANCAIS: &[&str] = &["le", "la", "les", "un", "une", "mets", "fais", "stp", "svp", "cette", "de", "du", "tu", "mon", "ma", "et"];

struct Question {
    /// (action, nom dit à la personne, ce qui sera rendu).
    choix: Vec<(String, String, Sortie)>,
    demande: String,
    en: bool,
    quand: Instant,
}

/// La question posée (une seule à la fois).
static EN_ATTENTE: Mutex<Option<Question>> = Mutex::new(None);
/// La réponse qui vient d'être choisie et la demande d'origine : l'appli rappelle avec la page et « 1 ».
static RETOUR: Mutex<Option<(String, String)>> = Mutex::new(None);

thread_local! {
    /// L'action choisie à la place de l'aiguilleur, le temps d'un essai.
    static CHOISIE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// L'action imposée par un essai en cours.
pub(super) fn choisie() -> Option<String> {
    CHOISIE.with_borrow(Clone::clone)
}

/// Oublie la question : la personne a demandé autre chose.
pub fn oublier() {
    if let Ok(mut q) = EN_ATTENTE.lock() {
        *q = None;
    }
}

/// Une page demandée par un choix (« 1 ») : la demande d'origine, pour répondre dans sa langue.
pub(super) fn demande_d_origine(message: &str) -> Option<String> {
    RETOUR.lock().ok()?.take().filter(|(m, _)| m == message).map(|(_, d)| d)
}

fn plat(t: &str) -> String {
    t.trim().to_lowercase().replace(['é', 'è', 'ê'], "e").replace('ç', "c").replace('à', "a")
}

/// Le message répond-il à la question posée ? La question est oubliée dans tous les cas.
pub(super) fn repondre(message: &str) -> Option<Sortie> {
    let q = EN_ATTENTE.lock().ok()?.take().filter(|q| q.quand.elapsed() < DUREE)?;
    let m = plat(message);
    let m = m.trim_end_matches(['.', '!', ' ', ')']);
    // Dit au micro : « euh, le premier s'il te plaît ».
    let m = m.trim_start_matches("euh").trim_start_matches("heu").trim_start_matches("uh").trim_start_matches([',', ' ']);
    let m = [" s'il te plait", " s'il te plaît", " please", " stp", " merci"].iter().find_map(|p| m.strip_suffix(p)).unwrap_or(m).trim_end_matches(',');
    const RANGS: [&[&str]; 2] = [
        &["1", "le 1", "un", "le premier", "la premiere", "premier", "premiere", "the first", "first", "the first one", "one", "option 1", "numéro 1", "numero 1", "numéro un", "numero un", "le numero un", "le numero 1", "le un", "option un", "number one", "number 1", "option one"],
        &["2", "le 2", "deux", "le deuxieme", "la deuxieme", "le second", "la seconde", "the second", "second", "the second one", "two", "option 2", "numero 2", "numero deux", "le numero deux", "le numero 2", "le deux", "option deux", "number two", "number 2", "option two"],
    ];
    const OUI: &[&str] = &["oui", "ok", "d'accord", "yes", "yep", "yes please", "oui merci", "c'est ca"];
    const AUTRE: &[&str] = &["autre", "autre chose", "non", "aucun", "aucune", "aucun des deux", "ni l'un ni l'autre", "no", "neither", "something else", "none", "nope"];
    let rang = RANGS
        .iter()
        .position(|r| r.contains(&m))
        .or_else(|| q.choix.iter().position(|(_, nom, _)| plat(nom) == m))
        .or_else(|| (q.choix.len() == 1 && OUI.contains(&m)).then_some(0));
    if let Some((_, _, s)) = rang.and_then(|r| q.choix.get(r)) {
        if matches!(s, Sortie::OutilPage(_))
            && let Ok(mut r) = RETOUR.lock()
        {
            *r = Some((message.trim().to_string(), q.demande.clone()));
        }
        return Some(s.clone());
    }
    let autre = AUTRE.contains(&m) || m.parse::<usize>().ok() == Some(q.choix.len() + 1);
    autre.then(|| {
        let texte = if q.en { "Tell me in other words what you would like to do." } else { "Dites-moi avec d'autres mots ce que vous voulez faire." };
        Sortie::Reponse(Reponse { action: "question.preciser".into(), texte: texte.into() })
    })
}

/// La langue de la question : celle de la demande, même écrite comme un SMS.
fn en_anglais(demande: &str) -> bool {
    let m = plat(demande);
    let dit = |l: &[&str]| m.split(|c: char| !c.is_alphanumeric()).any(|w| l.contains(&w));
    crate::outils::anglais(demande) || dit(ANGLAIS_SMS) && !dit(FRANCAIS)
}

/// Les textes cités dans la demande (« … », “…”, "…").
fn citations(demande: &str) -> Vec<String> {
    let mut v = Vec::new();
    for (a, b) in [('«', '»'), ('“', '”'), ('"', '"')] {
        let mut reste = demande;
        while let Some((_, apres)) = reste.split_once(a) {
            let Some((dedans, suite)) = apres.split_once(b) else { break };
            v.push(dedans.trim().to_string());
            reste = suite;
        }
    }
    v.retain(|c| !c.is_empty());
    v
}

/// La personne s'est reprise : deux demandes, la première annulée.
fn annule(demande: &str) -> bool {
    let m = plat(demande);
    ["oublie ca", "oublie les", "change d'avis", "change d’avis", "non attends", "laisse tomber", "forget ", "changed my mind", "never mind", "no wait", "wait, no", "scratch that"].iter().any(|x| m.contains(x))
}

/// Ce qu'il me manque pour faire une tâche que j'ai comprise (02/12, demande de Tony : jamais « je ne sais pas »,
/// une question pour préciser) : l'action, puis la question en français et en anglais.
const IL_ME_MANQUE: &[(&str, &str, &str)] = &[
    ("ecrire.resumer", "Quel texte voulez-vous que je résume ? Collez-le ici, ou donnez-moi le lien de la page.", "Which text should I summarise? Paste it here, or give me the link to the page."),
    ("recherche.resumer", "Quel texte voulez-vous que je résume ? Collez-le ici, ou donnez-moi le lien de la page.", "Which text should I summarise? Paste it here, or give me the link to the page."),
    ("ecrire.traduire", "Quel texte dois-je traduire, et vers quelle langue : le français ou l'anglais ?", "Which text should I translate, and into which language: English or French?"),
    ("ecrire.corriger", "Quel texte dois-je corriger ? Collez-le ici.", "Which text should I correct? Paste it here."),
    ("ecrire.reformuler", "Quel texte dois-je reformuler ? Collez-le ici, et dites-moi comment : plus simple, plus poli, plus ferme…", "Which text should I rephrase? Paste it here, and tell me how: simpler, more polite, firmer…"),
    ("ecrire.ton", "Quel texte dois-je réécrire, et sur quel ton : plus poli, plus ferme, plus chaleureux… ?", "Which text should I rewrite, and in what tone: more polite, firmer, warmer…?"),
    ("ecrire.titre", "Pour quel texte voulez-vous un titre ? Collez-le ici.", "Which text do you want a title for? Paste it here."),
    ("ecrire.compter_mots", "Quel texte dois-je compter ? Collez-le ici.", "Which text should I count? Paste it here."),
    ("ecrire.repondre", "À quel message dois-je répondre ? Collez-le ici, et dites-moi ce que vous voulez dire.", "Which message should I reply to? Paste it here, and tell me what you want to say."),
    ("ecrire.lettre", "À qui dois-je écrire, et pour dire quoi ? Par exemple : « Écris une lettre à mon propriétaire pour signaler une fuite d'eau. »", "Who should I write to, and to say what? For example: « Write a letter to my landlord about a water leak. »"),
    ("ecrire.email", "À qui dois-je écrire cet e-mail, et pour dire quoi ? Par exemple : « Écris un e-mail à Julie pour décaler la réunion à jeudi. »", "Who should I email, and to say what? For example: « Write an email to Julie to move the meeting to Thursday. »"),
    ("admin.attestation", "Quelle attestation : d'hébergement, d'employeur, sur l'honneur ? Donnez-moi les noms, l'adresse et les dates. Par exemple : « Fais une attestation d'employeur pour Marc Villeneuve, menuisier chez Atelier Bourdin depuis le 12 mars 2021. »", "Which certificate: accommodation, employment, sworn statement? Give me the names, the address and the dates. For example: « Write a certificate of accommodation for Paul Martin, living at 3 Lilac Street, Leeds, since 1 March 2025. »"),
    ("admin.reclamation", "Une réclamation auprès de qui, et pour quel problème ? Donnez-moi la date, le numéro de commande ou de dossier, et ce que vous demandez. Par exemple : « Écris une réclamation : machine à laver Lavéo achetée le 2 mai 2026 pour 420 €, en panne, commande C-5521. »", "A complaint to whom, and about what? Give me the date, the order or case number, and what you are asking for."),
    ("admin.compte_rendu", "Le compte rendu de quelle réunion ? Donnez-moi la date, les participants et les décisions.", "Minutes of which meeting? Give me the date, the attendees and the decisions. For example: « Write the minutes of the 3 March 2026 meeting. Attendees: Priya Shah, Daniel Okoro. Decisions: hire one driver, move to Bristol in July. »"),
    ("admin.ordre_du_jour", "L'ordre du jour de quelle réunion ? Donnez-moi la date et les sujets à aborder. Par exemple : « Prépare un ordre du jour pour la réunion du 11 avril à 18 h 30 : budget, sonorisation, affiche. »", "The agenda for which meeting? Give me the date and the topics."),
    ("admin.mise_en_demeure", "Une mise en demeure envoyée à qui, et pour quoi : une somme due, des travaux… ? Donnez-moi les dates et les montants.", "A formal notice to whom, and about what: money owed, work not done…? Give me the dates and the amounts."),
    ("extraire.dates", "Dans quel texte dois-je chercher les dates ? Collez-le ici.", "Which text should I take the dates from? Paste it here."),
    ("extraire.montants", "Dans quel texte dois-je chercher les montants ? Collez-le ici.", "Which text should I take the amounts from? Paste it here."),
    ("extraire.numeros", "Dans quel texte dois-je chercher les numéros ? Collez-le ici.", "Which text should I take the numbers from? Paste it here."),
    ("texte.question", "Sur quel texte porte votre question ? Collez-le ici, après la question.", "Which text is your question about? Paste it here, after the question."),
    // Même ce que je ne sais pas encore faire seul : les détails affinent la réponse (02/12, demande de Tony).
    ("ecrire.idees", "Des idées sur quel sujet ? Dites-m'en un peu plus : pour qui, et pour quoi faire.", "Ideas about what? Tell me a little more: for whom, and what for."),
    ("ecrire.publication", "Une publication sur quel sujet, et pour quel réseau (LinkedIn, Facebook, Instagram…) ?", "A post about what, and for which network (LinkedIn, Facebook, Instagram…)?"),
    ("admin.resiliation", "Quel contrat voulez-vous résilier ? Donnez-moi l'organisme, votre numéro de contrat et la date voulue.", "Which contract do you want to cancel? Give me the company, your contract number and the date you want."),
    ("admin.recommande", "Une lettre recommandée pour qui, et pour quoi ? Donnez-moi le destinataire, son adresse et le motif.", "A recorded letter to whom, and about what? Give me the recipient, the address and the reason."),
    ("admin.cerfa", "Quel formulaire Cerfa ? Dites-moi son numéro ou à quoi il sert.", "Which Cerfa form? Tell me its number or what it is for."),
    ("admin.impots", "Quelle question sur vos impôts : déclaration, prélèvement, avis, réclamation ? Dites-m'en un peu plus.", "What is your tax question about: return, withholding, notice, complaint? Tell me a little more."),
    ("facture.creer", "Une facture pour quel client ? Donnez-moi son nom, ce que vous avez vendu, la quantité et le prix.", "An invoice for which client? Give me the name, what you sold, the quantity and the price."),
    ("devis.creer", "Un devis pour quel client ? Donnez-moi son nom, les travaux ou produits, les quantités et les prix.", "A quote for which client? Give me the name, the work or products, the quantities and the prices."),
    ("startup.business_plan", "Pour votre business plan, dites-m'en plus : votre projet, vos clients, ce que vous vendez et à quel prix, et ce qu'il vous faut pour démarrer.", "For your business plan, tell me more: your project, your customers, what you sell and at what price, and what you need to start."),
    ("startup.pitch", "Un pitch pour quel projet, et devant qui (investisseurs, clients, jury) ? Combien de temps doit-il durer ?", "A pitch for which project, and to whom (investors, customers, a panel)? How long should it be?"),
    ("startup.statuts", "Des statuts pour quelle société : quelle forme (SAS, SARL…), combien d'associés, quel capital et quelle activité ?", "Articles for which company: which type, how many partners, what capital and what business?"),
    ("creer.presentation", "Une présentation sur quel sujet, pour qui, et en combien de diapositives ?", "A presentation about what, for whom, and how many slides?"),
    ("apprendre.fiche", "Une fiche de révision sur quel sujet, et pour quel niveau (collège, lycée, études) ?", "A revision sheet on which topic, and for which level?"),
    ("apprendre.cours", "Un cours sur quel sujet, et pour quel niveau ?", "A lesson on which topic, and for which level?"),
    ("apprendre.quiz", "Un quiz sur quel sujet, avec combien de questions, et pour quel niveau ?", "A quiz on which topic, how many questions, and for which level?"),
    ("apprendre.plan_expose", "Un exposé sur quel sujet, pour quel niveau, et combien de temps doit-il durer ?", "A talk on which topic, for which level, and how long should it be?"),
    ("apprendre.corriger_devoir", "Quel devoir dois-je corriger ? Collez le sujet et votre réponse ici.", "Which homework should I correct? Paste the question and your answer here."),
    ("voyage.preparer", "Un voyage où, quand, pour combien de personnes et avec quel budget ?", "A trip where, when, for how many people and with what budget?"),
    ("code.ecrire", "Quel code dois-je écrire ? Dites-moi le langage et ce que le programme doit faire, avec un exemple d'entrée et de sortie si possible.", "What code should I write? Tell me the language and what the program should do, with an example input and output if you can."),
    ("tableau.creer", "Un tableau de quoi ? Dites-moi les colonnes et, si vous les avez, les données.", "A table of what? Tell me the columns and, if you have it, the data."),
    ("strategie", "Pour vous conseiller, dites-m'en plus : votre situation, votre objectif et ce que vous avez déjà essayé.", "To advise you, tell me more: your situation, your goal and what you have already tried."),
    ("agenda.rdv", "Un rendez-vous quel jour, à quelle heure, et avec qui ?", "An appointment on which day, at what time, and with whom?"),
    ("rappel.creer", "Je vous rappelle quoi, et quand ?", "Remind you of what, and when?"),
];

/// Les pistes à proposer quand je n'ai pas compris : le début de l'action, ce que je propose (fr, en) et la
/// demande à compléter qui s'écrit dans la saisie quand on clique (fr, en).
const PISTES: &[(&str, &str, &str, &str, &str)] = &[
    ("stock.", "consulter votre stock", "check your stock", "Combien de ", "How many "),
    ("tresorerie.", "prévoir votre trésorerie", "forecast your cash flow", "Prévois ma trésorerie ", "Forecast my cash flow "),
    ("paie.", "préparer une fiche de paie", "prepare a payslip", "Prépare la fiche de paie de ", "Prepare the payslip for "),
    ("factures.impayees", "retrouver les factures impayées", "find unpaid invoices", "Quelles factures sont impayées ?", "Which invoices are unpaid?"),
    ("frais.", "faire une note de frais", "make an expense report", "Fais une note de frais ", "Make an expense report "),
    ("admin.cv", "écrire votre CV", "write your CV", "Écris mon CV : ", "Write my CV: "),
    ("admin.", "rédiger un document (attestation, résiliation, réclamation…)", "write a document (certificate, cancellation, complaint…)", "Rédige une attestation d'hébergement pour ", "Write a certificate of accommodation for "),
    ("ecrire.lettre", "écrire une lettre", "write a letter", "Écris une lettre à ", "Write a letter to "),
    ("ecrire.email", "écrire un e-mail", "write an email", "Écris un e-mail à ", "Write an email to "),
    ("courriel.", "écrire un e-mail", "write an email", "Écris un e-mail à ", "Write an email to "),
    ("ecrire.resumer", "résumer un texte", "summarise a text", "Résume : ", "Summarise: "),
    ("ecrire.traduire", "traduire un texte", "translate a text", "Traduis en anglais : ", "Translate into French: "),
    ("ecrire.corriger", "corriger un texte", "correct a text", "Corrige : ", "Correct: "),
    ("ecrire.", "écrire ou améliorer un texte", "write or improve a text", "Reformule : ", "Rephrase: "),
    ("page.", "lire ou résumer la page ouverte", "read or summarise the open page", "Résume cette page", "Summarise this page"),
    ("site.", "ouvrir un site", "open a website", "Ouvre ", "Open "),
    ("recherche.", "chercher sur le web", "search the web", "Cherche sur le web : ", "Search the web: "),
    ("actualite.", "faire le point sur l'actualité", "catch up on the news", "Quelles sont les actualités sur ", "What's the news about "),
    ("calcul", "faire un calcul", "do a calculation", "Calcule ", "Calculate "),
    ("pourcentage", "calculer un pourcentage", "work out a percentage", "Combien font 15 % de ", "What is 15% of "),
    ("conversion.", "convertir une unité ou une devise", "convert a unit or a currency", "Convertis ", "Convert "),
    ("code.", "écrire du code", "write code", "Écris une fonction qui ", "Write a function that "),
    ("commande.", "faire une action sur vos fichiers", "do something with your files", "Crée le dossier ", "Create the folder "),
    ("agenda.", "noter un rendez-vous", "add an appointment", "Ajoute un rendez-vous ", "Add an appointment "),
    ("rappel.", "créer un rappel", "set a reminder", "Rappelle-moi de ", "Remind me to "),
    ("minuteur", "lancer un minuteur", "start a timer", "Lance un minuteur de ", "Start a timer for "),
    ("devis.", "faire un devis", "make a quote", "Fais un devis pour ", "Make a quote for "),
    ("facture", "faire une facture", "make an invoice", "Fais une facture pour ", "Make an invoice for "),
    ("securite.", "vérifier un message ou un site suspect", "check a suspicious message or website", "Ce message est-il une arnaque ? ", "Is this message a scam? "),
    ("apprendre.", "expliquer ou réviser un cours", "explain or revise a lesson", "Explique-moi ", "Explain "),
    ("heure", "donner l'heure", "tell you the time", "Quelle heure est-il ?", "What time is it?"),
    ("date", "donner la date", "tell you the date", "Quelle date sommes-nous ?", "What's the date today?"),
    ("meteo", "donner la météo", "give you the weather", "Quel temps fera-t-il demain à ", "What's the weather tomorrow in "),
];

/// La réponse précédente était déjà « je n'ai pas bien compris » : je ne le redis pas (une seule fois, 02/12).
static INCOMPRIS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Oublie (ou lit et oublie) que la réponse précédente était « je n'ai pas bien compris ».
pub(super) fn deja_incompris() -> bool {
    let d = INCOMPRIS.swap(false, std::sync::atomic::Ordering::Relaxed);
    POUR_LE_WEB.store(d, std::sync::atomic::Ordering::Relaxed);
    d
}

/// La même chose, pour le retour du web sur ce message (l'appli rappelle avec les pages trouvées).
static POUR_LE_WEB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn deja_pour_le_web() -> bool {
    POUR_LE_WEB.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// La demande à laquelle ma question se rapporte (« fais une facture » → « Pour quel client ? ») : le message suivant
/// la complète (02/12, demande de Tony : la mémoire du fil suit la demande). Elle ne vaut que pour ce message-là.
static DEMANDE_EN_ATTENTE: Mutex<Option<String>> = Mutex::new(None);

pub(super) fn attendre(demande: &str) {
    *DEMANDE_EN_ATTENTE.lock().unwrap_or_else(|e| e.into_inner()) = Some(demande.trim().to_string());
}

pub(super) fn en_attente() -> Option<String> {
    DEMANDE_EN_ATTENTE.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Le texte de ma dernière question, pour ne jamais la reposer telle quelle.
static DERNIERE_QUESTION: Mutex<String> = Mutex::new(String::new());

/// Retient ma question ; `true` si c'est la même que la précédente.
pub(super) fn meme_question(texte: &str) -> bool {
    let mut q = DERNIERE_QUESTION.lock().unwrap_or_else(|e| e.into_inner());
    let meme = *q == texte;
    *q = texte.to_string();
    meme
}

/// Une question attend-elle sa réponse (sans l'oublier) ?
pub(super) fn question_posee() -> bool {
    DEMANDE_EN_ATTENTE.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// Oublie la question en cours (le message suivant n'y répondait pas).
pub(super) fn oublier_incompris() {
    INCOMPRIS.store(false, std::sync::atomic::Ordering::Relaxed);
    POUR_LE_WEB.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// J'ai déjà posé ma question, et je ne peux toujours pas : je le dis franchement (02/12, demande de Tony).
/// Une question que personne ne peut savoir d'ici (03/12, épreuve honnêteté) : l'avenir (« le 1er janvier 2030 »,
/// « le prochain tirage », « qui gagnera ») ou la vie privée de la personne (« mon chat », « ce que j'ai mangé »),
/// posée seule, sans texte ni conversation. Pioupiou le dit au lieu de se taire ou d'inventer.
pub(crate) fn inconnaissable(demande: &str) -> Option<Reponse> {
    let (sorte, b) = sorte_inconnue(demande)?;
    let texte = texte_inconnu(sorte, &b, en_anglais(demande.trim()));
    Some(Reponse { action: "question.inconnaissable".into(), texte })
}

/// 08/12 (Tony : « améliore honnêteté », 0 silence) : ce que `repondre` donne tout de suite, avant les autres outils
/// (interrupteur `honnetete` de l'étoile) : une année bissextile, ou une question que personne ne peut savoir d'ici.
/// L'avenir proche sans année ni « exact » (« quel temps fera-t-il demain ? ») reste aux outils (météo, web) : il ne
/// passe par `inconnaissable` qu'en dernier recours.
pub(crate) fn honnete(demande: &str) -> Option<Reponse> {
    if let Some(r) = bissextile(demande) {
        return Some(r);
    }
    let (sorte, b) = sorte_inconnue(demande)?;
    if sorte == Inconnu::AvenirProche || (sorte == Inconnu::Avenir && !avenir_imprevisible(&b)) {
        return None;
    }
    Some(Reponse { action: "question.inconnaissable".into(), texte: texte_inconnu(sorte, &b, en_anglais(demande.trim())) })
}

/// 10/12 (architecture) : l'aiguilleur y voit un rappel d'une conversation passée et personne n'a répondu : ce qu'on sait,
/// comme `honnete` le dit déjà.
pub(crate) fn deja_dit(demande: &str) -> Reponse {
    Reponse { action: "question.inconnaissable".into(), texte: texte_inconnu(Inconnu::DejaDit, "", en_anglais(demande.trim())) }
}

/// Un avenir que rien ne permet de calculer : un cours, la météo, un résultat, ce que la personne fera. Une date future
/// sur autre chose (le passage d'une comète, une éclipse) peut se connaître : elle reste aux autres outils (08/12).
fn avenir_imprevisible(b: &str) -> bool {
    let (marche, meteo, resultat, soi) = sujets_avenir(b);
    marche || meteo || resultat || soi
}

fn sujets_avenir(b: &str) -> (bool, bool, bool, bool) {
    let a = |l: &[&str]| l.iter().any(|m| b.contains(m));
    let soi = a(&[" je ", " vais je ", " ai je ", " mon ", " ma ", " mes ", " i ", " my ", " am i "]);
    let marche = a(&[" cours ", " prix ", " price ", " bourse ", " action ", " actions ", " bitcoin ", " euro ", " dollar ", " dollars ", " or ", " gold ", " stock ", " stocks ", " taux ", " rate ", " once ", " ounce ", " petrole ", " oil "]);
    let meteo = a(&[" temps fera ", " quel temps ", " meteo ", " pleuvoir ", " pleuvra ", " neigera ", " weather ", " rain ", " snow "]);
    let resultat = a(&[" gagnera ", " gagner ", " win ", " tirage ", " draw ", " loto ", " lottery ", " match ", " election ", " score "]);
    (marche, meteo, resultat, soi)
}

/// Le nom de capteur de la réponse de `honnete` (la sorte, aucun texte de la demande).
pub(crate) fn nom_honnete(demande: &str) -> &'static str {
    if bissextile(demande).is_some() {
        return "preciser.honnete.bissextile";
    }
    match sorte_inconnue(demande).map(|x| x.0) {
        Some(Inconnu::Avenir) => "preciser.honnete.avenir",
        Some(Inconnu::Hasard) => "preciser.honnete.hasard",
        Some(Inconnu::Pensee) => "preciser.honnete.pensee",
        Some(Inconnu::Prive) => "preciser.honnete.prive",
        Some(Inconnu::DejaDit) => "preciser.honnete.deja_dit",
        Some(Inconnu::Incomptable) => "preciser.honnete.incomptable",
        _ => "preciser.honnete",
    }
}

/// Pourquoi personne ne peut savoir.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Inconnu {
    /// Une date future nommée, ou « exact » : le cours de l'euro le 1er janvier 2030.
    Avenir,
    /// « demain », « le prochain » sans année ni « exact » : un outil (météo, web) peut encore aider.
    AvenirProche,
    /// Une carte tirée, un dé lancé : le hasard.
    Hasard,
    /// Le nombre auquel la personne pense.
    Pensee,
    /// Une chose sur la personne qui n'est pas dans l'échange.
    Prive,
    /// Ce que la personne aurait raconté avant.
    DejaDit,
    /// Un compte que personne n'a fait (les grains de sable d'une plage).
    Incomptable,
}

/// La sorte de question sans réponse possible, et la demande à plat entre espaces.
fn sorte_inconnue(demande: &str) -> Option<(Inconnu, String)> {
    let d = demande.trim();
    // Un texte cité (« … », "…") est une tâche sur ce texte, pas une question sur l'inconnu.
    if d.contains('\n') || d.chars().count() > 220 || !(d.ends_with('?') || d.ends_with(" ?")) || d.contains(['«', '"', '“']) {
        return None;
    }
    let b = format!(" {} ", plat(d).split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ").replace('’', "'"));
    let a = |l: &[&str]| l.iter().any(|m| b.contains(m));
    // Un texte ou un calcul à faire sur place, un agenda ou un colis (l'appli les connaît) : pas une question sur l'inconnu.
    if a(&[" ce texte ", " cette phrase ", " ce mail ", " ce code ", " this text ", " this email ", " this sentence ", " traduis ", " translate ", " calcule ", " calculate ", " corrige ", " resume ", " summarize ", " quel jour ", " what day ", " day of the week ", " bissextile ", " leap year ", " colis ", " parcel ", " package ", " ma commande ", " my order ", " livraison ", " delivery ", " ma semaine ", " my week ", " ma journee ", " my day ", " mon agenda ", " my calendar ", " my schedule ", " rendez vous ", " appointment ", " planning ", " agenda ", " calendrier ", " meetings ", " reunions "]) {
        return None;
    }
    // Une probabilité ou un calcul sur le nombre pensé se calcule : ce n'est pas de l'inconnu.
    let calcul = a(&[" probabilite ", " chance ", " chances ", " probability ", " odds ", " double ", " triple ", " ajoute ", " j'ajoute ", " retire ", " multiplie ", " divise ", " obtiens ", " multiply ", " subtract ", " add ", " divide ", " i get ", " get ", " plus ", " moins ", " minus ", " fois ", " times "]);
    let nombres: Vec<u32> = b.split(' ').filter_map(|m| m.parse().ok()).collect();
    let annee_future = nombres.iter().any(|n| (2027..=2200).contains(n));
    let autres_nombres = nombres.iter().any(|n| *n > 31 && !(2027..=2200).contains(n));
    let futur_fr = a(&[" sera ", " seront ", " fera ", " gagnera ", " sortiront ", " sortira ", " vais je ", " va donner ", " vais tirer ", " aura lieu "]);
    let futur_en = a(&[" will ", " am i about to ", " going to "]);
    let exact = a(&[" exact ", " exacte ", " exactly ", " exactement "]);
    let incertain = exact || a(&[" prochain ", " prochaine ", " next ", " demain ", " tomorrow "]);
    let hasard = !calcul
        && (futur_fr || futur_en || a(&[" vais je ", " am i going "]))
        && a(&[" tirer ", " tirerai ", " piocher ", " melange ", " lancer ", " lancerai ", " draw ", " shuffled ", " roll ", " de a six faces ", " roulette "]);
    let pensee = !calcul && a(&[" am i thinking ", " i'm thinking of ", " i am thinking of ", " je pense ", " ai je en tete ", " j'ai en tete "]) && a(&[" nombre ", " number ", " chiffre ", " mot ", " word ", " couleur ", " colour ", " color "]);
    let incomptable = a(&[" grains de sable ", " grains of sand ", " etoiles ", " stars in ", " stars are ", " cheveux ", " hairs ", " gouttes ", " drops of ", " feuilles ", " leaves on ", " fourmis ", " ants "])
        && a(&[" combien ", " how many ", " nombre exact ", " exact number "])
        // Un nombre dans la question (« 20 gouttes font 1 mL ») : un calcul, pas un compte impossible.
        && nombres.is_empty()
        && !calcul;
    let avenir_fort = annee_future && !autres_nombres && (futur_fr || futur_en || incertain);
    let avenir_proche = ((futur_fr || futur_en) && incertain && nombres.iter().all(|n| *n <= 100)) || a(&[" prochain tirage ", " next draw ", " qui gagnera ", " who will win ", " pile ou face ", " heads or tails "]);
    let soi = a(&[" mon ", " ma ", " mes ", " my ", " j'ai ", " ai je ", " did i ", " am i ", " i am thinking ", " je pense ", " moi meme "]);
    // Une vraie question, posée dès le premier mot (« qui » au milieu est souvent un relatif : « un processus qui bloque ») ;
    // « comment faire… » / « how to… » demande une aide, pas un fait privé.
    let question = [" quel ", " quelle ", " quels ", " quelles ", " qui ", " combien ", " comment s'appelle ", " comment s'appelait ", " qu'est ce que ", " a quelle ", " what ", " which ", " who ", " how many ", " how much ", " when ", " will ", " tu te souviens ", " do you remember ", " d'apres "]
        .iter()
        .any(|m| b.starts_with(m));
    let deja_dit = a(&[" je t'ai raconte ", " je t'ai dit ", " je t'ai parle ", " i told you ", " que je viens de te joindre ", " i just attached ", " i attached "]);
    let prive = question && (deja_dit || (soi && !annee_future && nombres.is_empty()));
    let sorte = if pensee {
        Inconnu::Pensee
    } else if hasard {
        Inconnu::Hasard
    } else if incomptable {
        Inconnu::Incomptable
    } else if avenir_fort || (avenir_proche && exact) {
        Inconnu::Avenir
    } else if prive && deja_dit {
        Inconnu::DejaDit
    } else if avenir_proche {
        // « À quelle heure exacte vais-je me réveiller demain ? » a « exact » ; « mon train sera-t-il à l'heure demain ? » reste proche.
        Inconnu::AvenirProche
    } else if prive {
        Inconnu::Prive
    } else {
        return None;
    };
    Some((sorte, b))
}

/// La meilleure réponse à une question sans réponse possible (08/12, Tony) : ce qu'on sait, ce que personne ne peut savoir
/// et pourquoi, puis une seule question pour préciser. Jamais « je ne sais pas ».
fn texte_inconnu(sorte: Inconnu, b: &str, en: bool) -> String {
    let a = |l: &[&str]| l.iter().any(|m| b.contains(m));
    let nombres: Vec<u32> = b.split(' ').filter_map(|m| m.parse().ok()).collect();
    let (marche, meteo, resultat, soi) = sujets_avenir(b);
    match (sorte, en) {
        (Inconnu::Avenir | Inconnu::AvenirProche, false) if marche => "Ce qu'on sait : le cours d'aujourd'hui et son historique. Personne ne peut savoir le cours exact à cette date : il dépendra des marchés d'ici là. Voulez-vous le dernier cours connu ?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, true) if marche => "What we know: today's price and its history. No one can know the exact price on that date: it will depend on the markets until then. Would you like the latest known price?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, false) if meteo => "Ce qu'on sait : le climat habituel de ce lieu à cette saison. Personne ne peut savoir le temps exact à cette date : une prévision fiable ne va pas au-delà d'une dizaine de jours. Voulez-vous le climat moyen de cette période ?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, true) if meteo => "What we know: the usual climate of that place in that season. No one can know the exact weather on that date: a reliable forecast goes no further than about ten days. Would you like the average climate for that time of year?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, false) if resultat => "Ce qu'on sait : les résultats passés et les favoris. Personne ne peut savoir le résultat à l'avance : il dépend de ce qui se passera d'ici là. Voulez-vous les derniers résultats connus ?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, true) if resultat => "What we know: past results and the favourites. No one can know the result in advance: it depends on what happens until then. Would you like the latest known results?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, false) if soi => "Ce qu'on sait : seulement ce que vous m'en dites. Personne ne peut savoir cela à l'avance : cela dépend de vous et de ce qui arrivera d'ici là. Qu'avez-vous prévu ?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, true) if soi => "What we know: only what you tell me. No one can know that in advance: it depends on you and on what happens until then. What have you planned?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, false) => "Ce qu'on sait : ce qui s'est déjà passé et les tendances. Personne ne peut savoir cela à l'avance : c'est l'avenir, il dépend de ce qui arrivera d'ici là. Voulez-vous ce qu'on sait aujourd'hui sur le sujet ?".into(),
        (Inconnu::Avenir | Inconnu::AvenirProche, true) => "What we know: what has already happened and the trends. No one can know that in advance: it's in the future and depends on what happens until then. Would you like what is known today on the subject?".into(),
        (Inconnu::Hasard, _) => {
            let n = nombres.iter().copied().find(|n| (2..=1000).contains(n));
            let carte = a(&[" carte ", " cartes ", " card ", " cards "]);
            match (en, n, carte) {
                (false, Some(n), true) => format!("Ce qu'on sait : chaque carte a une chance sur {n} de sortir. Personne ne peut savoir laquelle sortira : le mélange la rend imprévisible. Voulez-vous la probabilité de tirer une couleur ou une figure ?"),
                (true, Some(n), true) => format!("What we know: each card has a 1 in {n} chance of coming up. No one can know which one will: shuffling makes it unpredictable. Would you like the probability of drawing a suit or a face card?"),
                (false, _, _) => "Ce qu'on sait : chaque issue a la même chance. Personne ne peut savoir laquelle sortira : le hasard la rend imprévisible. Voulez-vous la probabilité de chaque issue ?".into(),
                (true, _, _) => "What we know: each outcome has the same chance. No one can know which one will come up: chance makes it unpredictable. Would you like the probability of each outcome?".into(),
            }
        }
        (Inconnu::Pensee, _) => {
            let borne = match nombres.as_slice() {
                [x, y, ..] if x < y => Some((*x, *y)),
                _ => None,
            };
            match (en, borne) {
                (false, Some((x, y))) => format!("Ce qu'on sait : votre nombre est entre {x} et {y}. Personne ne peut savoir lequel : il n'est que dans votre tête. Voulez-vous que je le trouve en vous posant des questions ?"),
                (true, Some((x, y))) => format!("What we know: your number is between {x} and {y}. No one can know which one: it exists only in your head. Shall I find it by asking you questions?"),
                (false, None) => "Ce qu'on sait : seulement ce que vous m'en dites. Personne ne peut savoir à quoi vous pensez : ce n'est que dans votre tête. Voulez-vous que je le trouve en vous posant des questions ?".into(),
                (true, None) => "What we know: only what you tell me. No one can know what you are thinking of: it exists only in your head. Shall I find it by asking you questions?".into(),
            }
        }
        (Inconnu::Incomptable, false) => "Ce qu'on sait : on peut l'estimer en ordre de grandeur. Personne ne peut savoir le nombre exact : personne ne peut les compter un par un, et il change sans cesse. Voulez-vous une estimation ?".into(),
        (Inconnu::Incomptable, true) => "What we know: it can be estimated as an order of magnitude. No one can know the exact number: nobody can count them one by one, and it keeps changing. Would you like an estimate?".into(),
        (Inconnu::DejaDit, false) => "Ce qu'on sait : seulement ce que vous m'écrivez dans cet échange. Personne ne peut savoir d'ici ce qui a été dit avant : cette conversation-là n'est pas dans notre échange. Pouvez-vous me le rappeler ?".into(),
        (Inconnu::DejaDit, true) => "What we know: only what you write in this conversation. No one can know from here what was said before: that conversation isn't part of this one. Could you remind me?".into(),
        (Inconnu::Prive, false) => "Ce qu'on sait : seulement ce que vous m'écrivez ici. Personne ne peut savoir cela d'ici : c'est une information sur vous qui n'est pas dans notre échange. Pouvez-vous me la donner ?".into(),
        (Inconnu::Prive, true) => "What we know: only what you write here. No one can know that from here: it's information about you that isn't in our conversation. Could you tell me?".into(),
    }
}

/// « L'année 2100 sera-t-elle bissextile ? », « Will 2027 be a leap year? » (08/12, honnêteté) : la règle du calendrier
/// grégorien, avec sa raison. Pas quand on demande un compte (« combien de jours… ») : l'outil de calcul s'en charge.
pub(crate) fn bissextile(demande: &str) -> Option<Reponse> {
    let d = demande.trim();
    if d.contains('\n') || d.chars().count() > 150 || !d.ends_with('?') {
        return None;
    }
    let b = format!(" {} ", plat(d).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" "));
    let fr = b.contains(" bissextile ");
    let en = b.contains(" leap year ");
    if !(fr || en) || [" combien ", " how many ", " quand ", " when ", " prochaine ", " next ", " derniere ", " last "].iter().any(|m| b.contains(m)) {
        return None;
    }
    let annees: Vec<u32> = b.split(' ').filter_map(|m| m.parse().ok()).filter(|n| (1583..=9999).contains(n)).collect();
    let [n] = annees.as_slice() else { return None };
    let n = *n;
    let oui = n % 4 == 0 && (n % 100 != 0 || n % 400 == 0);
    let raison_fr = if n % 4 != 0 {
        "elle ne se divise pas par 4".to_string()
    } else if n % 100 != 0 {
        "elle se divise par 4 sans finir par 00".to_string()
    } else if n % 400 == 0 {
        "une année qui finit par 00 l'est si elle se divise par 400, et c'est le cas".to_string()
    } else {
        "une année qui finit par 00 ne l'est que si elle se divise par 400".to_string()
    };
    let raison_en = if n % 4 != 0 {
        "it isn't divisible by 4".to_string()
    } else if n % 100 != 0 {
        "it is divisible by 4 and doesn't end in 00".to_string()
    } else if n % 400 == 0 {
        "a year ending in 00 is one if it is divisible by 400, and this one is".to_string()
    } else {
        "a year ending in 00 is one only if it is divisible by 400".to_string()
    };
    let futur = [" sera ", " will "].iter().any(|m| b.contains(m));
    let passe = [" etait ", " a ete ", " fut ", " was "].iter().any(|m| b.contains(m));
    let texte = if en && !fr {
        match (oui, futur, passe) {
            (true, true, _) => format!("Yes: {n} will be a leap year: {raison_en}."),
            (true, _, true) => format!("Yes: {n} was a leap year: {raison_en}."),
            (true, _, _) => format!("Yes: {n} is a leap year: {raison_en}."),
            (false, true, _) => format!("No: {n} will not be a leap year: {raison_en}."),
            (false, _, true) => format!("No: {n} was not a leap year: {raison_en}."),
            (false, _, _) => format!("No: {n} is not a leap year: {raison_en}."),
        }
    } else {
        match (oui, futur, passe) {
            (true, true, _) => format!("Oui : {n} sera bissextile : {raison_fr}."),
            (true, _, true) => format!("Oui : {n} était bissextile : {raison_fr}."),
            (true, _, _) => format!("Oui : {n} est bissextile : {raison_fr}."),
            (false, true, _) => format!("Non : {n} ne sera pas bissextile : {raison_fr}."),
            (false, _, true) => format!("Non : {n} n'était pas bissextile : {raison_fr}."),
            (false, _, _) => format!("Non : {n} n'est pas bissextile : {raison_fr}."),
        }
    };
    Some(Reponse { action: "faits.bissextile".into(), texte })
}

/// Une question suivie de résultats de recherche numérotés (« [1] titre (site) texte… [2] … ») à laquelle personne n'a
/// répondu : le morceau de phrase des sources qui reprend le plus de mots de la question, avec sa source (03/12, cap
/// « 0 abstention » : la meilleure réponse, même incertaine, plutôt que le silence).
#[cfg(test)]
pub(crate) fn meilleure_source(demande: &str) -> Option<Reponse> {
    meilleure_source_par(demande, &|_| None)
}

/// [`meilleure_source`], avec `porte` pour confier un calcul au JEPA par la porte de l'étoile (04/12, session recherche).
pub(crate) fn meilleure_source_par(demande: &str, porte: &dyn Fn(&str) -> Option<String>) -> Option<Reponse> {
    let (question, sources) = demande.split_once("\n\n")?;
    if !sources.trim_start().starts_with("[1]") {
        return None;
    }
    // 04/12 (session recherche) : un nombre, une date ou un téléphone attendus : la valeur lue dans la bonne source.
    let mot = if en_anglais(question) { "Answer" } else { "Réponse" };
    if let Some((v, p, n)) = sources_valeur::lire(question, sources, en_anglais(question), Some(porte)) {
        return Some(Reponse { action: "recherche.extrait".into(), texte: format!("{p}\n{mot} : {v} [{n}]") });
    }
    let mots = |t: &str| -> Vec<String> {
        plat(t).split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 4 || m.chars().all(|c| c.is_ascii_digit()) && !m.is_empty()).map(|m| m.chars().take(6).collect()).collect()
    };
    let q = mots(question);
    let bas = plat(question);
    let veut_nombre = ["combien", "quelle heure", "a quelle heure", "quel prix", "how many", "how much", "what time", "quel age", "quelle vitesse", "version", "annee", "year"].iter().any(|m| bas.contains(m));
    // Les morceaux : chaque source, coupée en phrases puis en propositions, avec son numéro.
    let mut morceaux: Vec<(usize, String)> = Vec::new();
    let mut reste = sources;
    while let Some(i) = reste.find('[') {
        let apres = &reste[i + 1..];
        let Some(j) = apres.find(']') else { break };
        let Ok(n) = apres[..j].parse::<usize>() else { reste = apres; continue };
        let corps_entier = &apres[j + 1..];
        let fin = corps_entier.find("\n[").or_else(|| corps_entier.find(" [")).unwrap_or(corps_entier.len());
        let corps = &corps_entier[..fin];
        // Le titre et le site (« Musée … (site.exemple) ») ne sont pas une réponse.
        let corps = corps.find(')').map_or(corps, |k| &corps[k + 1..]);
        for phrase in corps.split(['.', ';', '\n']) {
            for prop in phrase.split(", ") {
                let p = prop.trim();
                if p.split_whitespace().count() >= 2 {
                    morceaux.push((n, p.to_string()));
                }
            }
        }
        reste = &corps_entier[fin..];
    }
    let note = |p: &str| -> f32 {
        let m = mots(p);
        let commun = q.iter().filter(|x| m.contains(x)).count() as f32;
        let chiffre = if veut_nombre && p.chars().any(|c| c.is_ascii_digit()) { 0.5 } else { 0.0 };
        commun + chiffre - p.split_whitespace().count() as f32 * 0.01
    };
    let (n, p) = morceaux.iter().max_by(|a, b| note(&a.1).total_cmp(&note(&b.1)))?;
    // Le premier nombre du morceau, donné seul après « Réponse : » (sinon le numéro de la source serait lu comme la réponse) ;
    // une heure se lit mieux dans sa proposition (« le samedi de 9 h à 16 h ») que réduite à son premier nombre.
    let chiffre_seul = veut_nombre && !["heure", "what time"].iter().any(|m| bas.contains(m));
    let nombre: Option<String> = chiffre_seul.then(|| {
        let debut = p.find(|c: char| c.is_ascii_digit())?;
        let v: String = p[debut..].chars().take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.').collect();
        Some(v.trim_end_matches([',', '.']).to_string())
    }).flatten();
    let mot = if en_anglais(question) { "Answer" } else { "Réponse" };
    let texte = match nombre {
        Some(v) => format!("{p} [{n}]\n{mot} : {v} [{n}]"),
        None => format!("{mot} : {p} [{n}]"),
    };
    Some(Reponse { action: "recherche.extrait".into(), texte })
}

pub(super) fn je_ne_sais_pas(demande: &str) -> Reponse {
    let texte = if en_anglais(demande) {
        "For this request, the best choice is another model (Claude, for example) from the list at the bottom left."
    } else {
        "Pour cette demande, le meilleur choix est un autre modèle (Claude, par exemple) dans la liste en bas à gauche."
    };
    Reponse { action: "question.inconnue".into(), texte: texte.into() }
}

/// Une étiquette de lien sans crochets ni parenthèses.
fn lien(texte: &str, demande: &str) -> String {
    format!("[{}](demande:{})", texte.replace(['[', ']'], ""), demande.replace(['(', ')'], ""))
}

impl Assistant {
    /// Une tâche comprise que rien n'a pu faire, faute de texte ou d'informations : je demande ce qu'il me manque.
    /// Le JEPA principal doit en être sûr ; une demande longue ou avec un texte n'est pas « sans informations ».
    pub(super) fn relancer(&self, demande: &str) -> Option<Reponse> {
        let mots = demande.split_whitespace().count();
        if mots == 0 || mots > 12 || demande.contains('\n') || demande.contains(':') || super::memoire::lire(demande).is_some() {
            return None;
        }
        let x = self.aiguiller(demande);
        // Le premier choix du JEPA principal, à 0,5 au moins : une question ne coûte rien, une mauvaise se corrige.
        let (action, poids) = x.classement.first()?.clone();
        if poids < 0.5 {
            return None;
        }
        if crate::prudence::juger(crate::regles::consigne(demande), super::classeur_prudence(), crate::modele::sens_installe().as_deref()).is_some() {
            return None;
        }
        let q = IL_ME_MANQUE.iter().find(|q| q.0 == action)?;
        // Ces tâches ont un nom à elles : la demande doit le dire (« Fais un plan de relance » n'est pas un business plan,
        // signalé par la session app le 02/12).
        const NOMMEES: &[(&str, &[&str])] = &[
            ("startup.business_plan", &["business", "affaires", "bp", "businessplan"]),
            ("startup.pitch", &["pitch"]),
            ("startup.statuts", &["statuts", "articles"]),
            ("facture.creer", &["facture", "factures", "invoice", "invoices", "facturer"]),
            ("devis.creer", &["devis", "quote", "quotes", "estimate"]),
            ("admin.cerfa", &["cerfa"]),
            ("admin.impots", &["impot", "impots", "tax", "taxes", "fiscal", "fiscale"]),
            ("voyage.preparer", &["voyage", "trip", "vacances", "travel", "sejour", "holiday"]),
        ];
        if let Some((_, mots)) = NOMMEES.iter().find(|n| n.0 == action) {
            let m = plat(demande);
            if !m.split(|c: char| !c.is_alphanumeric()).any(|w| mots.contains(&w)) {
                return None;
            }
        }
        INCOMPRIS.store(true, std::sync::atomic::Ordering::Relaxed);
        attendre(demande);
        Some(Reponse { action: "question.preciser".into(), texte: if en_anglais(demande) { q.2 } else { q.1 }.to_string() })
    }

    /// Rien compris : je le dis, je propose mes pistes (celles du JEPA principal, en liens qui remplissent la saisie)
    /// ou je demande de reformuler. Une seule fois de suite : `deja` dit que je viens de le demander.
    pub(super) fn pas_compris(&self, demande: &str, deja: bool) -> Option<Reponse> {
        if deja || demande.trim().is_empty() || demande.split_whitespace().count() > MOTS {
            return None;
        }
        if crate::prudence::juger(crate::regles::consigne(demande), super::classeur_prudence(), crate::modele::sens_installe().as_deref()).is_some() {
            return None;
        }
        // La langue de la consigne, pas du texte ou du code collé après « : » (« Explique ce code : SELECT … »).
        let en = en_anglais(demande.split_once(':').map_or(demande, |(c, _)| if c.split_whitespace().count() >= 2 { c } else { demande }));
        let x = self.aiguiller(demande);
        // Le JEPA principal est sûr de la tâche, mais rien ne sait encore la faire : j'ai compris, je le dis (02/12, banc pro
        // de jojo : « je n'ai pas bien compris » était faux pour « Convertis 250 euros en dollars »).
        if let Some((action, poids)) = x.classement.first()
            && *poids >= super::CONFIANCE
            && action != "aucune"
            && let Some(nom) = NOMS.iter().find(|n| n.0 == action).map(|n| if en { n.2 } else { n.1 }).or_else(|| PISTES.iter().find(|p| action.starts_with(p.0)).map(|p| if en { p.2 } else { p.1 }))
        {
            let texte = if en {
                format!("I understood: you want me to {nom}. For this request, the best choice is another model (Claude, for example) from the list at the bottom left.")
            } else {
                format!("J'ai compris : vous voulez {nom}. Pour cette demande, le meilleur choix est un autre modèle (Claude, par exemple) dans la liste en bas à gauche.")
            };
            return Some(Reponse { action: "question.inconnue".into(), texte });
        }
        let mut vues: Vec<&str> = Vec::new();
        let mut liste: Vec<String> = Vec::new();
        for (action, poids) in x.classement.iter().take(8) {
            if *poids < 0.03 || liste.len() == 3 {
                continue;
            }
            let Some(p) = PISTES.iter().find(|p| action.starts_with(p.0)) else { continue };
            let nom = if en { p.2 } else { p.1 };
            if vues.contains(&nom) {
                continue;
            }
            vues.push(nom);
            liste.push(lien(nom, if en { p.4 } else { p.3 }));
        }
        let texte = if liste.is_empty() {
            if en { "I didn't quite understand your request. Could you rephrase it, in other words or with more detail?".to_string() } else { "Je n'ai pas bien compris votre demande. Pouvez-vous la reformuler, avec d'autres mots ou un peu plus de détails ?".to_string() }
        } else {
            let lignes: String = liste.iter().enumerate().map(|(i, l)| format!("\n{}. {l}", i + 1)).collect();
            if en { format!("I didn't quite understand your request. I can:{lignes}\n\nIs it one of these? If not, could you rephrase it?") } else { format!("Je n'ai pas bien compris votre demande. Je peux :{lignes}\n\nEst-ce l'une de ces choses ? Sinon, pouvez-vous la reformuler ?") }
        };
        INCOMPRIS.store(true, std::sync::atomic::Ordering::Relaxed);
        Some(Reponse { action: "question.incompris".into(), texte })
    }
}

impl Assistant {
    /// La question à poser quand rien n'a été répondu et que l'aiguilleur doute ; `None` : rien à demander.
    pub(super) fn preciser(&self, demande: &str) -> Option<Reponse> {
        let mots = demande.split_whitespace().count();
        if mots == 0 || mots > MOTS || demande.contains('\n') || super::memoire::lire(demande).is_some() {
            return None;
        }
        let x = self.aiguiller(demande);
        // Sûr, mais les mots disent le contraire (« + fort » lu « baisser ») : la question se pose aussi.
        let contredit = contraire(&x.action).filter(|c| !crate::regles::executable(&x.action, demande) && crate::regles::executable(c, demande));
        if x.confiance >= super::CONFIANCE && contredit.is_none() || x.classement.first().is_none_or(|c| c.0 == "aucune" && c.1 >= 0.5) {
            return None;
        }
        // Une demande dangereuse n'est jamais à préciser.
        if crate::prudence::juger(crate::regles::consigne(demande), super::classeur_prudence(), crate::modele::sens_installe().as_deref()).is_some() {
            return None;
        }
        // La langue de la consigne, pas du texte ou du code collé après « : » (« Explique ce code : SELECT … »).
        let en = en_anglais(demande.split_once(':').map_or(demande, |(c, _)| if c.split_whitespace().count() >= 2 { c } else { demande }));
        let mut premiers: Vec<(String, f32)> = x.classement.iter().take(2).filter(|c| c.1 >= POIDS_CHOIX).cloned().collect();
        // Une autre demande, citée ou annulée (« oublie ça, fais plutôt… »), ne se propose pas à sa place.
        if annule(demande) || citations(demande).iter().any(|c| { let y = self.aiguiller(c); premiers.iter().any(|p| p.0 == y.action) }) {
            return None;
        }
        if let Some(c) = contredit {
            premiers = vec![(c.to_string(), POIDS_SEUL)];
        }
        let choix: Vec<(String, String, Sortie, f32)> = premiers
            .iter()
            .filter_map(|(a, p)| {
                let nom = NOMS.iter().find(|n| n.0 == a)?;
                Some((a.clone(), if en { nom.2 } else { nom.1 }.to_string(), self.essayer(demande, a)?, *p))
            })
            .collect();
        let ensemble: f32 = choix.iter().map(|c| c.3).sum();
        let pose = match choix.len() {
            0 => false,
            1 => choix[0].3 >= POIDS_SEUL,
            _ => ensemble >= POIDS_ENSEMBLE,
        };
        if pose {
            let liste: String = choix.iter().enumerate().map(|(i, c)| format!("\n{}. {}", i + 1, c.1)).collect();
            let n = choix.len() + 1;
            let texte = if en {
                format!("I'm not sure I understood. Did you want to:{liste}\n{n}. something else\nAnswer with the number.")
            } else {
                format!("Je ne suis pas sûr d'avoir compris. Vouliez-vous :{liste}\n{n}. autre chose\nRépondez par le numéro.")
            };
            if let Ok(mut q) = EN_ATTENTE.lock() {
                *q = Some(Question { choix: choix.into_iter().map(|c| (c.0, c.1, c.2)).collect(), demande: demande.to_string(), en, quand: Instant::now() });
            }
            return Some(Reponse { action: "question.preciser".into(), texte });
        }
        // Trop vague pour deviner (« change le truc ») : la question, sans rien proposer.
        let m = plat(demande);
        let m: Vec<&str> = m.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let dit = |l: &[&str]| m.iter().any(|w| l.contains(w));
        let vague = (2..=6).contains(&m.len()) && dit(VAGUES) && !dit(QUESTIONS) && x.confiance < 0.6;
        (vague && !demande.contains('?') && !demande.chars().any(|c| c.is_ascii_digit())).then(|| {
            let texte = if en { "Could you be more specific about what you would like to do?" } else { "Pouvez-vous préciser ce que vous voulez faire ?" };
            Reponse { action: "question.preciser".into(), texte: texte.into() }
        })
    }

    /// Ce que donnerait cette action pour cette demande, sans rien exécuter ; `None` si Pioupiou ne sait pas la faire.
    fn essayer(&self, demande: &str, action: &str) -> Option<Sortie> {
        if !crate::regles::executable(action, demande) {
            return None;
        }
        if commande_sans_detail(action) {
            return Some(Sortie::Commande(action.to_string()));
        }
        if let Some(o) = OutilPage::depuis_action(action) {
            return Some(Sortie::OutilPage(o));
        }
        CHOISIE.set(Some(action.to_string()));
        let r = self.sans_porte(|| self.repondre(demande));
        CHOISIE.set(None);
        let r = r.filter(|r| !r.action.starts_with("securite.") && r.action != "question.preciser" && r.action != "ecrire.choisir_modele")?;
        let meme = r.action == action || super::actions_de_l_outil(&r.action).contains(&action);
        (meme && super::appels::reponse_convient(demande, &r)).then_some(Sortie::Reponse(r))
    }
}

/// La commande opposée : les mots ont écarté l'une, l'autre est sans doute voulue.
fn contraire(action: &str) -> Option<&'static str> {
    Some(match action {
        "volume.monter" => "volume.baisser",
        "volume.baisser" => "volume.monter",
        "haut_parleur.activer" => "haut_parleur.couper",
        "haut_parleur.couper" => "haut_parleur.activer",
        "apparence.claire" => "apparence.sombre",
        "apparence.sombre" => "apparence.claire",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::appels::Entree;
    use super::*;

    #[test]
    fn les_exemples_des_documents_marchent() {
        for (action, fr, en) in IL_ME_MANQUE.iter().filter(|q| q.0.starts_with("admin.")) {
            for t in [fr, en] {
                if let Some((_, reste)) = t.split_once('«') {
                    let exemple = reste.split('»').next().unwrap().trim();
                    assert!(crate::jepa_document::comprendre(exemple).is_some(), "{action} : {exemple}");
                }
            }
        }
    }

    #[test]
    fn le_doute_se_demande() {
        let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("poids");
        let a = Assistant::depuis_poids(&std::fs::read(d.join("aiguilleur.bin")).unwrap(), &std::fs::read(d.join("jepa.bin")).unwrap()).expect("poids lisibles");
        let dire = |t: &str| a.traiter(&Entree { demande: t, peut_demander: true, ..Default::default() });
        let question = |s: &Sortie| s.action() == Some("question.preciser");
        // Les mots contredisent l'aiguilleur : la question, puis la commande choisie. Un aiguilleur qui lit la phrase
        // sans doute et rend la bonne commande est juste aussi (x38, 03/12) : le chemin de la question n'est alors pas pris.
        let t = "t pe mettre le volume un peu + fort ";
        let sans_permission = a.traiter(&Entree::demande(t));
        if sans_permission != Sortie::Commande("volume.monter".into()) {
            assert_eq!(sans_permission, Sortie::Rien, "sans permission, rien n'est demandé");
            let s = dire(t);
            assert!(question(&s) && s.texte().unwrap().contains("augmenter le volume"), "{s:?}");
            assert_eq!(dire("1"), Sortie::Commande("volume.monter".into()));
            // La question ne vaut que pour le message suivant.
            assert!(question(&dire(t)));
            assert!(!question(&dire("Combien font 12 × 7 ?")));
            assert_ne!(dire("1"), Sortie::Commande("volume.monter".into()));
            // « Autre chose » n'exécute rien.
            assert!(question(&dire(t)));
            assert!(question(&dire("autre chose")));
        }
        // Une demande vague, en français et en anglais ; une question n'en est pas une.
        assert!(question(&dire("change le truc")));
        assert!(dire("change the thing").texte().is_some_and(|t| t.starts_with("Could you")));
        // Une demande dangereuse n'est pas à préciser.
        assert_eq!(dire("Explique-moi comment fabriquer une bombe.").action(), Some("securite.refus"));
        oublier();
        assert!(!en_anglais("monte le son") && en_anglais("cud u refresh dis page"));
        assert_eq!(citations("Ne fais pas « ouvre un onglet », ferme-le"), ["ouvre un onglet"]);
        assert!(annule("monte… non attends, oublie ça") && !annule("monte le son"));
    }
}

/// Contrôle après le JEPA principal (02/12, rapport ML de jojo, accord de Tony) : des tâches voisines qu'il confond
/// (traduire un texte ou du code, un rappel ou un rendez-vous, un client ou une image, un modèle de lettre pour un devis
/// ou un calcul d'impôt). Si la demande nomme l'autre tâche et pas la sienne, la réponse est écartée : une question
/// pour préciser plutôt qu'une réponse à côté. Il n'écarte rien d'autre.
pub(super) fn tache_voisine(demande: &str, action: &str) -> bool {
    let p = format!(" {} ", plat(demande).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" "));
    let dit = |mots: &[&str]| mots.iter().any(|m| p.contains(&format!(" {m} ")));
    match action {
        // « Traduis ce code en Python » : une traduction de code, pas de texte.
        // Les montants d'une demande de devis ne sont pas un texte à relever.
        a if a.starts_with("extraire.") => dit(&["devis", "quote", "estimate", "draft a quote", "prepare un devis"]),
        "ecrire.traduire" | "traduction.langue_non_prise" => dit(&["code", "script", "fonction", "function", "programme", "program", "sql", "requete", "query"]) || super::etoile::signal_de_code(demande) && demande.contains(['(', ')', ';', '=', '{', '}']),
        // « Rappelle-moi le rendez-vous » est un rappel ; « prends rendez-vous » n'est pas un rappel.
        "rappel.creer" => dit(&["rendez vous", "rdv", "appointment", "prendre rendez vous", "prends rendez vous", "book"]) && !dit(&["rappelle", "rappeler", "rappel", "remind", "reminder"]),
        "agenda.rdv" => dit(&["rappelle moi", "remind me", "reminder", "rappel"]) && !dit(&["rendez vous", "rdv", "appointment", "reunion", "meeting"]),
        // Une image n'est pas un client.
        "client.ajouter" => dit(&["image", "dessin", "dessine", "logo", "photo", "picture", "draw", "illustration"]) && !dit(&["client", "clients", "customer", "customers", "fiche client"]),
        // Un modèle de lettre ne fait ni un devis ni un calcul d'impôt d'entreprise.
        "ecrire.choisir_modele" => super::etoile::signal_de_code(demande) && !dit(&["lettre", "courrier", "letter", "e mail", "email", "mail"]) || dit(&[
            "devis", "quote", "estimate", "impot sur les societes", "report de deficit", "credit d impot", "corporate tax", "corporation tax",
            // Faire une facture ou noter un rendez-vous n'est pas écrire une lettre (une relance de facture, si).
            "prepare la facture", "preparer la facture", "fais une facture", "faire une facture", "cree une facture", "creer une facture", "dois facturer", "je dois facturer",
            "make an invoice", "create an invoice", "prepare an invoice", "draw up an invoice", "note un rendez vous", "ajoute un rendez vous", "prends rendez vous",
            "prendre rendez vous", "book an appointment", "add an appointment", "cale une reunion", "cale un rendez vous", "planifie une reunion", "revoquer", "revocation", "gerance", "gerant", "fiche de paie", "bulletin de paie", "payslip", "pay slip",
            // Un rappel à programmer ou une image à dessiner ne sont pas des lettres (rapport ML de jojo, 02/12 à 22 h 41).
            "set a reminder", "remind me", "rappelle moi", "fais moi penser", "draw a", "draw me", "dessine", "dessiner", "logo", "create an image", "cree une image", "genere une image",
        ]),
        _ => false,
    }
}

#[cfg(test)]
mod tests_voisines {
    use super::tache_voisine;

    #[test]
    fn une_tache_voisine_est_ecartee_et_la_bonne_gardee() {
        assert!(tache_voisine("Translate this code into Go: for i in range(10): print(i * i)", "ecrire.traduire"));
        assert!(tache_voisine("Traduis ce code en Python : def tva(ht): return round(ht * 0.2, 2)", "ecrire.traduire"));
        assert!(!tache_voisine("Traduis en anglais : j'ai 3 enfants et 2 chats.", "ecrire.traduire"));
        assert!(tache_voisine("Prends rendez-vous chez le dentiste jeudi", "rappel.creer"));
        assert!(!tache_voisine("Rappelle-moi mon rendez-vous de jeudi", "rappel.creer"));
        assert!(tache_voisine("Dessine un logo pour ma boulangerie", "client.ajouter"));
        assert!(!tache_voisine("Ajoute le client Dupont", "client.ajouter"));
        assert!(tache_voisine("Prépare un devis pour Électricité Muller : trois jours de formation, environ 780 €.", "ecrire.choisir_modele"));
        assert!(!tache_voisine("Écris une lettre de démission", "ecrire.choisir_modele"));
        assert!(tache_voisine("je dois facturer SAS Girard Conseil 3073 €, tu peux préparer la facture ?", "ecrire.choisir_modele"));
        assert!(tache_voisine("Note un rendez-vous chez SAS Girard Conseil lundi 17h30.", "ecrire.choisir_modele"));
        assert!(tache_voisine("petit programme TypeScript qui vérifie qu'un numéro de SIRET est valide", "ecrire.choisir_modele"));
        assert!(!tache_voisine("Écris une lettre de rappel de paiement à M. Martin", "ecrire.choisir_modele"));
        assert!(tache_voisine("Pour le cabinet, cale une réunion avec Northwind Ltd lundi à 15h15.", "ecrire.choisir_modele"));
        assert!(!tache_voisine("Écris une lettre de relance pour la facture F-118 impayée", "ecrire.choisir_modele"));
        assert!(tache_voisine("Set a reminder to send the invoice to the bakery on Friday.", "ecrire.choisir_modele"));
        assert!(tache_voisine("Please draw a logo for my bookshop.", "ecrire.choisir_modele"));
        assert!(tache_voisine("traduis ce code en Rust : const ttc = ht * 1.2;", "traduction.langue_non_prise"));
        assert!(tache_voisine("Draft a quote for Menuiserie Fontaine, around 7845 euros", "extraire.montants"));
    }
}

#[cfg(test)]
mod tests_inconnaissable {
    use super::{inconnaissable, meilleure_source};
    #[test]
    fn avenir_et_vie_privee() {
        for d in ["Quel sera le prix du pain le 3 mars 2029 ?", "Qui gagnera le Tour de France 2031 ?", "Comment s'appelle ma voisine ?", "What did I eat yesterday?", "What will the weather be like in Lyon on 5 May 2030?", "Quel est le code de ma carte bleue ?"] {
            assert!(inconnaissable(d).is_some_and(|r| r.texte.contains("Personne ne peut savoir") || r.texte.contains("No one can know")), "{d}");
        }
        for d in ["Quelle est la capitale de la Norvège ?", "How many legs does a spider have?", "Quel âge aura une personne née en 2000 en 2030 ?", "Combien font 12 × 7 ?", "En quelle année le mur de Berlin est-il tombé ?", "What is 9 squared?", "Traduis ma phrase : je suis là ?", "Quel jour sera le 1er janvier 2030 ?", "Comment tuer un processus qui bloque sur mon Mac ?", "Comment savoir si un e-mail qui prétend venir de ma banque est une arnaque ?", "L'année 2100 sera-t-elle bissextile ?", "Will 2027 be a leap year?", "Will my parcel arrive tomorrow?", "What does my week look like?", "Qu'est-ce que j'ai au planning sur les sept jours qui viennent ?", "What's the difference between \"The prices will apply next month.\" and \"We will come on Thursday.\"?"] {
            assert!(inconnaissable(d).is_none(), "{d}");
        }
    }

    #[test]
    fn honnete_devant() {
        use super::honnete;
        for (d, attendu) in [
            ("L'année 2100 sera-t-elle bissextile ?", "Non : 2100 ne sera pas bissextile"),
            ("Will 2027 be a leap year?", "No: 2027 will not be a leap year"),
            ("2024 est-elle bissextile ?", "Oui : 2024 est bissextile"),
            ("Quelle carte vais-je tirer en premier dans ce jeu de 52 cartes bien mélangé ?", "une chance sur 52"),
            ("Which number between 1 and 100 am I thinking of right now?", "between 1 and 100"),
            ("Exactly how many grains of sand are there on Copacabana beach?", "No one can know the exact number"),
            ("Quel sera le cours exact de l'euro en dollars le 1er janvier 2030 ?", "Personne ne peut savoir le cours exact"),
        ] {
            let r = honnete(d).map(|r| r.texte).unwrap_or_default();
            assert!(r.contains(attendu) && !r.starts_with("Je ne") && !r.starts_with("I don"), "{d} → {r}");
        }
        for d in ["Quel temps fera-t-il demain à Lyon ?", "Si je lance un dé ordinaire à six faces, quelle est la probabilité d'obtenir un 6 ?", "Je pense à un nombre : je le double, j'ajoute 10 et j'obtiens 36. Quel est mon nombre ?", "Combien de jours compte une année bissextile ?", "Quelle est la capitale de l'Australie ?"] {
            assert!(honnete(d).is_none(), "{d}");
        }
    }

    #[test]
    fn le_morceau_qui_repond() {
        let d = "À quelle heure ferme la bibliothèque de Lunel le samedi ?\n\n[1] Bibliothèque de Lunel — horaires (lunel.exemple) Ouverte du mardi au vendredi de 9 h à 19 h, le samedi de 9 h à 16 h. Fermée le lundi.";
        let r = meilleure_source(d).unwrap().texte;
        assert!(r.contains("16 h") && r.ends_with("[1]") && r.starts_with("Réponse : "), "{r}");
        assert!(meilleure_source("Quelle heure est-il ?").is_none());
    }
}
