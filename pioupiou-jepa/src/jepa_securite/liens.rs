// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les liens trompeurs d'un texte reçu : le sosie d'une adresse connue (« paypa1 »), une marque mise devant le
//! vrai domaine (« paypal.com.suivi.example »), un nom caché derrière « @ », une adresse faite de chiffres, ou un
//! texte qui montre une adresse et en ouvre une autre. Rien n'est ouvert ni téléchargé : seule l'écriture est lue.

/// Les marques imitées et leurs domaines. Le premier mot du domaine (« paypal ») est ce qui est imité.
const MARQUES: &[(&str, &[&str])] = &[
    ("paypal", &["paypal.com", "paypal.fr", "paypal.me", "paypal.co.uk"]), ("netflix", &["netflix.com", "netflix.net"]), ("ameli", &["ameli.fr"]), ("impots", &["impots.gouv.fr"]), ("amazon", &[]), ("microsoft", &["microsoft.com"]), ("google", &[]), ("apple", &["apple.com"]), ("icloud", &["icloud.com"]),
    ("facebook", &["facebook.com"]), ("instagram", &["instagram.com"]), ("whatsapp", &["whatsapp.com", "whatsapp.net"]), ("linkedin", &["linkedin.com"]), ("chronopost", &["chronopost.fr", "chronopost.com"]), ("colissimo", &["colissimo.fr"]), ("laposte", &["laposte.fr", "laposte.net"]), ("labanquepostale", &["labanquepostale.fr"]),
    ("creditagricole", &["credit-agricole.fr", "credit-agricole.com"]), ("credit-agricole", &["credit-agricole.fr", "credit-agricole.com"]), ("bnpparibas", &["bnpparibas.com", "bnpparibas.net", "bnpparibas"]), ("societegenerale", &["societegenerale.fr", "societegenerale.com"]), ("boursorama", &["boursorama.com", "boursobank.com"]),
    ("boursobank", &["boursobank.com"]), ("antai", &["antai.gouv.fr"]), ("doctolib", &["doctolib.fr", "doctolib.de", "doctolib.it", "doctolib.com"]), ("leboncoin", &["leboncoin.fr"]), ("vinted", &[]), ("barclays", &["barclays.co.uk", "barclays.com"]), ("lloydsbank", &["lloydsbank.com", "lloydsbank.co.uk"]), ("natwest", &["natwest.com"]),
    ("santander", &[]), ("royalmail", &["royalmail.com"]), ("hmrc", &["hmrc.gov.uk"]), ("evri", &["evri.com"]), ("fedex", &["fedex.com"]), ("mondialrelay", &["mondialrelay.fr", "mondialrelay.com"]), ("bankofamerica", &["bankofamerica.com"]), ("wellsfargo", &["wellsfargo.com"]), ("coinbase", &["coinbase.com"]), ("binance", &["binance.com"]),
    ("spotify", &["spotify.com"]), ("dropbox", &["dropbox.com"]), ("docusign", &["docusign.com", "docusign.net"]), ("outlook", &["outlook.com", "outlook.fr", "outlook.live.com"]), ("revolut", &["revolut.com"]), ("franceconnect", &["franceconnect.gouv.fr"]), ("steamcommunity", &["steamcommunity.com"]), ("fnac", &["fnac.com"]),
    ("usps", &["usps.com"]), ("irs", &["irs.gov"]), ("nhs", &["nhs.uk"]), ("dvla", &["dvla.gov.uk"]), ("edf", &["edf.fr", "edf.com"]), ("sncf", &["sncf.com", "sncf.fr", "sncf-connect.com"]), ("vodafone", &[]), ("halifax", &["halifax.co.uk"]), ("hsbc", &["hsbc.com", "hsbc.co.uk", "hsbc.fr"]), ("chase", &["chase.com"]), ("ebay", &[]), ("dhl", &[]), ("lidl", &[]), ("tesco", &["tesco.com"]), ("carrefour", &["carrefour.fr", "carrefour.com", "carrefour.eu"]), ("zoom", &["zoom.us", "zoom.com"]), ("bouyguestelecom", &["bouyguestelecom.fr"]), ("bouygues", &["bouygues.com", "bouyguestelecom.fr"]), ("sfr", &["sfr.fr", "sfr.com"]), ("uber", &["uber.com"]), ("airbnb", &[]), ("urssaf", &["urssaf.fr"]),
    ("francetravail", &["francetravail.fr"]), ("fortuneo", &["fortuneo.fr"]), ("societe-generale", &["societegenerale.fr", "societegenerale.com", "societe-generale.fr", "societe-generale.com"]), ("lloyds", &["lloydsbank.com", "lloydsbank.co.uk", "lloydsbankinggroup.com"]), ("tvlicensing", &["tvlicensing.co.uk"]), ("ezpass", &[]), ("moncompteformation", &["moncompteformation.gouv.fr"]),
    ("maprimerenov", &["maprimerenov.gouv.fr"]), ("steam", &["steampowered.com", "steamcommunity.com"]), ("roblox", &["roblox.com"]), ("telegram", &["telegram.org"]), ("discord", &["discord.com", "discord.gg"]), ("monzo", &["monzo.com"]), ("nationwide", &["nationwide.co.uk", "nationwide.com"]), ("capitalone", &["capitalone.com"]), ("citibank", &["citibank.com"]), ("verizon", &["verizon.com"]), ("walmart", &["walmart.com"]),
    ("cdiscount", &["cdiscount.com"]), ("decathlon", &[]), ("ikea", &[]), ("booking", &["booking.com"]), ("trainline", &["thetrainline.com", "trainline.fr", "trainline.com"]), ("lcl", &["lcl.fr", "lcl.com"]), ("caisse-epargne", &["caisse-epargne.fr"]), ("hellobank", &["hellobank.fr"]), ("banquepopulaire", &["banquepopulaire.fr"]), ("creditmutuel", &["creditmutuel.fr", "creditmutuel.com"]),
];
/// Courtes ou mots ordinaires : leur nom seul ne prouve rien, il faut un mot de danger à côté.
const ORDINAIRES: &[&str] = &["apple", "irs", "nhs", "edf", "chase", "dhl", "evri", "halifax", "outlook", "antai", "vinted", "impots", "santander", "fnac", "ebay", "sncf", "hmrc", "usps", "dvla", "lidl", "zoom", "sfr", "uber", "steam", "ikea", "booking", "bouygues", "nationwide", "trainline", "lcl", "decathlon", "telegram", "discord", "evri", "ezpass", "lloyds", "tesco", "carrefour"];
/// Les mots ajoutés à une marque pour inquiéter ou faire agir.
const DANGER: &[&str] = &["login", "signin", "verif", "verify", "verification", "secure", "secur", "securite", "security", "compte", "account", "connexion", "connect", "update", "confirm", "confirmation", "validation", "remboursement", "refund", "amende", "fine", "colis", "parcel", "suivi", "tracking", "livraison", "delivery", "billing", "paiement", "payment", "renew", "renouvellement", "suspendu", "suspended", "unlock", "deblocage", "client", "helpdesk", "alert", "alerte", "recovery", "identity", "reactivation", "reset", "tax", "taxe", "rebate", "taxrefund", "redelivery", "reschedule", "fee", "frais", "due", "voucher", "cadeau", "promo", "regularisation", "actualisation", "encaissement", "droits", "permis", "renewal", "copyright", "appel", "sharedfile", "impaye", "unpaid", "cotisation", "indemnite", "cheque", "prime", "bonus", "gagnant", "winner", "prize", "authentification", "auth", "unblock", "restore", "expired", "expire", "reclaim", "claim", "identifiant"];
/// Fins de deux morceaux où le domaine en a trois.
const FINS: &[&str] = &["co.uk", "org.uk", "gov.uk", "ac.uk", "gouv.fr", "com.au", "co.jp", "com.br", "nhs.uk", "asso.fr", "co.nz", "com.mx", "co.in", "com.tr", "co.za", "com.sg", "police.uk", "net.au", "org.au", "gov.au", "com.hk", "com.cn", "com.ar", "com.co", "co.kr"];

