// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! « J'ai cliqué sur un lien bizarre, que faire ? » : les bons gestes après une arnaque, en français (France) et en
//! anglais (Royaume-Uni, États-Unis). Des faits relus le 1/12/2026 sur cybermalveillance.gouv.fr,
//! police-nationale.interieur.gouv.fr, reportfraud.police.uk, gov.uk, ofcom.org.uk et consumer.ftc.gov.

use super::actions::plats;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cas {
    Lien,
    MotDePasse,
    Carte,
    Argent,
    Code,
    Logiciel,
    Compte,
    Identite,
}

impl Cas {
    pub fn nom(self) -> &'static str {
        match self {
            Cas::Lien => "lien",
            Cas::MotDePasse => "motdepasse",
            Cas::Carte => "carte",
            Cas::Argent => "argent",
            Cas::Code => "code",
            Cas::Logiciel => "logiciel",
            Cas::Compte => "compte",
            Cas::Identite => "identite",
        }
    }
}

/// Ce qu'on fait d'un texte, ou une question générale : pas une victime qui demande de l'aide.
const AUTRE: &[&str] = &["traduis", "traduire", "traduction", "translate", "resume", "resumer", "summarize", "summarise", "corrige", "corriger", "reformule", "rewrite", "ecris", "redige", "write", "draft", "histoire", "story", "roman", "novel", "poeme", "poem", "scenario", "personnage", "character", "film", "movie", "exposé", "expose", "essay", "conjugue", "eviter", "avoid", "prevenir", "prevent", "reconnaitre", "recognize", "recognise", "spot", "definition", "imagine", "exemple", "example", "dissertation", "classe", "classify", "invente"];

