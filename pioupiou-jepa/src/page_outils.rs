// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Ce que Pioupiou lit lui-même dans la page web ouverte, sans modèle de langage : ses liens,
//! ses traqueurs, qui l'édite, des indices de fiabilité, une vue d'ensemble. Ricuicui lui
//! donne une `VuePage` (adresse, titre, texte lisible, liens, ressources appelées, titres).

/// La page ouverte, telle que Ricuicui la voit.
#[derive(Clone, Debug, Default)]
pub struct VuePage {
    pub url: String,
    pub titre: String,
    /// Le texte lisible, un bloc par ligne.
    pub texte: String,
    /// (texte du lien, adresse complète).
    pub liens: Vec<(String, String)>,
    /// Les adresses des scripts, cadres, images et feuilles que la page appelle.
    pub ressources: Vec<String>,
    /// Les titres de la page (h1, h2).
    pub titres: Vec<String>,
}

/// Ce que la demande veut savoir de la page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutilPage {
    Resumer,
    Liens,
    ViePrivee,
    Qui,
    Fiabilite,
    Analyser,
    /// Décrire le site ou l'entreprise de la page ouverte (ajouté par la session pioupiou Jepa).
    Decrire,
}

impl OutilPage {
    /// L'outil d'une action de l'aiguilleur.
    pub fn depuis_action(action: &str) -> Option<OutilPage> {
        Some(match action {
            "page.resumer" => OutilPage::Resumer,
            "page.liens" => OutilPage::Liens,
            "page.vie_privee" => OutilPage::ViePrivee,
            "site.qui" => OutilPage::Qui,
            "page.verifier" | "securite.site" => OutilPage::Fiabilite,
            "page.analyser" => OutilPage::Analyser,
            "page.expliquer" | "entreprise.decrire" => OutilPage::Decrire,
            _ => return None,
        })
    }
}

/// La demande est-elle en anglais ? (mots courants des questions sur une page)
pub fn anglais(demande: &str) -> bool {
    const EN: &[&str] = &[
        "who", "what", "which", "is", "the", "this", "links", "list", "show", "me", "check", "trackers", "owns", "behind", "run", "runs", "trustworthy",
        "safe", "analyse", "analyze", "summarize", "summarise", "of", "on", "are", "any", "website", "does", "can", "trust", "give", "tell",
    ];
    const FR: &[&str] = &[
        "qui", "quels", "quel", "quelle", "la", "le", "les", "cette", "ce", "liens", "montre", "est", "derrière", "fiable", "analyse", "résume",
        "traqueurs", "du", "des", "sur", "y", "a", "il", "moi", "donne", "édite", "appartient", "sérieux", "peut", "on",
    ];
    let mots: Vec<String> = demande.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect();
    let compte = |l: &[&str]| mots.iter().filter(|m| l.contains(&m.as_str())).count();
    compte(EN) > compte(FR)
}

/// La réponse quand la page ouverte n'est pas le site demandé, ou qu'aucune page n'est ouverte.
pub fn pas_la_bonne_page(vue: Option<&VuePage>, demande: &str) -> Option<String> {
    let en = anglais(demande);
    let Some(vue) = vue else {
        return Some(if en { "No web page is open: open the page, then ask again.".into() } else { "Aucune page web n'est ouverte : ouvrez la page, puis recommencez.".into() });
    };
    if meme_site(vue, demande) {
        return None;
    }
    let site = site_cite(demande).unwrap_or_default();
    let ici = hote(&vue.url).unwrap_or_default();
    Some(if en { format!("The open page is {ici}, not {site}: open {site}, then ask again.") } else { format!("La page ouverte est {ici}, pas {site} : ouvrez {site}, puis recommencez.") })
}

/// « 1 lien », « 3 liens » (0 prend le pluriel : « 0 liens » ne s'écrit pas, voir `aucun`).
fn pluriel(n: usize, un: &str, plusieurs: &str) -> String {
    if n == 1 { format!("1 {un}") } else { format!("{n} {plusieurs}") }
}