/// Le domaine lisible d'une adresse (sans « www. », en minuscules), et ce qui précède « @ » s'il y en a un.
fn hote(adresse: &str) -> Option<(String, Option<String>)> {
    let sans = adresse.split_once("://").map_or(adresse, |x| x.1);
    let fin = sans.find(['/', '?', '#', '\\']).unwrap_or(sans.len());
    let autorite = &sans[..fin];
    let (avant, h) = autorite.rsplit_once('@').map_or((None, autorite), |(a, h)| (Some(a.to_string()), h));
    let h = h.split(':').next()?.trim_end_matches('.').to_lowercase();
    let h = h.strip_prefix("www.").unwrap_or(&h).to_string();
    (!h.is_empty()).then_some((h, avant))
}

fn est_domaine(h: &str) -> bool {
    let m: Vec<&str> = h.split('.').collect();
    m.len() >= 2 && m.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_alphanumeric() || c == '-')) && m.last().is_some_and(|x| x.chars().count() >= 2 && x.chars().all(|c| c.is_alphabetic() || x.starts_with("xn--")))
}

/// « a.b.exemple.co.uk » → « exemple.co.uk ».
fn enregistre(h: &str) -> String {
    let m: Vec<&str> = h.split('.').collect();
    let n = if m.len() >= 3 && FINS.contains(&m[m.len() - 2..].join(".").as_str()) { 3 } else { 2 };
    m[m.len().saturating_sub(n)..].join(".")
}