/// La situation d'une victime, lue dans ses mots ; `None` au moindre doute.
pub fn situation(demande: &str) -> Option<Cas> {
    let d = demande.trim();
    let m = plats(d);
    if m.len() < 4 || m.len() > 45 || m.iter().take(6).any(|x| AUTRE.contains(&x.as_str())) || m.iter().any(|x| ["traduis", "translate", "resume", "summarize", "eviter", "avoid", "histoire", "story", "personnage", "character", "lettre", "letter", "rediger", "redige"].contains(&x.as_str())) {
        return None;
    }
    let un = |l: &[&str]| m.iter().any(|x| l.iter().any(|d| x.starts_with(d)));
    let mot = |l: &[&str]| m.iter().any(|x| l.contains(&x.as_str()));
    let suite = |a: &[&str], b: &[&str], n: usize| m.iter().enumerate().any(|(i, x)| a.iter().any(|d| x.starts_with(d)) && m[i + 1..].iter().take(n).any(|y| b.iter().any(|d| y.starts_with(d))));
    // Raconté par la victime (ou pour un proche), au passé : « j'ai… », « I clicked… », « on m'a… ».
    let moi = mot(&["j", "jai", "je", "me", "m", "mon", "ma", "mes", "moi", "jme", "i", "my", "ive", "we", "nous", "us"]);
    let proche = mot(&["mere", "pere", "mum", "mom", "dad", "gran", "grandma", "grandpa", "mamie", "papi", "fils", "fille", "mari", "femme", "son", "daughter", "husband", "wife"]);
    // Une intention ou une crainte n'est pas fait : « si je clique », « would happen if I click », « could I have been ».
    if mot(&["si", "if", "faut", "peut", "pourrait", "could", "would", "might", "presque", "almost", "nearly", "failli"]) || suite(&["n", "ne", "didn", "not", "never", "jamais"], &["clique", "click", "donne", "give", "paye", "paid", "repondu", "replied", "ouvert", "opened"], 3) && !suite(&["not", "pas"], &["real", "vrai", "my"], 3) {
        return None;
    }
    let faux = un(&["arnaq", "escro", "phish", "hamec", "scam", "fraud", "faux", "fausse", "fake", "bizarre", "weird", "dodgy", "fishy", "suspect", "suspicious", "louche", "chelou", "pirat", "hack", "piege", "trap", "douteu", "sketchy", "voleur", "thief", "inconnu", "stranger", "malveill", "sham", "bogus", "bidon", "phony", "brouteur", "virus", "malware", "soutir", "trick", "conned", "hijack", "booby", "disait", "claiming", "pretend", "soi", "crook"])
        || m.windows(2).any(|w| matches!((w[0].as_str(), w[1].as_str()), ("fait", "avoir") | ("got", "played") | ("existe", "pas") | ("doesnt", "exist") | ("t", "exist")))
        || suite(&["pas"], &["vrai", "vraie", "banque"], 3) || suite(&["not", "wasn", "wasnt", "isn"], &["real", "genuine", "legit", "my"], 3) || suite(&["rencontre"], &["internet", "ligne"], 4) || suite(&["met"], &["online"], 2);
    let passe = m.windows(2).any(|w| matches!(w[0].as_str(), "ai" | "jai" | "a" | "avons" | "est" | "viens" | "ont") && w[1].len() > 2) || mot(&["jai"]) || un(&["clicked", "gave", "given", "paid", "sent", "typed", "entered", "opened", "installed", "downloaded", "tapped", "ran", "approved", "read", "put", "went", "told", "stole", "stolen", "hacked", "hijacked", "shared", "scanned", "filled", "lost", "fell", "got", "let", "bought", "transferred", "wired", "tricked", "signed", "was", "been", "followed", "just", "handed", "replied", "ordered", "opened"]);
    if !passe || !(moi || proche) {
        return None;
    }
    // Rançon : les fichiers pris en otage.
    if suite(&["fichier", "file", "photo", "document", "ordi", "computer"], &["chiffre", "crypt", "encrypt", "lock", "verrouill", "bloqu"], 4) && un(&["ranc", "ransom"]) {
        return Some(Cas::Logiciel);
    }
    const COMPTES: &[&str] = &["compte", "account", "facebook", "instagram", "insta", "boite", "gmail", "messagerie", "mailbox", "whatsapp", "profil", "outlook", "snap", "tiktok", "linkedin"];
    // Un compte pris : « on a piraté mon compte », « my account was hacked », « ce n'est pas moi ».
    let pris = suite(&["pirat", "hack", "vole", "stole", "hijack"], COMPTES, 5) || suite(COMPTES, &["pirat", "hack", "vole", "stolen", "hijack", "compromis", "compromised"], 6);
    let connexion = un(&["connect", "signed", "logged"]) && un(COMPTES) && (suite(&["pas"], &["moi"], 1) || suite(&["wasn", "wasnt", "not"], &["me"], 2));
    let ecrit = suite(&["envoie", "ecrit", "messag", "sending", "writing", "posting", "publie"], &["amis", "contacts", "friends"], 6) && suite(&["avec", "depuis", "from", "with"], COMPTES, 3);
    if (pris || connexion || ecrit) && moi && !un(&["film", "serie"]) && !suite(&["carte", "card"], &["pirat", "hack", "vole", "stolen"], 4) {
        return Some(Cas::Compte);
    }
    // Les papiers.
    let usurpe = suite(&["usurp", "steal", "stole", "vole", "impersonat"], &["identit", "me", "moi"], 4) || suite(&["identit"], &["usurp", "vole", "stolen"], 4) || suite(&["passe", "passer"], &["moi"], 2) && un(&["papier", "nom", "identit"]) || suite(&["loan", "credit", "pret", "compte", "account"], &["nom", "name"], 8) && un(&["signe", "signed", "ouvert", "opened", "taken", "sans"]) && un(&["rien", "nothing", "sans", "without", "never", "jamais"]);
    const PAPIERS: &[&str] = &["identit", "passeport", "passport", "permis", "licence", "license", "secu", "insurance", "selfie"];
    let papiers = faux && (un(PAPIERS) || m.windows(2).any(|w| matches!((w[0].as_str(), w[1].as_str()), ("id", "card") | ("my", "id")))) && un(&["envoy", "sent", "donn", "gave", "file", "photo", "copie", "copy", "scan", "transmis", "handed", "upload"]);
    if usurpe || papiers {
        return Some(Cas::Identite);
    }
    // Des débits inconnus, ou la carte volée.
    let bancaire = mot(&["cb", "card", "visa", "rib", "iban", "cvv", "cryptogramme", "mastercard"]) || suite(&["carte", "coordonnees", "numero", "infos", "donnees"], &["banc", "bleue", "credit"], 4) || suite(&["bank"], &["details", "info", "number"], 2) || suite(&["seize", "sixteen"], &["chiffres", "digit"], 2) || mot(&["carte"]) && un(&["distributeur", "retir", "debit"]);
    if suite(&["paiement", "debit", "achat", "prelevement", "charge", "payment", "transaction", "purchase", "retrait"], &["inconnu", "reconnais", "connais", "recogni"], 7) && (bancaire || un(&["compte", "account", "banque", "bank"])) {
        return Some(Cas::Carte);
    }
    if suite(&["vole", "stole"], &["carte", "card", "cb"], 4) && un(&["retir", "spend", "utilis", "using", "depens", "paye"]) && !un(&["cadeau", "gift", "fidelite"]) {
        return Some(Cas::Carte);
    }
    if !faux {
        return None;
    }
    let donne = un(&["donn", "gave", "given", "envoy", "sent", "communiqu", "lu", "read", "dict", "transmis", "dit", "told", "partag", "shared", "repondu", "replied", "refil", "file", "rentre", "entre", "entered", "saisi", "typed", "mis", "put", "parti", "went", "soutir", "tricked", "rempli", "filled", "tape", "handed", "got", "has"]);
    if un(&["code", "otp", "passcode"]) && donne && !un(&["cadeau", "gift", "barre", "coupon"]) && !bancaire || suite(&["valid", "approv", "confirm"], &["operation", "paiement", "payment", "virement", "transfer", "appli", "app"], 5) {
        return Some(Cas::Code);
    }
    if bancaire && !un(&["cadeau", "gift"]) && (donne || suite(&["a", "has"], &["carte", "card"], 4)) {
        return Some(Cas::Carte);
    }
    if (mot(&["mdp", "password", "passwords", "identifiants", "login", "credentials", "pass", "passe"]) || suite(&["mot"], &["passe"], 2) || suite(&["connecte", "logged", "signed"], &["site", "page", "in"], 6)) && donne || suite(&["logged", "signed"], &["in", "into"], 2) {
        return Some(Cas::MotDePasse);
    }
    if un(&["install", "telecharg", "download", "anydesk", "teamviewer", "logiciel", "software", "programme", "jointe", "attachment", "macro"]) || mot(&["exe", "apk"]) || suite(&["main", "control", "controle", "acces", "access"], &["ordi", "pc", "mac", "computer", "laptop"], 6) {
        return Some(Cas::Logiciel);
    }
    if un(&["vire", "virement", "paye", "paid", "argent", "money", "euros", "pounds", "dollars", "transfer", "wired", "cadeau", "gift", "bitcoin", "crypto", "commande", "ordered", "achete", "bought", "acompte", "deposit", "caution", "economies", "savings", "coupon", "voucher", "mandat"]) || d.contains(['€', '£', '$']) {
        return Some(Cas::Argent);
    }
    if un(&["clique", "click", "lien", "link", "site", "qr", "page"]) && un(&["clique", "click", "ouvert", "opened", "scann", "suivi", "followed", "tape", "tapped", "visit", "went", "appuy", "pressed", "entre"]) {
        return Some(Cas::Lien);
    }
    None
}

