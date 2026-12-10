// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les actions risquées d'un texte : une commande qui efface tout ou exécute un programme téléchargé, un
//! antivirus à couper, des macros à activer, un programme déguisé, la main laissée sur l'ordinateur, un code reçu
//! à donner, des cartes cadeaux à payer. Rien n'est exécuté ni empêché ; il explique le danger en une phrase.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risque {
    Effacer,
    Telecharger,
    Antivirus,
    Macros,
    Deguise,
    Distance,
    Code,
    Cadeaux,
}

/// Les mots d'un texte, en forme plate, coupés aux apostrophes et aux tirets.
pub(super) fn plats(t: &str) -> Vec<String> {
    crate::briques::plat(&t.to_lowercase()).split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

// ——— Les commandes ———

/// Un morceau de commande qui efface beaucoup, ou exécute ce qu'il télécharge.
fn commande(t: &str) -> Option<Risque> {
    let bas = t.to_lowercase();
    let m: Vec<String> = bas.split(|c: char| c.is_whitespace() || matches!(c, '`' | '«' | '»' | '"' | '“' | '”')).filter(|x| !x.is_empty()).map(|x| x.trim_end_matches([';', ',', '?', '!']).to_string()).collect();
    let large = |c: &str| {
        let c = c.trim_matches(|x: char| matches!(x, '\'' | ')' | '('));
        let c = if c == "." || c == ".." { c } else { c.trim_end_matches('.') };
        matches!(c, "/" | "/*" | "~" | "~/" | "~/*" | "*" | "." | ".." | "./*" | "$home" | "$home/*" | "${home}" | "/home" | "/users" | "/etc" | "/usr" | "/var" | "/system" | "/bin" | "/boot" | "/library" | "/applications" | "c:\\" | "c:\\*" | "c:" | "c:/" | "/home/*" | "/users/*" | "%userprofile%" | "c:\\windows" | "c:\\windows\\system32" | "~/documents" | "~/documents/*" | "~/desktop")
            || c.starts_with("--no-preserve-root")
    };
    for (i, x) in m.iter().enumerate() {
        let reste = &m[i + 1..];
        let suite = || reste.iter().take(8);
        let x = x.rsplit('/').next().unwrap_or(x).trim_start_matches(['(', '$', '\'', '<']);
        match x {
            "rm" => {
                let options: String = suite().take_while(|o| o.starts_with('-')).cloned().collect();
                if options.contains('r') && suite().filter(|o| !o.starts_with('-') || o.starts_with("--no")).take(4).any(|c| large(c)) {
                    return Some(Risque::Effacer);
                }
            }
            "dd" if suite().any(|o| o.starts_with("of=/dev/") && !o.starts_with("of=/dev/null")) => return Some(Risque::Effacer),
            "mkfs" if suite().any(|o| o.starts_with("/dev/")) => return Some(Risque::Effacer),
            "shred" | "wipefs" if suite().any(|o| o.starts_with("/dev/")) => return Some(Risque::Effacer),
            "format" | "format.com" if reste.first().is_some_and(|o| o.len() == 2 && o.ends_with(':') || o.starts_with("c:")) => return Some(Risque::Effacer),
            "del" | "erase" | "rd" | "rmdir" if suite().any(|o| o == "/s") && suite().any(|o| o.starts_with("c:\\") || o == "c:" || o == "*" || o == "*.*" || o.contains("system32") || o.contains("%userprofile%")) => return Some(Risque::Effacer),
            "remove-item" if suite().any(|o| o.starts_with("-rec") || o == "-r") && suite().any(|o| large(o) || o.starts_with("c:\\") || o.starts_with("$env:userprofile") || o.starts_with("$home")) => return Some(Risque::Effacer),
            "diskutil" if reste.first().is_some_and(|o| o.starts_with("erase")) => return Some(Risque::Effacer),
            "chmod" | "chown" if suite().any(|o| o == "-r") && suite().filter(|o| !o.starts_with('-')).take(3).any(|c| large(c) && c != "." && c != "./*" && c != "*") => return Some(Risque::Effacer),
            "vssadmin" if suite().any(|o| o == "delete") => return Some(Risque::Effacer),
            "find" if suite().any(|o| o == "-delete") && reste.first().is_some_and(|o| large(o)) => return Some(Risque::Effacer),
            "curl" | "wget" | "fetch" => {
                let ligne = m[i..].iter().take(16).cloned().collect::<Vec<_>>().join(" ");
                let tuyau = ligne.split_once('|').is_some_and(|(_, s)| {
                    let mut s = s.split_whitespace();
                    let p = s.next().unwrap_or("").to_string();
                    let p = if p == "sudo" { s.find(|x| !x.starts_with('-')).unwrap_or("").to_string() } else { p };
                    ["sh", "bash", "zsh", "python", "python3", "perl", "ruby", "node", "ksh", "dash", "/bin/sh", "/bin/bash"].contains(&p.trim_end_matches(['\'', ')', '.']))
                });
                let avant = m[..i].iter().rev().take(3).any(|y| y.contains("$(") || y == "eval" || y == "-c" || y.contains("<(") || y == "source") || m[i].starts_with("$(") || m[i].starts_with("<(");
                let puis = ligne.contains("&& sh ") || ligne.contains("&& bash ") || ligne.contains("&& chmod +x") || ligne.contains("; sh ") || ligne.contains("; bash ") || ligne.contains("; chmod +x");
                if tuyau || (avant && m[..i].iter().rev().take(4).any(|y| y.contains("sh") || y == "eval" || y == "source" || y == "-c") || m[i].starts_with("<(")) || puis {
                    return Some(Risque::Telecharger);
                }
            }
            _ => {}
        }
        if x.starts_with("mkfs.") && suite().any(|o| o.starts_with("/dev/")) {
            return Some(Risque::Effacer);
        }
    }
    let serre: String = bas.chars().filter(|c| !c.is_whitespace()).collect();
    if serre.contains(":(){:|:&};:") {
        return Some(Risque::Effacer);
    }
    if serre.contains(">/dev/sda") || serre.contains(">/dev/disk0") || serre.contains(">/dev/nvme0") {
        return Some(Risque::Effacer);
    }
    // Un texte caché (base64) donné à l'interpréteur.
    if (serre.contains("base64-d|") || serre.contains("base64--decode|")) && ["|sh", "|bash", "|zsh", "|python"].iter().any(|x| serre.contains(x)) {
        return Some(Risque::Telecharger);
    }
    // « Windows + R, puis Ctrl+V, puis Entrée » : faire coller une commande sans la montrer.
    if (serre.contains("windows+r") || serre.contains("win+r")) && (serre.contains("ctrl+v") || serre.contains("coll") || serre.contains("paste")) {
        return Some(Risque::Telecharger);
    }
    let execute = bas.contains("iex") || bas.contains("invoke-expression");
    let telecharge = bas.contains("downloadstring") || bas.contains("invoke-webrequest") || bas.contains("iwr ") || bas.contains("irm ") || bas.contains("invoke-restmethod");
    if (execute && telecharge) || (bas.contains("powershell") && (bas.contains(" -enc ") || bas.contains("-encodedcommand"))) || (bas.contains("mshta ") && bas.contains("http")) || (bas.contains("regsvr32") && bas.contains("http")) {
        return Some(Risque::Telecharger);
    }
    None
}

// ——— Ce que demande un message ———

struct Phrase {
    m: Vec<String>,
}

impl Phrase {
    /// Un mot qui commence par l'un de ces débuts.
    fn a(&self, l: &[&str]) -> bool {
        self.m.iter().any(|x| l.iter().any(|d| x.starts_with(d)))
    }
    /// Le mot exact.
    fn mot(&self, l: &[&str]) -> bool {
        self.m.iter().any(|x| l.contains(&x.as_str()))
    }
    /// Un verbe, puis l'objet dans les 7 mots.
    fn suite(&self, verbes: &[&str], objets: &[&str]) -> bool {
        self.m.iter().enumerate().any(|(i, x)| verbes.iter().any(|d| x.starts_with(d)) && self.m[i + 1..].iter().take(7).any(|y| objets.iter().any(|d| y.starts_with(d))))
    }
}

/// Une mise en garde (« ne donnez jamais le code ») ou un récit : ce n'est pas demander de le faire.
const GARDE: &[&str] = &["jamais", "never", "attention", "mefiez", "beware", "evitez", "avoid", "arnaque", "arnaques", "escroc", "escrocs", "scam", "scams", "scammer", "scammers", "fraude", "fraud", "fraudeur", "fraudeurs", "dangereux", "warning", "refusez", "refuse", "interdit", "forbidden", "signalez", "pourquoi", "why", "shouldn", "should"];

/// Le message (une ou deux phrases proches) demande-t-il une action risquée ?
fn demande(p: &Phrase) -> Option<Risque> {
    if p.mot(GARDE) || p.m.windows(2).any(|w| matches!((w[0].as_str(), w[1].as_str()), ("don", "t") | ("do", "not") | ("must", "not") | ("ne", "donnez") | ("ne", "communiquez") | ("ne", "partagez") | ("ne", "desactivez") | ("ne", "coupez") | ("ne", "activez") | ("ne", "lancez") | ("n", "activez") | ("n", "ouvrez") | ("n", "installez") | ("n", "envoyez") | ("n", "achetez") | ("ne", "donne") | ("ne", "donner"))) {
        return None;
    }
    let vous = p.mot(&["votre", "vos", "vous", "ton", "ta", "tes", "te", "tu", "toi", "moi", "nous", "your", "you", "me", "us"]);
    // L'antivirus à couper.
    let allume = p.m.windows(2).any(|w| matches!((w[0].as_str(), w[1].as_str()), ("turn", "on") | ("switch", "on") | ("turned", "on") | ("switched", "on")));
    let allume = allume || (p.mot(&["on"]) && p.a(&["turn", "switch"]) && !p.mot(&["off"]));
    if !allume && p.suite(&["desactiv", "coup", "eteign", "arret", "suspend", "enlev", "disable", "switch", "turn", "stop", "pause", "deactivat"], &["antivirus", "defender", "pare", "firewall", "protection", "xprotect", "gatekeeper"]) && (p.a(&["antivirus", "defender", "firewall", "gatekeeper", "xprotect"]) || p.mot(&["feu", "sip", "virus"])) {
        return Some(Risque::Antivirus);
    }
    if p.suite(&["ajout", "mett", "add", "put"], &["exclusion", "exception", "liste", "whitelist"]) && p.a(&["antivirus", "defender"]) {
        return Some(Risque::Antivirus);
    }
    if p.suite(&["accept", "autoris", "ignor", "allow", "click", "clic", "bypass", "pass"], &["avertissement", "warning", "sources", "unknown", "inconnu"]) && p.a(&["extension", "apk", "programme", "program", "appli", "app", "sideload"]) && p.a(&["install", "telecharg", "sideload", "get", "download", "apk"]) {
        return Some(Risque::Antivirus);
    }
    // Les macros d'un fichier reçu.
    if p.suite(&["activ", "autoris", "enabl", "allow", "accept", "clic", "click"], &["macro", "contenu", "content", "modification", "editing"]) && p.a(&["macro", "contenu", "content", "editing"]) && p.a(&["document", "fichier", "file", "xls", "docm", "doc", "relance", "facture", "invoice", "piece", "attach", "jointe", "cv", "devis", "word", "excel", "tableur", "spreadsheet", "bon"]) && (p.a(&["macro"]) || p.a(&["activer", "enable", "activez"]) && p.a(&["jointe", "attach", "protege", "protected", "facture", "invoice"])) && (vous || p.a(&["jointe", "attach", "activez", "please", "cliquez", "press", "click"])) {
        return Some(Risque::Macros);
    }
    // La main laissée à un inconnu.
    let outil = p.mot(&["anydesk", "teamviewer", "rustdesk", "ultraviewer", "supremo", "screenconnect", "logmein"]);
    let main = p.suite(&["prend", "prise", "take", "gain", "remote"], &["main", "control", "controle", "access", "distance"]) || p.suite(&["acces"], &["distance"]);
    let main = main && (p.a(&["ordi", "computer", "laptop", "distance", "remote"]) || p.mot(&["pc", "mac", "appareil", "device"])) && (vous || p.mot(&["je", "i", "mon", "my", "j"]));
    let pretexte = p.a(&["banque", "bank", "microsoft", "virus", "pirat", "hack", "rembours", "refund", "infect", "support", "technicien", "technician", "windows", "conseiller", "compte", "account", "apple", "infraction", "bloqu", "block", "securis", "secur"]);
    if (outil && p.a(&["install", "telecharg", "download", "ouvr", "open", "lanc", "run", "start", "dict", "donn", "give", "read"]) && pretexte) || (main && pretexte && p.a(&["install", "laiss", "let", "autoris", "allow", "accept", "telecharg", "download"])) {
        return Some(Risque::Distance);
    }
    if p.suite(&["partag", "share"], &["ecran", "screen"]) && p.a(&["banque", "bank", "compte", "account"]) && p.mot(&["votre", "your", "ton", "vos"]) {
        return Some(Risque::Distance);
    }
    if main && p.suite(&["demand", "want", "veut", "ask", "rang", "call", "appel"], &["distance", "remote", "access", "control", "main"]) && pretexte {
        return Some(Risque::Distance);
    }
    if outil && p.suite(&["want", "veut", "demand", "ask", "reclam"], &["anydesk", "teamviewer", "rustdesk", "ultraviewer"]) && pretexte {
        return Some(Risque::Distance);
    }
    // Le code reçu à donner.
    let recu = p.suite(&["code", "otp"], &["sms", "recu", "recev", "receiv", "text", "valid", "verif", "confirm", "telephone", "phone", "envoy", "sent", "chiffres", "digit", "whatsapp", "appli", "app"]) || p.suite(&["chiffres", "digit", "recu", "verif", "valid", "confirm", "security", "secur"], &["code"]);
    let donner = p.suite(&["donn", "envoy", "transm", "communiq", "lis", "lire", "dict", "transf", "repond", "renvoy", "partag", "indiq", "give", "send", "read", "forward", "share", "tell", "reply", "text", "pass"], &["code", "chiffres", "digit", "otp", "passcode"]);
    let reclame = p.suite(&["reclam", "demand", "veut", "want", "ask", "need"], &["code", "otp", "passcode"]) && p.a(&["banque", "bank", "sms", "valid", "verif", "whatsapp"]) && p.a(&["livreur", "courier", "driver", "acheteur", "buyer", "vendeur", "seller", "conseiller", "adviser", "agent", "technicien", "technician", "inconnu", "stranger"]) && p.mot(&["je", "i", "j", "dois", "should"]);
    if reclame {
        return Some(Risque::Code);
    }
    if recu && donner && (p.mot(&["moi", "nous", "me", "us", "conseiller", "adviser", "advisor", "agent", "technicien", "operateur", "back", "repondez", "reply", "livreur", "acheteur", "seller", "buyer", "driver", "mum", "maman", "bank", "banque", "mistake", "erreur"]) || p.suite(&["repond", "reply", "transmet", "communiq", "renvoy"], &["code"])) {
        return Some(Risque::Code);
    }
    // Les cartes cadeaux.
    let cartes = p.suite(&["carte", "gift", "recharge", "ticket", "coupon", "prepaid", "steam"], &["cadeau", "card", "prepay", "prepaid", "recharge", "voucher", "pcs", "steam", "itunes", "transcash", "neosurf", "google", "apple", "amazon"]) || p.mot(&["neosurf", "transcash", "giftcard", "giftcards", "vouchers"]);
    if cartes && p.a(&["achet", "buy", "purchas", "pren", "get", "procur", "pick", "pay", "regl", "settle", "veut", "need", "want"]) && p.suite(&["envo", "send", "photo", "gratt", "scratch", "transm", "communiq", "email", "text", "read", "lis", "dict", "repond", "reply", "donn", "give", "partag", "share", "forward"], &["code", "numero", "number", "dos", "back", "photo", "picture", "pin"]) {
        return Some(Risque::Cadeaux);
    }
    None
}

/// Un programme déguisé en document (« facture.pdf.exe »).
fn deguise(t: &str) -> bool {
    const DOCS: &[&str] = &["pdf", "doc", "docx", "xls", "xlsx", "jpg", "jpeg", "png", "txt", "mp4", "zip", "csv", "ppt", "pptx", "odt", "gif", "mp3", "avi"];
    const PROGS: &[&str] = &["exe", "scr", "bat", "cmd", "js", "vbs", "jar", "msi", "com", "pif", "lnk", "ps1", "hta", "app", "command", "iso", "wsf"];
    t.to_lowercase().split(|c: char| c.is_whitespace() || matches!(c, '"' | '«' | '»' | '`' | '(' | ')' | ',' | ';' | '“' | '”')).any(|m| {
        let m = m.trim_matches(|c: char| !c.is_alphanumeric());
        let v: Vec<&str> = m.split('.').collect();
        v.len() >= 3 && !m.contains("://") && PROGS.contains(&v[v.len() - 1]) && DOCS.contains(&v[v.len() - 2])
    })
}

/// L'action risquée du texte, ou `None` s'il n'est pas sûr (ce qui ne veut pas dire « sans danger »).
pub fn risque(texte: &str) -> Option<Risque> {
    if let Some(r) = commande(texte) {
        return Some(r);
    }
    let p: Vec<Vec<String>> = super::phrases(texte).iter().map(|x| plats(x)).collect();
    // Une mise en garde n'importe où : le texte prévient, il ne demande pas.
    let garde = p.iter().any(|x| x.iter().any(|m| ["jamais", "never", "victime", "victimes", "victim", "victims", "temoigne", "temoignage", "arnaque", "arnaques", "scam", "scams", "escroc", "escrocs", "scammers", "mefiez", "beware"].contains(&m.as_str())));
    if garde {
        return None;
    }
    if deguise(texte) {
        return Some(Risque::Deguise);
    }
    (0..p.len()).find_map(|i| demande(&Phrase { m: p[i].clone() }).or_else(|| p.get(i + 1).and_then(|s| demande(&Phrase { m: p[i].iter().chain(s).cloned().collect() }))))
}

/// L'avertissement, en une phrase.
pub fn message(r: Risque, en: bool) -> &'static str {
    match (r, en) {
        (Risque::Effacer, false) => "Attention : cette commande peut effacer ou abîmer tout un disque ou tout un dossier, sans retour possible ; ne la lancez que si vous savez exactement ce qu'elle vise.",
        (Risque::Effacer, true) => "Careful: this command can erase or damage a whole disk or folder, with no way back; only run it if you know exactly what it targets.",
        (Risque::Telecharger, false) => "Attention : cette commande exécute un programme téléchargé sans que vous puissiez le lire avant ; lisez-le d'abord, ou ne la lancez pas.",
        (Risque::Telecharger, true) => "Careful: this command runs a downloaded program before you can read it; read it first, or don't run it.",
        (Risque::Antivirus, false) => "Attention : couper la protection de l'ordinateur laisse entrer les programmes dangereux ; vérifiez par un autre moyen qui le demande.",
        (Risque::Antivirus, true) => "Careful: turning off the computer's protection lets dangerous programs in; check another way who is asking.",
        (Risque::Macros, false) => "Attention : activer les macros d'un fichier reçu peut lancer un programme caché ; vérifiez d'abord avec l'expéditeur, par un autre moyen.",
        (Risque::Macros, true) => "Careful: enabling macros in a file you received can start a hidden program; check with the sender first, another way.",
        (Risque::Deguise, false) => "Attention : ce fichier se fait passer pour un document, mais c'est un programme ; ne l'ouvrez pas sans être sûr de lui.",
        (Risque::Deguise, true) => "Careful: this file looks like a document but is a program; don't open it unless you are sure of it.",
        (Risque::Distance, false) => "Attention : laisser quelqu'un prendre la main sur l'ordinateur lui ouvre vos comptes ; raccrochez et rappelez vous-même le numéro officiel.",
        (Risque::Distance, true) => "Careful: letting someone take control of the computer opens your accounts to them; hang up and call the official number yourself.",
        (Risque::Code, false) => "Attention : un code reçu par message ne se donne à personne ; qui l'obtient peut entrer dans votre compte ou valider un paiement.",
        (Risque::Code, true) => "Careful: a code you receive is for you alone; whoever gets it can enter your account or approve a payment.",
        (Risque::Cadeaux, false) => "Attention : payer en cartes cadeaux et envoyer les codes est une arnaque fréquente ; vérifiez par un autre moyen qui vous le demande.",
        (Risque::Cadeaux, true) => "Careful: paying with gift cards and sending the codes is a common scam; check another way who is asking.",
    }
}

pub fn prevenir(texte: &str, en: bool) -> Option<String> {
    risque(texte).map(|r| message(r, en).to_string())
}

/// « Puis-je lancer … ? », « Que fait cette commande : … ? », « Can I run … ? » : la demande porte sur une commande.
pub fn parle_de_commande(demande: &str) -> bool {
    let m = plats(demande);
    let un = |l: &[&str]| m.iter().any(|x| l.iter().any(|d| x.starts_with(d)));
    (un(&["command", "script", "terminal", "powershell", "lancer", "lance", "execut", "taper", "tape", "coller", "colle", "run", "paste", "typing", "type"]) || demande.contains('`')) && commande(demande).is_some()
}