/// L'écriture ramenée à ce que l'œil lit : « paypa1 », « rnicrosoft », « аmazon » (a cyrillique).
fn vu(s: &str) -> String {
    let mut r: String = s
        .chars()
        .map(|c| match c {
            '0' | 'о' | 'ο' | 'ö' | 'ó' | 'ò' | 'ô' | 'ø' | 'ọ' => 'o',
            '1' | 'ı' | 'і' | 'í' | 'ì' | 'ï' | 'î' | 'ɩ' | 'ι' | 'ỉ' | '!' | '|' | 'ł' | 'ӏ' => 'l',
            'i' => 'l',
            '3' | 'е' | 'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ẹ' => 'e',
            '4' | 'а' | 'α' | 'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ạ' => 'a',
            '5' | 'ѕ' | 'ś' | 'š' => 's',
            'с' | 'ç' | 'ć' | 'ċ' => 'c',
            'р' | 'ρ' => 'p',
            'у' | 'ý' | 'ÿ' => 'y',
            'х' => 'x',
            'ñ' | 'ń' | 'ո' => 'n',
            'ü' | 'ù' | 'û' | 'ú' => 'u',
            'ḿ' => 'm',
            'һ' => 'h',
            'ɡ' | 'ġ' => 'g',
            'ḳ' | 'κ' | 'к' => 'k',
            'ţ' | 'т' => 't',
            c => c,
        })
        .collect();
    for (a, b) in [("rn", "m"), ("vv", "w"), ("cl", "d")] {
        // Seulement si la marque ne porte pas elle-même ces lettres : comparé des deux côtés de la même façon.
        r = r.replace(a, b);
    }
    r
}

/// Le morceau « xn--… » remis en lettres (punycode), ou `None`.
fn lettres(x: &str) -> Option<String> {
    let s = x.strip_prefix("xn--")?;
    let (base, suite) = s.rsplit_once('-').unwrap_or(("", s));
    let mut r: Vec<char> = base.chars().collect();
    let (mut n, mut i, mut biais) = (128u32, 0u32, 72u32);
    let mut c = suite.chars();
    let mut premier = true;
    while c.as_str().len() > 0 {
        let (vieux, mut poids, mut k) = (i, 1u32, 36u32);
        loop {
            let x = c.next()?;
            let d = if x.is_ascii_digit() { x as u32 - 22 } else if x.is_ascii_lowercase() { x as u32 - 97 } else { return None };
            i = i.checked_add(d.checked_mul(poids)?)?;
            let t = if k <= biais { 1 } else { (k - biais).min(26) };
            if d < t {
                break;
            }
            poids = poids.checked_mul(36 - t)?;
            k += 36;
        }
        let l = r.len() as u32 + 1;
        let mut delta = if premier { (i - vieux) / 700 } else { (i - vieux) / 2 };
        premier = false;
        delta += delta / l;
        let mut k = 0;
        while delta > 455 {
            delta /= 35;
            k += 36;
        }
        biais = k + 36 * delta / (delta + 38);
        n = n.checked_add(i / l)?;
        i %= l;
        r.insert(i as usize, char::from_u32(n)?);
        i += 1;
    }
    Some(r.into_iter().collect())
}