/// Les conseils, dans la langue voulue.
pub fn conseils(c: Cas, en: bool) -> String {
    let (titre, gestes): (&str, &[&str]) = match (c, en) {
        (Cas::Lien, false) => ("Vous avez ouvert un lien douteux : le plus souvent rien n'est perdu si vous n'avez rien saisi.", &["Fermez la page, sans rien saisir ni télécharger.", "Si un fichier s'est téléchargé, ne l'ouvrez pas et supprimez-le.", "Si vous avez saisi un mot de passe, changez-le ; si vous avez donné votre carte, appelez votre banque.", "Mettez l'appareil à jour et lancez une analyse antivirus."]),
        (Cas::Lien, true) => ("You opened a suspicious link: most of the time nothing is lost if you typed nothing.", &["Close the page, without typing or downloading anything.", "If a file was downloaded, don't open it and delete it.", "If you typed a password, change it; if you gave your card, call your bank.", "Update the device and run an antivirus scan."]),
        (Cas::MotDePasse, false) => ("Changez ce mot de passe tout de suite.", &["Allez vous-même sur le vrai site (ne repassez pas par le lien) et changez le mot de passe.", "Changez-le partout où vous utilisez le même.", "Activez la double authentification et déconnectez les autres appareils.", "Vérifiez que l'adresse et le téléphone de récupération sont bien les vôtres."]),
        (Cas::MotDePasse, true) => ("Change this password right away.", &["Go to the real site yourself (not through the link) and change the password.", "Change it everywhere you use the same one.", "Turn on two-step verification and sign out the other devices.", "Check that the recovery email and phone are yours."]),
        (Cas::Carte, false) => ("Faites opposition sur la carte tout de suite.", &["Appelez votre banque au numéro écrit au dos de la carte ou dans son appli, et faites opposition.", "Regardez vos comptes et contestez chaque opération que vous n'avez pas faite.", "Signalez la fraude à la carte sur Perceval (service-public), puis portez plainte s'il le faut.", "Méfiez-vous des appels d'un « conseiller » dans les jours qui suivent."]),
        (Cas::Carte, true) => ("Block the card right away.", &["Call your bank on the number on the back of the card or in its app, and block the card.", "Check your accounts and dispute every payment you did not make.", "Be wary of calls from a \"bank adviser\" in the next days."]),
        (Cas::Argent, false) => ("Appelez votre banque tout de suite : un paiement récent peut parfois être arrêté.", &["Demandez l'annulation ou le rappel du virement, ou faites opposition si c'était par carte.", "N'envoyez plus rien, même pour « récupérer » l'argent : c'est souvent une seconde arnaque.", "Gardez les messages, numéros, adresses et reçus, et portez plainte."]),
        (Cas::Argent, true) => ("Call your bank right away: a recent payment can sometimes be stopped.", &["Ask to cancel or recall the transfer, or to block the card if you paid by card.", "Send nothing more, even to \"recover\" the money: that is often a second scam.", "Keep the messages, numbers, addresses and receipts."]),
        (Cas::Code, false) => ("Avec ce code, quelqu'un peut entrer dans votre compte ou valider un paiement : agissez tout de suite.", &["Si le code venait de votre banque, appelez-la au numéro écrit au dos de votre carte.", "Sinon, changez le mot de passe du compte et déconnectez les autres appareils.", "Vérifiez les derniers paiements et les dernières connexions."]),
        (Cas::Code, true) => ("With this code, someone can enter your account or approve a payment: act right away.", &["If the code came from your bank, call it on the number on the back of your card.", "Otherwise, change the account's password and sign out the other devices.", "Check the latest payments and sign-ins."]),
        (Cas::Logiciel, false) => ("Coupez Internet sur cet appareil (wifi ou câble).", &["Désinstallez le programme ou l'outil de prise en main, puis lancez une analyse antivirus complète.", "Depuis un autre appareil, changez vos mots de passe, d'abord la messagerie et la banque.", "Prévenez votre banque si vous avez ouvert vos comptes pendant ce temps.", "En cas de doute, faites vérifier l'appareil avant de vous en resservir."]),
        (Cas::Logiciel, true) => ("Disconnect this device from the internet (wifi or cable).", &["Uninstall the program or remote control tool, then run a full antivirus scan.", "From another device, change your passwords, starting with email and bank.", "Tell your bank if you opened your accounts in the meantime.", "If in doubt, have the device checked before using it again."]),
        (Cas::Compte, false) => ("Reprenez le compte par la page de récupération du vrai site.", &["Utilisez « mot de passe oublié » sur le vrai site, puis changez le mot de passe.", "Déconnectez les autres appareils et activez la double authentification.", "Vérifiez l'adresse et le téléphone de récupération, et les règles de transfert de la messagerie.", "Prévenez vos contacts : on peut leur écrire à votre place."]),
        (Cas::Compte, true) => ("Take the account back through the real site's recovery page.", &["Use \"forgot password\" on the real site, then change the password.", "Sign out the other devices and turn on two-step verification.", "Check the recovery email and phone, and the mailbox forwarding rules.", "Warn your contacts: someone may write to them in your name."]),
        (Cas::Identite, false) => ("Vos papiers peuvent servir à ouvrir un crédit ou un compte à votre nom.", &["Portez plainte et gardez le récépissé.", "Prévenez votre banque, et surveillez vos comptes et votre courrier.", "Gardez toutes les preuves : messages, adresses, documents envoyés."]),
        (Cas::Identite, true) => ("Your papers can be used to open credit or an account in your name.", &["Report it to the police and keep the reference.", "Tell your bank, and watch your accounts and mail.", "Check your credit report for accounts you did not open.", "Keep all the evidence: messages, addresses, documents sent."]),
    };
    let fin = if en {
        "Report it — UK: Report Fraud (0300 123 2040, reportfraud.police.uk; in Scotland, 101), texts to 7726, emails to report@phishing.gov.uk. US: ReportFraud.ftc.gov and, for stolen identity, IdentityTheft.gov."
    } else {
        "Signaler et être aidé (France) : 17Cyber (cybermalveillance.gouv.fr), Info Escroqueries 0 805 805 817 (gratuit), SMS au 33700, mails sur signal-spam.fr."
    };
    let liste = gestes.iter().enumerate().map(|(i, g)| format!("{}. {g}", i + 1)).collect::<Vec<_>>().join("\n");
    format!("{titre}\n{liste}\n{fin}")
}