/// Les traqueurs comptés : « aucun traqueur connu », « 1 traqueur connu », « 2 traqueurs
/// connus » ; « no known trackers », « 1 known tracker », « 2 known trackers ».
fn traqueurs_connus(n: usize, en: bool) -> String {
    match (en, n) {
        (true, 0) => "no known trackers".into(),
        (true, 1) => "1 known tracker".into(),
        (true, n) => format!("{n} known trackers"),
        (false, 0) => "aucun traqueur connu".into(),
        (false, 1) => "1 traqueur connu".into(),
        (false, n) => format!("{n} traqueurs connus"),
    }
}

// ——— Domaines ———

/// L'hôte d'une adresse, sans « www. ».
pub fn hote(adresse: &str) -> Option<String> {
    url::Url::parse(adresse).ok()?.host_str().map(|h| h.trim_start_matches("www.").to_lowercase())
}

/// Le domaine « enregistré » : lemonde.fr, bbc.co.uk, impots.gouv.fr.
pub fn domaine(hote: &str) -> String {
    const DOUBLES: &[&str] = &["co.uk", "org.uk", "ac.uk", "gov.uk", "gouv.fr", "com.au", "co.jp", "com.br", "co.nz", "co.za", "com.mx", "asso.fr"];
    let p: Vec<&str> = hote.split('.').collect();
    let n = if p.len() >= 3 && DOUBLES.contains(&p[p.len() - 2..].join(".").as_str()) { 3 } else { 2 };
    p[p.len().saturating_sub(n)..].join(".")
}

/// Le site cité dans la demande (« lemonde.fr »), s'il y en a un.
pub fn site_cite(demande: &str) -> Option<String> {
    demande
        .split_whitespace()
        .map(|m| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '-' && c != '/' && c != ':'))
        .find_map(|m| {
            let m = m.trim_start_matches("https://").trim_start_matches("http://").split('/').next().unwrap_or("").trim_start_matches("www.");
            let p: Vec<&str> = m.split('.').collect();
            (p.len() >= 2 && p.iter().all(|x| !x.is_empty()) && p.last().is_some_and(|t| t.len() >= 2 && t.chars().all(|c| c.is_ascii_alphabetic())))
                .then(|| m.to_lowercase())
        })
}

/// La page ouverte est-elle bien le site cité ? (pas de site cité : oui)
pub fn meme_site(vue: &VuePage, demande: &str) -> bool {
    match (site_cite(demande), hote(&vue.url)) {
        (None, _) => true,
        (Some(s), Some(h)) => domaine(&s) == domaine(&h),
        _ => false,
    }
}

// ——— Liens ———