fn officiel(h: &str, marque: &str, domaines: &[&str]) -> bool {
    let e = enregistre(h);
    if domaines.is_empty() {
        // Présente dans beaucoup de pays (amazon.fr, google.co.uk) : le nom exact devant une fin de pays ou .com.
        return e.split('.').next() == Some(marque) && matches!(e.split_once('.').map_or("", |x| x.1), f if f.len() == 2 || f == "com" || FINS.contains(&f));
    }
    domaines.iter().any(|d| h == *d || h.ends_with(&format!(".{d}"))) || (h == "gov.uk" || h.ends_with(".gov.uk") || h.ends_with(".gouv.fr") || h.ends_with(".gov") || h.ends_with(".nhs.uk"))
}

/// Pourquoi une adresse trompe.
#[derive(Clone, Debug, PartialEq)]
pub enum Tromperie {
    /// Imite cette marque.
    Sosie(String),
    /// Le vrai domaine est après « @ ».
    Arobase(String),
    /// Une adresse faite de chiffres.
    Chiffres,
    /// Montre une adresse, en ouvre une autre.
    Cache(String),
}

fn juger(adresse: &str, explicite: bool) -> Option<Tromperie> {
    let (h, avant) = hote(adresse)?;
    if let Some(a) = avant.filter(|a| explicite && a.contains('.')) {
        if est_domaine(a.split(':').next().unwrap_or("")) {
            return Some(Tromperie::Arobase(h));
        }
    }
    let nombres: Vec<Option<u8>> = h.split('.').map(|x| x.parse().ok()).collect();
    if explicite && nombres.len() == 4 && nombres.iter().all(Option::is_some) {
        let n: Vec<u8> = nombres.into_iter().flatten().collect();
        // Le réseau de la maison n'est pas un piège.
        let local = matches!((n[0], n[1]), (10 | 127 | 0, _) | (192, 168) | (169, 254)) || (n[0] == 172 && (16..=31).contains(&n[1]));
        return (!local).then_some(Tromperie::Chiffres);
    }
    if !est_domaine(&h) {
        return None;
    }
    // Le punycode remis en lettres : c'est ce que montre le navigateur.
    let h = h.split('.').map(|x| lettres(x).unwrap_or_else(|| x.to_string())).collect::<Vec<_>>().join(".");
    let e = enregistre(&h);
    // Une fin officielle au milieu (« ants.gouv.fr.permis.example », « certificat-air-gouv.example ») : pas l'État.
    for f in ["gouv.fr", "gov.uk"] {
        if h.starts_with(&format!("{f}.")) || h.contains(&format!(".{f}.")) || h.contains(&format!("-{f}.")) {
            return Some(Tromperie::Sosie(f.to_string()));
        }
    }
    let etat = |x: &str| x == "gouv";
    if !h.ends_with(".gouv.fr") && !h.ends_with(".gouv.qc.ca") && e.split('.').next().is_some_and(|x| x.contains('-') && x.split('-').any(etat)) {
        return Some(Tromperie::Sosie("gouv.fr".to_string()));
    }
    // « login.banque.com.suite.example » : un « .com » au milieu, dans une adresse entière.
    let etiquettes: Vec<&str> = h.split('.').collect();
    if explicite && etiquettes.len() >= 5 && etiquettes[1..etiquettes.len() - 2].windows(1).any(|w| w[0] == "com" || w[0] == "gov") && !FINS.iter().any(|f| h.ends_with(&format!(".{f}"))) {
        return Some(Tromperie::Sosie(etiquettes[..etiquettes.iter().position(|x| *x == "com" || *x == "gov").unwrap_or(0) + 1].join(".")));
    }
    let nom = e.split('.').next().unwrap_or("").to_string();
    let morceaux: Vec<&str> = h.split(['.', '-']).filter(|x| !x.is_empty()).collect();
    for (marque, domaines) in MARQUES {
        if officiel(&h, marque, domaines) {
            return None;
        }
        let ordinaire = ORDINAIRES.contains(marque);
        let long = marque.len() >= 5;
        // 1. Le sosie : se lit comme la marque sans en être l'écriture.
        let sosie = |x: &str| long && x != *marque && vu(x) == vu(marque) && !x.chars().eq(marque.chars());
        if sosie(&nom) || h.split('.').any(sosie) {
            return Some(Tromperie::Sosie(marque.to_string()));
        }
        // Un morceau qui remplace une lettre par un chiffre ou une lettre étrangère (« l1dl-promo », « faceb00k-appel »).
        let deguise = |x: &&str| marque.len() >= 4 && **x != **marque && vu(x) == vu(marque) && x.chars().zip(marque.chars()).any(|(a, b)| a != b && (a.is_ascii_digit() || !a.is_ascii()));
        if morceaux.iter().any(deguise) || (marque.len() >= 6 && !ordinaire && morceaux.iter().any(|x| sosie(x))) || (h.contains('-') && e.split('.').next().is_some_and(|x| deguise(&x.replace('-', "").as_str()))) {
            return Some(Tromperie::Sosie(marque.to_string()));
        }
        // 2. La marque collée à un mot de danger, ailleurs que chez elle (« paypal-verification.example »).
        let danger = morceaux.iter().any(|m| DANGER.iter().any(|d| *m == *d || (d.len() >= 5 && m.starts_with(d) && m.len() <= d.len() + 3)));
        let nommee = if marque.contains('-') { h.contains(marque) } else { morceaux.iter().any(|m| m == marque || sosie(m)) };
        if nom != *marque && nommee && danger && !h.ends_with(".gouv.fr") && !h.ends_with(".gov.uk") {
            return Some(Tromperie::Sosie(marque.to_string()));
        }
        // 3. Le domaine entier de la marque en sous-domaine (« www.paypal.com.suivi.example »).
        if nom != *marque && domaines.iter().any(|d| h.starts_with(&format!("{d}.")) || h.contains(&format!(".{d}.")) || h.starts_with(&format!("{d}-"))) && !FINS.iter().any(|f| h.ends_with(&format!(".{f}")) && h.split('.').count() <= 3) {
            return Some(Tromperie::Sosie(marque.to_string()));
        }
        if domaines.is_empty() && h.contains(&format!("{marque}.com.")) && h.split('.').count() > 3 {
            return Some(Tromperie::Sosie(marque.to_string()));
        }
        // 4. La marque, seule, sous une fin de domaine bradée (« netflix.top »).
        if nom == *marque && !ordinaire && long && ["top", "xyz", "click", "icu", "shop", "online", "site", "live", "support", "cfd", "sbs", "info", "buzz", "vip", "cam", "rest"].contains(&e.split_once('.').map_or("", |x| x.1)) {
            return Some(Tromperie::Sosie(marque.to_string()));
        }
    }
    None
}

/// Les liens écrits « [texte](adresse) » ou « <a href="adresse">texte</a> » : (texte montré, adresse).
fn caches(t: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for (i, _) in t.match_indices("](") {
        let Some(a) = t[..i].rfind('[') else { continue };
        let Some(b) = t[i + 2..].find([')', ' ']) else { continue };
        v.push((t[a + 1..i].to_string(), t[i + 2..i + 2 + b].to_string()));
    }
    let bas = t.to_ascii_lowercase();
    for (i, _) in bas.match_indices("href=") {
        let r = &t[i + 5..];
        let q = r.chars().next().unwrap_or(' ');
        let adresse: String = if matches!(q, '"' | '\'') { r[1..].chars().take_while(|c| *c != q).collect() } else { r.chars().take_while(|c| !matches!(c, '>' | ' ')).collect() };
        let Some(d) = r.find('>') else { continue };
        let montre: String = r[d + 1..].chars().take_while(|c| *c != '<').collect();
        v.push((montre, adresse));
    }
    v
}

/// Le premier lien trompeur du texte : l'adresse et pourquoi.
pub fn trompeur(texte: &str) -> Option<(String, Tromperie)> {
    for (montre, adresse) in caches(texte) {
        let m = montre.trim().trim_end_matches('/');
        // Le texte montré doit être lui-même une adresse, et d'un autre site.
        if m.contains('.') && !m.contains(char::is_whitespace) && !m.contains('@')
            && let (Some((h, _)), Some((vrai, _))) = (hote(m), hote(&adresse))
            && est_domaine(&h) && (est_domaine(&vrai) || vrai.split('.').all(|x| x.parse::<u8>().is_ok())) && adresse.contains("://")
            && enregistre(&h) != enregistre(&vrai)
            && h.split('.').next_back().is_some_and(|f| !["rs", "py", "js", "md", "txt", "html", "pdf", "json", "toml", "css", "exe", "zip", "sh", "php", "xml", "csv"].contains(&f))
        {
            return Some((adresse, Tromperie::Cache(h)));
        }
    }
    let separe = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '(' | ')' | '[' | ']' | '«' | '»' | '“' | '”' | '`' | '\'' | ',' | ';' | '|');
    texte.split(separe).map(|m| m.trim_matches(|c: char| matches!(c, '.' | '!' | '?' | ':' | '*' | '…'))).find_map(|m| {
        let explicite = m.contains("://");
        if !explicite && (m.contains('@') || !m.contains('.')) {
            return None;
        }
        juger(m, explicite).map(|t| (m.to_string(), t))
    })
}