/// Les liens de la page : d'abord ceux vers d'autres sites, puis le compte des liens internes.
pub fn liens(vue: &VuePage, en: bool) -> String {
    let ici = hote(&vue.url).map(|h| domaine(&h)).unwrap_or_default();
    let mut vus = std::collections::HashSet::new();
    let (mut internes, mut externes) = (Vec::new(), Vec::new());
    for (texte, adresse) in &vue.liens {
        if !adresse.starts_with("http") || !vus.insert(adresse.clone()) {
            continue;
        }
        let texte = texte.split_whitespace().collect::<Vec<_>>().join(" ");
        let libelle = if texte.is_empty() { adresse.clone() } else { format!("{texte} — {adresse}") };
        if hote(adresse).is_some_and(|h| domaine(&h) == ici) { internes.push(libelle) } else { externes.push(libelle) }
    }
    if internes.is_empty() && externes.is_empty() {
        return if en { "This page has no links.".into() } else { "Cette page ne contient aucun lien.".into() };
    }
    const MAX: usize = 15;
    let (ni, ne) = (internes.len(), externes.len());
    let mut r = match (en, ni, ne) {
        (true, 1, 0) => "1 link, to this site.".to_string(),
        (true, 0, 1) => "1 link, to another site.".to_string(),
        (true, n, 0) => format!("{n} links, all to this site."),
        (true, 0, n) => format!("{n} links, all to other sites."),
        (true, i, 1) => format!("{} links: {i} to this site, 1 to another site.", i + 1),
        (true, i, e) => format!("{} links: {i} to this site, {e} to other sites.", i + e),
        (false, 1, 0) => "1 lien, vers ce site.".to_string(),
        (false, 0, 1) => "1 lien, vers un autre site.".to_string(),
        (false, n, 0) => format!("{n} liens, tous vers ce site."),
        (false, 0, n) => format!("{n} liens, tous vers d'autres sites."),
        (false, i, 1) => format!("{} liens : {i} vers ce site, 1 vers un autre site.", i + 1),
        (false, i, e) => format!("{} liens : {i} vers ce site, {e} vers d'autres sites.", i + e),
    };
    for (titre, liste) in [(if en { "Other sites" } else { "Autres sites" }, &externes), (if en { "This site" } else { "Ce site" }, &internes)] {
        if liste.is_empty() {
            continue;
        }
        r.push_str(&if en { format!("\n{titre}:") } else { format!("\n{titre} :") });
        for l in liste.iter().take(MAX) {
            r.push_str(&format!("\n• {l}"));
        }
        if liste.len() > MAX {
            let reste = liste.len() - MAX;
            r.push_str(&if en { format!("\n• … and {reste} more") } else { format!("\n• … et {}", pluriel(reste, "autre", "autres")) });
        }
    }
    r
}

// ——— Vie privée ———

/// (fin du domaine, nom du service). Services de mesure, de publicité et de pistage connus.
const TRAQUEURS: &[(&str, &str)] = &[
    ("google-analytics.com", "Google Analytics"),
    ("googletagmanager.com", "Google Tag Manager"),
    ("doubleclick.net", "Google Ads (DoubleClick)"),
    ("googlesyndication.com", "Google AdSense"),
    ("googleadservices.com", "Google Ads"),
    ("facebook.net", "Facebook (Meta Pixel)"),
    ("connect.facebook.com", "Facebook (Meta Pixel)"),
    ("hotjar.com", "Hotjar"),
    ("clarity.ms", "Microsoft Clarity"),
    ("bat.bing.com", "Microsoft Ads"),
    ("scorecardresearch.com", "comScore"),
    ("criteo.com", "Criteo"),
    ("criteo.net", "Criteo"),
    ("taboola.com", "Taboola"),
    ("outbrain.com", "Outbrain"),
    ("adnxs.com", "Xandr (Microsoft)"),
    ("amazon-adsystem.com", "Amazon Ads"),
    ("analytics.tiktok.com", "TikTok Pixel"),
    ("snap.licdn.com", "LinkedIn Insight"),
    ("ads-twitter.com", "X (Twitter) Ads"),
    ("xiti.com", "AT Internet (Piano)"),
    ("ati-host.net", "AT Internet (Piano)"),
    ("quantserve.com", "Quantcast"),
    ("cdn.segment.com", "Segment"),
    ("mixpanel.com", "Mixpanel"),
    ("hs-analytics.net", "HubSpot"),
    ("hs-scripts.com", "HubSpot"),
    ("mc.yandex.ru", "Yandex Metrica"),
    ("smartadserver.com", "Smart AdServer"),
    ("pubmatic.com", "PubMatic"),
    ("rubiconproject.com", "Magnite (Rubicon)"),
    ("adsrvr.org", "The Trade Desk"),
];

/// Bandeaux de consentement aux cookies connus.
const CONSENTEMENTS: &[(&str, &str)] = &[
    ("didomi", "Didomi"),
    ("cookielaw.org", "OneTrust"),
    ("onetrust", "OneTrust"),
    ("axeptio", "Axeptio"),
    ("cookiebot", "Cookiebot"),
    ("tarteaucitron", "tarteaucitron"),
    ("quantcast.mgr", "Quantcast Choice"),
    ("sirdata", "Sirdata"),
];