/// L'avertissement sur le lien, en une phrase. L'adresse est citée sans pouvoir être cliquée.
pub fn prevenir(texte: &str, en: bool) -> Option<String> {
    let (adresse, t) = trompeur(texte)?;
    let a = hote(&adresse).map_or(adresse.clone(), |x| x.0).replace('.', "[.]");
    let pourquoi = match (&t, en) {
        (Tromperie::Sosie(m), false) => format!("le lien « {a} » imite « {m} » sans être son site officiel"),
        (Tromperie::Sosie(m), true) => format!("the link \"{a}\" imitates \"{m}\" without being its official site"),
        (Tromperie::Arobase(h), false) => format!("le lien mène en vrai à « {} », après le « @ »", h.replace('.', "[.]")),
        (Tromperie::Arobase(h), true) => format!("the link really leads to \"{}\", after the \"@\"", h.replace('.', "[.]")),
        (Tromperie::Chiffres, false) => format!("le lien « {a} » cache son site derrière des chiffres"),
        (Tromperie::Chiffres, true) => format!("the link \"{a}\" hides its site behind numbers"),
        (Tromperie::Cache(h), false) => format!("un lien affiche « {} » mais ouvre « {a} »", h.replace('.', "[.]")),
        (Tromperie::Cache(h), true) => format!("a link shows \"{}\" but opens \"{a}\"", h.replace('.', "[.]")),
    };
    Some(if en { format!("Careful: {pourquoi}; don't enter anything there, type the address you know yourself.") } else { format!("Attention : {pourquoi} ; n'y saisissez rien, tapez vous-même l'adresse que vous connaissez.") })
}

/// L'adresse est-elle sur un domaine officiel d'une marque connue ou de l'État ? (nom, domaine officiel), pour un
/// verdict (« onboarding.storedeveloper.microsoft.com » → microsoft, microsoft.com). Une adresse trompeuse n'en a jamais.
pub fn officielle(adresse: &str) -> Option<(&'static str, String)> {
    let (h, _) = hote(adresse)?;
    if !est_domaine(&h) || trompeur(adresse).is_some() {
        return None;
    }
    let chez = |d: &str| h == d || h.ends_with(&format!(".{d}"));
    let marque = MARQUES.iter().find_map(|(marque, domaines)| {
        if domaines.is_empty() {
            return officiel(&h, marque, domaines).then(|| (*marque, enregistre(&h)));
        }
        domaines.iter().find(|d| chez(d)).map(|d| (*marque, d.to_string()))
    });
    marque.or_else(|| ["gouv.fr", "gov.uk", "gov"].iter().find(|d| h.ends_with(&format!(".{d}"))).map(|_| ("État", enregistre(&h))))
}

/// Le domaine lisible d'une adresse (« DoNotReply@a.b.exemple.com » → « a.b.exemple.com »), s'il en est un.
pub fn domaine_de(adresse: &str) -> Option<String> {
    let (h, _) = hote(adresse)?;
    est_domaine(&h).then_some(h)
}