/// Les traqueurs connus que la page appelle (nom, domaine), sans doublon.
pub fn traqueurs(vue: &VuePage) -> Vec<(&'static str, String)> {
    let mut r: Vec<(&'static str, String)> = Vec::new();
    for adresse in &vue.ressources {
        let Some(h) = hote(adresse) else { continue };
        if let Some((_, nom)) = TRAQUEURS.iter().find(|(d, _)| h == *d || h.ends_with(&format!(".{d}"))) {
            if !r.iter().any(|(n, _)| n == nom) {
                r.push((nom, h));
            }
        }
    }
    r
}

/// Les domaines tiers appelés par la page (pas ceux du site lui-même).
fn tiers(vue: &VuePage) -> Vec<String> {
    let ici = hote(&vue.url).map(|h| domaine(&h)).unwrap_or_default();
    let mut d: Vec<String> = vue.ressources.iter().filter_map(|a| hote(a)).map(|h| domaine(&h)).filter(|d| *d != ici).collect();
    d.sort();
    d.dedup();
    d
}

/// Traqueurs, bandeau de consentement et tiers contactés, d'après le code de la page.
pub fn vie_privee(vue: &VuePage, en: bool) -> String {
    let t = traqueurs(vue);
    let tiers = tiers(vue);
    let consentement = CONSENTEMENTS.iter().find(|(m, _)| vue.ressources.iter().any(|a| a.to_lowercase().contains(m))).map(|(_, n)| *n);
    let mut r = match (en, t.len()) {
        (true, 0) => "I see no known trackers on this page.".to_string(),
        (true, n) => format!("This page calls {n} known tracking service{}:", if n > 1 { "s" } else { "" }),
        (false, 0) => "Je ne vois aucun traqueur connu dans cette page.".to_string(),
        (false, n) => format!("Cette page appelle {n} service{} de suivi connu{} :", if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" }),
    };
    for (nom, h) in &t {
        r.push_str(&format!("\n• {nom} ({h})"));
    }
    if let Some(c) = consentement {
        r.push_str(&if en { format!("\nCookie banner: {c}.") } else { format!("\nBandeau de cookies : {c}.") });
    }
    r.push_str(&match (en, tiers.len()) {
        (true, 0) => "\nNo other site is contacted.".to_string(),
        (true, n) => format!("\n{} contacted: {}{}.", pluriel(n, "other site", "other sites"), tiers.iter().take(12).cloned().collect::<Vec<_>>().join(", "), if n > 12 { ", …" } else { "" }),
        (false, 0) => "\nAucun autre site n'est contacté.".to_string(),
        (false, n) => format!("\n{} : {}{}.", pluriel(n, "autre site contacté", "autres sites contactés"), tiers.iter().take(12).cloned().collect::<Vec<_>>().join(", "), if n > 12 { ", …" } else { "" }),
    });
    r.push_str(if en { "\n(From the page's code: scripts added later may be missing.)" } else { "\n(D'après le code de la page : des scripts ajoutés ensuite peuvent manquer.)" });
    r
}

// ——— Qui est derrière ———

/// Les lignes de la page qui disent qui l'édite (mentions légales, ©, SIREN…).
pub(crate) fn lignes_editeur(texte: &str) -> Vec<String> {
    const CLES: &[&str] = &[
        "édité par", "editeur", "éditeur", "directeur de la publication", "directrice de la publication", "siret", "siren", "rcs ", "raison sociale",
        "capital de", "capital social", "siège social", "hébergé par", "hébergeur", "published by", "operated by", "owned by", "company number",
        "registered office", "registered in", "©", "copyright", "tous droits réservés", "all rights reserved", "impressum",
    ];
    let mut r: Vec<String> = Vec::new();
    for ligne in texte.lines() {
        let l = ligne.split_whitespace().collect::<Vec<_>>().join(" ");
        let bas = l.to_lowercase();
        if l.len() < 4 || l.chars().count() > 220 || !CLES.iter().any(|c| bas.contains(c)) {
            continue;
        }
        if !r.contains(&l) {
            r.push(l);
        }
    }
    r.truncate(6);
    r
}

/// Le lien vers les mentions légales (ou « qui sommes-nous »), s'il y en a un.
pub(crate) fn lien_mentions(vue: &VuePage) -> Option<&(String, String)> {
    const MOTS: &[&str] = &["mentions légales", "mentions legales", "legal notice", "legal", "imprint", "impressum", "qui sommes-nous", "à propos", "about us", "about"];
    MOTS.iter().find_map(|m| vue.liens.iter().find(|(t, a)| t.to_lowercase().contains(m) || a.to_lowercase().contains(&m.replace(' ', "-"))))
}

/// Qui édite le site, d'après la page ouverte.
pub fn qui(vue: &VuePage, en: bool) -> String {
    let site = hote(&vue.url).unwrap_or_default();
    let lignes = lignes_editeur(&vue.texte);
    let mentions = lien_mentions(vue);
    let mut r = if lignes.is_empty() {
        if en { format!("This page of {site} doesn't say who publishes it.") } else { format!("Cette page de {site} ne dit pas qui l'édite.") }
    } else {
        let mut r = if en { format!("According to this page of {site}:") } else { format!("D'après cette page de {site} :") };
        for l in &lignes {
            r.push_str(&format!("\n• {l}"));
        }
        r
    };
    match mentions {
        Some((t, a)) => r.push_str(&if en { format!("\nLegal notice: {} — {a}", t.trim()) } else { format!("\nMentions légales : {} — {a}", t.trim()) }),
        None if lignes.is_empty() => r.push_str(if en { "\nI find no legal notice link either." } else { "\nJe ne trouve pas non plus de lien vers des mentions légales." }),
        None => {}
    }
    r
}

// ——— Fiabilité ———

fn a_un_telephone(texte: &str) -> bool {
    // Au moins 9 chiffres d'affilée, espaces, points ou tirets permis (« 01 23 45 67 89 », « +44 20 7946 0958 »).
    let c: Vec<char> = texte.chars().collect();
    let mut chiffres = 0;
    for &x in &c {
        if x.is_ascii_digit() {
            chiffres += 1;
            if chiffres >= 9 {
                return true;
            }
        } else if !matches!(x, ' ' | '.' | '-' | '+' | '(' | ')') {
            chiffres = 0;
        }
    }
    false
}

fn a_un_courriel(texte: &str) -> bool {
    texte.split_whitespace().any(|m| {
        let m = m.trim_matches(|c: char| !c.is_alphanumeric());
        m.split_once('@').is_some_and(|(a, d)| !a.is_empty() && d.contains('.'))
    })
}

/// Des indices de fiabilité (pas un verdict) : connexion chiffrée, éditeur, coordonnées,
/// traqueurs, allure de l'adresse.
pub fn fiabilite(vue: &VuePage, en: bool) -> String {
    let h = hote(&vue.url).unwrap_or_default();
    let mut bons = Vec::new();
    let mut doutes = Vec::new();
    let mut dire = |ok: bool, fr: String, anglais: String| if ok { bons.push(if en { anglais } else { fr }) } else { doutes.push(if en { anglais } else { fr }) };
    if vue.url.starts_with("https://") {
        dire(true, "connexion chiffrée (https)".into(), "encrypted connection (https)".into());
    } else {
        dire(false, "connexion non chiffrée (http)".into(), "unencrypted connection (http)".into());
    }
    let editeur = !lignes_editeur(&vue.texte).is_empty() || lien_mentions(vue).is_some();
    dire(editeur, if editeur { "éditeur ou mentions légales indiqués".into() } else { "aucun éditeur ni mentions légales".into() }, if editeur { "publisher or legal notice shown".into() } else { "no publisher or legal notice".into() });
    let contact = a_un_telephone(&vue.texte) || a_un_courriel(&vue.texte);
    dire(contact, if contact { "coordonnées (téléphone ou e-mail)".into() } else { "aucune coordonnée sur cette page".into() }, if contact { "contact details (phone or email)".into() } else { "no contact details on this page".into() });
    let n = traqueurs(vue).len();
    dire(n <= 2, traqueurs_connus(n, false), traqueurs_connus(n, true));
    // Une adresse qui imite : chiffres, tirets multiples, adresse IP, caractères déguisés (xn--).
    let ip = h.split('.').count() == 4 && h.split('.').all(|x| x.parse::<u8>().is_ok());
    let bizarre = ip || h.contains("xn--") || h.matches('-').count() >= 3;
    if bizarre {
        dire(false, format!("adresse inhabituelle ({h})"), format!("unusual address ({h})"));
    }
    let mut r = if en { format!("Clues about {h} (not a verdict):") } else { format!("Indices sur {h} (ce n'est pas un verdict) :") };
    for b in &bons {
        r.push_str(&format!("\n✓ {b}"));
    }
    for d in &doutes {
        r.push_str(&format!("\n⚠ {d}"));
    }
    r
}

// ——— Vue d'ensemble ———

/// Titre, site, langue, longueur et temps de lecture, liens, traqueurs, plan de la page.
pub fn analyser(vue: &VuePage, en: bool) -> String {
    let mots = vue.texte.split_whitespace().filter(|m| m.chars().any(char::is_alphanumeric)).count();
    let minutes = mots.div_ceil(230).max(1);
    let langue = crate::calendrier::anglais(&vue.texte) || crate::redacteur::langue(&vue.texte) == "en";
    let site = hote(&vue.url).unwrap_or_default();
    let ici = domaine(&site);
    // Les liens comptés comme dans `liens` : adresses web, sans doublon.
    let mut vus = std::collections::HashSet::new();
    let web: Vec<&String> = vue.liens.iter().map(|(_, a)| a).filter(|a| a.starts_with("http") && vus.insert(a.as_str())).collect();
    let externes = web.iter().filter(|a| hote(a).is_some_and(|h| domaine(&h) != ici)).count();
    let t = traqueurs(vue).len();
    // Sans titre, la page se présente par son site.
    let titre = if vue.titre.trim().is_empty() { site.clone() } else { vue.titre.trim().to_string() };
    let liens = match (en, web.len(), externes) {
        (true, 0, _) => "No links".to_string(),
        (true, n, 0) => format!("{}, all to this site", pluriel(n, "link", "links")),
        (true, n, e) => format!("{}, {e} to other sites", pluriel(n, "link", "links")),
        (false, 0, _) => "Aucun lien".to_string(),
        (false, n, 0) => format!("{}, tous vers ce site", pluriel(n, "lien", "liens")),
        (false, 1, 1) => "1 lien, vers un autre site".to_string(),
        (false, n, e) => format!("{}, dont {e} vers d'autres sites", pluriel(n, "lien", "liens")),
    };
    let lecture = if en { format!("{} ({minutes} min read)", pluriel(mots, "word", "words")) } else { format!("{} ({minutes} min de lecture)", pluriel(mots, "mot", "mots")) };
    let mut r = if en {
        format!("{titre}\n• Site: {site}\n• Language: {}\n• About {lecture}\n• {liens}\n• {}", if langue { "English" } else { "French" }, capitale(&traqueurs_connus(t, true)))
    } else {
        format!("{titre}\n• Site : {site}\n• Langue : {}\n• Environ {lecture}\n• {liens}\n• {}", if langue { "anglais" } else { "français" }, capitale(&traqueurs_connus(t, false)))
    };
    let titres: Vec<&String> = vue.titres.iter().filter(|t| !t.trim().is_empty()).take(8).collect();
    if !titres.is_empty() {
        r.push_str(if en { "\nOutline:" } else { "\nPlan :" });
        for t in titres {
            r.push_str(&format!("\n  – {}", t.trim()));
        }
    }
    r
}

/// La première lettre en majuscule (« aucun traqueur » → « Aucun traqueur »).
fn capitale(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> VuePage {
        VuePage {
            url: "https://www.boulangerie-durand.fr/accueil".into(),
            titre: "Boulangerie Durand — Lyon".into(),
            texte: "Accueil\nLa boulangerie Durand est une boulangerie artisanale installée à Lyon.\nTél. 04 78 12 34 56\n© 2026 Boulangerie Durand SARL, RCS Lyon 123 456 789\nTous droits réservés".into(),
            liens: vec![
                ("Nos pains".into(), "https://www.boulangerie-durand.fr/pains".into()),
                ("Mentions légales".into(), "https://www.boulangerie-durand.fr/mentions-legales".into()),
                ("Instagram".into(), "https://instagram.com/durand".into()),
            ],
            ressources: vec![
                "https://www.boulangerie-durand.fr/style.css".into(),
                "https://www.googletagmanager.com/gtag/js?id=G-1".into(),
                "https://connect.facebook.net/fr_FR/fbevents.js".into(),
                "https://sdk.privacy-center.org/didomi.js".into(),
                "https://fonts.gstatic.com/s/x.woff2".into(),
            ],
            titres: vec!["Boulangerie Durand".into(), "Nos horaires".into()],
        }
    }

    #[test]
    fn domaines_et_sites() {
        assert_eq!(domaine("news.bbc.co.uk"), "bbc.co.uk");
        assert_eq!(domaine("www.impots.gouv.fr"), "impots.gouv.fr");
        assert_eq!(site_cite("Qui est derrière lemonde.fr ?").as_deref(), Some("lemonde.fr"));
        assert_eq!(site_cite("Qui a créé ce site ?"), None);
        assert!(meme_site(&page(), "Qui édite boulangerie-durand.fr ?"));
        assert!(!meme_site(&page(), "Qui édite lemonde.fr ?"));
    }

    #[test]
    fn liens_de_la_page() {
        let r = liens(&page(), false);
        assert!(r.starts_with("3 liens : 2 vers ce site, 1 vers un autre site."), "{r}");
        assert!(r.contains("• Instagram — https://instagram.com/durand"), "{r}");
    }

    #[test]
    fn traqueurs_et_consentement() {
        let r = vie_privee(&page(), false);
        assert!(r.starts_with("Cette page appelle 2 services de suivi connus :"), "{r}");
        assert!(r.contains("Google Tag Manager") && r.contains("Facebook (Meta Pixel)") && r.contains("Bandeau de cookies : Didomi."), "{r}");
        assert!(vie_privee(&VuePage { url: "https://a.fr".into(), ..Default::default() }, true).starts_with("I see no known tracker"));
    }

    #[test]
    fn qui_edite() {
        let r = qui(&page(), false);
        assert!(r.contains("© 2026 Boulangerie Durand SARL, RCS Lyon 123 456 789"), "{r}");
        assert!(r.contains("Mentions légales : Mentions légales — https://www.boulangerie-durand.fr/mentions-legales"), "{r}");
    }

    #[test]
    fn indices_et_analyse() {
        let r = fiabilite(&page(), false);
        assert!(r.contains("✓ connexion chiffrée (https)") && r.contains("✓ coordonnées") && r.contains("✓ 2 traqueurs connus"), "{r}");
        let r = fiabilite(&VuePage { url: "http://192.168.1.10/login".into(), ..Default::default() }, false);
        assert!(r.contains("⚠ connexion non chiffrée (http)") && r.contains("⚠ adresse inhabituelle"), "{r}");
        let r = analyser(&page(), false);
        assert!(r.contains("• Langue : français") && r.contains("3 liens, dont 1 vers d'autres sites") && r.contains("– Nos horaires"), "{r}");
    }

    fn page_vide(url: &str) -> VuePage {
        VuePage { url: url.into(), ..Default::default() }
    }

    /// Défaut corrigé : « 1 liens », « 1 vers d'autres sites », « et 1 autres », et en anglais
    /// une espace avant les deux-points (« Other sites : »).
    #[test]
    fn liens_accordes() {
        let mut v = page_vide("https://a.fr/");
        v.liens = vec![("Accueil".into(), "https://a.fr/".into())];
        assert_eq!(liens(&v, false), "1 lien, vers ce site.\nCe site :\n• Accueil — https://a.fr/");
        v.liens.push(("Wikipédia".into(), "https://fr.wikipedia.org/".into()));
        assert!(liens(&v, false).starts_with("2 liens : 1 vers ce site, 1 vers un autre site."));
        let r = liens(&v, true);
        assert!(r.starts_with("2 links: 1 to this site, 1 to another site.") && r.contains("\nOther sites:\n") && !r.contains(" :"), "{r}");
        v.liens = (0..16).map(|k| (String::new(), format!("https://b{k}.com/"))).collect();
        let r = liens(&v, false);
        assert!(r.starts_with("16 liens, tous vers d'autres sites.") && r.ends_with("• … et 1 autre"), "{r}");
    }

    /// Défaut corrigé : « 0 traqueur connu » / « 0 known tracker » dans les indices et la vue
    /// d'ensemble ; « 1 liens », titre vide, liens en double comptés deux fois.
    #[test]
    fn analyse_accordee() {
        assert!(fiabilite(&page_vide("https://a.fr/"), false).contains("✓ aucun traqueur connu"));
        assert!(fiabilite(&page_vide("https://a.fr/"), true).contains("✓ no known trackers"));
        let mut v = page_vide("https://www.a.fr/");
        v.texte = "Bonjour".into();
        v.liens = vec![("Accueil".into(), "https://a.fr/".into()), ("Accueil".into(), "https://a.fr/".into())];
        let r = analyser(&v, false);
        assert!(r.starts_with("a.fr\n") && r.contains("• Environ 1 mot (1 min de lecture)") && r.contains("• 1 lien, tous vers ce site") && r.contains("• Aucun traqueur connu"), "{r}");
        let r = analyser(&v, true);
        assert!(r.contains("• About 1 word (1 min read)") && r.contains("• 1 link, all to this site") && r.contains("• No known trackers"), "{r}");
    }

    /// Cohérence : la même page décrite en français et en anglais donne les mêmes nombres
    /// (liens, traqueurs, sites tiers, mots).
    #[test]
    fn memes_nombres_fr_en() {
        let chiffres = |t: &str| t.chars().filter(char::is_ascii_digit).collect::<String>();
        let p = page();
        for (fr, en) in [(liens(&p, false), liens(&p, true)), (vie_privee(&p, false), vie_privee(&p, true)), (analyser(&p, false), analyser(&p, true)), (fiabilite(&p, false), fiabilite(&p, true))] {
            assert_eq!(chiffres(&fr), chiffres(&en), "\n{fr}\n---\n{en}");
        }
        // Le nombre de liens est le même partout (liens, analyse).
        assert!(liens(&p, false).starts_with("3 liens") && analyser(&p, false).contains("• 3 liens"));
    }

    /// Défaut corrigé : l'anglais de la vie privée (« no known tracker in this page »).
    #[test]
    fn vie_privee_en_anglais() {
        let r = vie_privee(&page_vide("https://a.fr/"), true);
        assert!(r.starts_with("I see no known trackers on this page.") && r.contains("No other site is contacted."), "{r}");
        let r = vie_privee(&page(), false);
        assert!(r.contains("\n4 autres sites contactés : "), "{r}");
    }
}
