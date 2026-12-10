// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! La recherche web de Pioupiou, quand il ne sait pas seul ([`super::appels::Sortie::ChercherWeb`]).
//!
//! 1. [`requete`] : la demande sans ses mots de consigne (« peux-tu me dire », « cherche sur
//!    internet », « please look up »), ce que le moteur comprend le mieux.
//! 2. [`resultats`] : les résultats DuckDuckGo avec leur titre, leur adresse et leur extrait.
//! 3. [`Assistant::classer_resultats`] : les plus proches de la demande en tête (sens de la
//!    demande face au titre et à l'extrait, mots de la question repris).
//! 4. [`Assistant::repondre_par_extraits`] : souvent l'extrait suffit ; on ne télécharge
//!    alors aucune page.
//! 5. [`Assistant::pages_pour_la_demande`] : tout le chemin jusqu'aux pages à résumer, avec
//!    la fonction de chargement de l'appli (son pare-feu) ; les pages sont lues en même temps.
//!    [`Assistant::chercher_sur_le_web`] va jusqu'à la réponse et la garde 10 minutes.
//!
//! Contre les fausses informations : les sites satiriques et douteux ne sont jamais cités, les
//! sources reconnues passent devant, et une phrase n'est gardée que si une autre source, d'un
//! autre site, dit la même chose (même nom propre, même nombre). Sinon : pas de réponse.
//!
//! Répondre à partir de sources déjà numérotées ([1], [2]…) n'est pas ici : c'est
//! [`Assistant::resumer_recherche`].

use super::{Assistant, PageTrouvee, decoder_pourcent, mots_cles};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Un résultat de la page du moteur.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resultat {
    pub titre: String,
    pub url: String,
    pub extrait: String,
}

/// Les mots de consigne en tête de demande : ils ne disent rien au moteur.
const CONSIGNES: &[&str] = &[
    "cherche sur internet", "cherche sur le web", "cherche sur google", "cherche-moi", "cherche moi", "recherche sur internet", "recherche sur le web", "cherche", "recherche",
    "trouve-moi", "trouve moi", "trouve", "peux-tu me dire", "pouvez-vous me dire", "peux tu me dire", "tu peux me dire", "est-ce que tu sais", "est-ce que vous savez",
    "tu sais", "sais-tu", "savez-vous", "dis-moi", "dites-moi", "dis moi", "j'aimerais savoir", "je voudrais savoir", "je veux savoir", "j'aimerais connaître",
    "je voudrais connaître", "je me demande", "please look up", "look up", "please search for", "search the web for", "search for", "search", "find out", "can you tell me",
    "could you tell me", "do you know", "tell me", "i'd like to know", "i would like to know", "i want to know", "i wonder",
];

/// La requête à envoyer au moteur : la demande sans les mots de consigne en tête, ni « s'il
/// te plaît », sur une ligne. La question elle-même reste entière (« qui a peint la Joconde »),
/// le moteur lit mieux une vraie question qu'une suite de mots clés.
pub fn requete(demande: &str) -> String {
    let mut q = demande.split_whitespace().collect::<Vec<_>>().join(" ");
    for poli in ["s'il te plaît", "s'il vous plaît", "stp", "svp", "please"] {
        if let Some(i) = q.to_lowercase().find(poli)
            && q.to_lowercase()[i + poli.len()..].trim_matches(|c: char| !c.is_alphanumeric()).is_empty()
        {
            q.truncate(i);
        }
    }
    loop {
        let bas = q.to_lowercase();
        let Some(c) = CONSIGNES.iter().find(|c| bas.starts_with(*c) && bas[c.len()..].starts_with([' ', ',', ':'])) else { break };
        q = q[c.len()..].trim_start_matches([' ', ',', ':']).to_string();
        // « … si / ce que / quand … » après « dis-moi », « look up » : le petit mot de liaison part aussi.
        for lien in ["si ", "ce que ", "ce qu'", "whether "] {
            if q.to_lowercase().starts_with(lien) && lien.len() < q.len() {
                q = q[lien.len()..].to_string();
            }
        }
    }
    let q = q.trim_matches(|c: char| c.is_whitespace() || c == ',' || c == '.').to_string();
    if q.split_whitespace().count() < 2 { demande.trim().to_string() } else { q }
}

/// Mots d'une recherche, au plus : au-delà, la demande porte un texte.
const MOTS_RECHERCHE: usize = 40;
/// Mots après « : » ou entre guillemets, au plus.
const MOTS_CITES: usize = 12;

/// La demande porte-t-elle un texte (collé, cité, fichier joint) ? Il peut être privé : rien n'en part
/// jamais au moteur (30/11, accord de Tony), et une recherche sans lui ne répondrait pas sur lui.
/// Dans le doute, oui : ne pas chercher vaut mieux que divulguer.
pub fn porte_un_texte(demande: &str) -> bool {
    let d = demande.trim();
    let mots = |s: &str| s.split_whitespace().count();
    // « Bonjour », « merci » sur leur propre ligne ne sont pas un texte.
    let politesse = |l: &str| {
        let l = l.trim().trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        l.is_empty() || ["bonjour", "bonsoir", "salut", "merci", "merci d'avance", "stp", "svp", "hello", "hi", "thanks", "thank you", "please"].contains(&l.as_str())
    };
    if d.contains("<<<pieces-jointes>>>") || d.contains("```") || mots(d) > MOTS_RECHERCHE {
        return true;
    }
    if d.split(['\n', '\r']).filter(|l| !politesse(l)).count() > 1 {
        return true;
    }
    if d.split_once(':').is_some_and(|(_, t)| mots(t) > MOTS_CITES) {
        return true;
    }
    // « Quel est le loyer ? Madame Perrin loue à… » : une question, puis son texte sur la même ligne.
    if d.split_once('?').is_some_and(|(_, t)| mots(t) > MOTS_CITES) {
        return true;
    }
    let cite = |ouvre: char, ferme: char| d.split_once(ouvre).is_some_and(|(_, t)| mots(t.rsplit_once(ferme).map_or(t, |x| x.0)) > MOTS_CITES);
    cite('«', '»') || cite('"', '"') || cite('“', '”')
}

/// « Écris mon CV : Samir Haddad… », « Rédige une lettre à… » : écrire un document personnel. Le moteur
/// n'y répondrait pas, et les noms partiraient avec : rien n'est cherché (30/11, accord de Tony).
pub fn demande_un_document(demande: &str) -> bool {
    const VERBES: &[&str] = &[
        "ecris", "ecrire", "ecris-moi", "ecrivez", "ecrivez-moi", "redige", "rediger", "redige-moi", "redigez", "redigez-moi", "fais", "fais-moi", "faire", "faites", "prepare", "prepare-moi", "preparer", "preparez", "etablis", "etablir", "cree", "creer", "genere", "generer", "compose", "besoin", "voudrais", "faut", "faudrait", "aimerais", "souhaite",
        "veux", "write", "draft", "prepare", "make", "create", "generate", "compose", "need", "want", "like",
    ];
    const DOCUMENTS: &[&str] = &[
        "lettre", "courrier", "mail", "e-mail", "email", "courriel", "message", "sms", "attestation", "cv", "curriculum", "contrat", "bail", "procuration", "resiliation", "reclamation", "plainte", "mise en demeure", "compte rendu", "compte-rendu", "proces-verbal", "ordre du jour", "invitation", "facture", "devis", "reconnaissance de dette", "note de service", "testament",
        "certificat", "declaration sur l'honneur", "faire-part", "letter", "resume", "contract", "lease", "minutes", "agenda", "complaint", "affidavit", "sworn statement", "certificate", "invoice", "quote", "will", "power of attorney", "invitation", "cancellation", "statement",
    ];
    let p = super::lecteur_texte::plat(demande);
    let mots: Vec<&str> = p.split(|c: char| !(c.is_alphanumeric() || c == '-')).filter(|m| !m.is_empty()).collect();
    // « Comment rédiger une lettre ? » est une vraie question : elle cherche encore.
    if mots.first().is_some_and(|m| ["comment", "how", "quel", "quelle", "what", "pourquoi", "why", "qui", "who", "combien", "quand", "when", "dois-je", "should", "faut-il"].contains(m)) {
        return false;
    }
    let Some(v) = mots.iter().take(6).position(|m| VERBES.contains(m)) else { return false };
    let suite = format!(" {} ", mots[v + 1..].iter().take(8).copied().collect::<Vec<_>>().join(" "));
    DOCUMENTS.iter().any(|d| suite.contains(&format!(" {} ", d.replace('\'', " "))))
}

/// Le texte d'un bout de HTML : sans balises, entités courantes décodées, espaces ramenées.
fn texte_de(html: &str) -> String {
    let mut t = String::with_capacity(html.len());
    let mut dans = false;
    for c in html.chars() {
        match c {
            '<' => dans = true,
            '>' => dans = false,
            c if !dans => t.push(c),
            _ => {}
        }
    }
    let t = t.replace("&amp;", "&").replace("&#x27;", "'").replace("&#39;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// L'adresse réelle d'un lien de DuckDuckGo (« //duckduckgo.com/l/?uddg=… »).
fn vraie_adresse(href: &str) -> String {
    let href = href.replace("&amp;", "&");
    match href.split_once("uddg=") {
        Some((_, u)) => decoder_pourcent(u.split('&').next().unwrap_or("")),
        None => href,
    }
}

/// Les `n` premiers résultats d'une page DuckDuckGo en HTML (html.duckduckgo.com), avec leur
/// extrait. Les publicités sont sautées, une adresse ne vient qu'une fois.
pub fn resultats(html: &str, n: usize) -> Vec<Resultat> {
    let mut r: Vec<Resultat> = Vec::new();
    // Chaque résultat commence par son lien de titre « result__a ».
    let morceaux: Vec<&str> = html.split("class=\"result__a\"").skip(1).collect();
    for m in morceaux {
        if r.len() >= n {
            break;
        }
        let Some(fin_balise) = m.find('>') else { continue };
        let balise = &m[..fin_balise];
        let Some(h) = balise.find("href=\"") else { continue };
        let href = balise[h + 6..].split('"').next().unwrap_or("");
        if href.contains("/y.js") || href.contains("ad_domain") {
            continue;
        }
        let url = vraie_adresse(href);
        let Some(fin_lien) = m.find("</a>") else { continue };
        let titre = texte_de(&m[fin_balise + 1..fin_lien]);
        let extrait = m
            .find("result__snippet")
            .and_then(|i| {
                let s = &m[i..];
                let d = s.find('>')? + 1;
                let f = s.find("</a>").or_else(|| s.find("</div>"))?;
                (d <= f).then(|| texte_de(&s[d..f]))
            })
            .unwrap_or_default();
        if url.starts_with("http") && !r.iter().any(|x| x.url == url) {
            r.push(Resultat { titre, url, extrait });
        }
    }
    r
}

// ---------------------------------------------------------------------------------------
// Éviter les fausses informations
// ---------------------------------------------------------------------------------------

/// Sites satiriques ou parodiques connus : jamais une source, même s'ils sont en tête.
const SATIRIQUES: &[&str] = &[
    "legorafi.fr", "nordpresse.be", "theonion.com", "babylonbee.com", "clickhole.com", "thebeaverton.com", "waterfordwhispersnews.com", "newsthump.com",
    "thedailymash.co.uk", "worldnewsdailyreport.com", "empirenews.net", "nationalreport.net", "huzlers.com", "duffelblog.com", "newsbiscuit.com",
];
/// Sites connus pour diffuser de fausses informations (relevés par les vérificateurs) :
/// classés en bas, jamais une source.
const DOUTEUX: &[&str] = &[
    "infowars.com", "naturalnews.com", "beforeitsnews.com", "yournewswire.com", "newspunch.com", "lesmoutonsenrages.fr", "reseauinternational.net", "wikistrike.com",
    "worldtruth.tv", "collective-evolution.com",
];
/// Sources reconnues : encyclopédies, sites officiels, instituts, presse et agences.
const FIABLES: &[&str] = &[
    "wikipedia.org", "britannica.com", "larousse.fr", "universalis.fr", "europa.eu", "who.int", "un.org", "unesco.org", "insee.fr", "cnrs.fr", "inserm.fr", "pasteur.fr",
    "service-public.fr", "ameli.fr", "vidal.fr", "nih.gov", "nasa.gov", "esa.int", "lemonde.fr", "lefigaro.fr", "liberation.fr", "francetvinfo.fr", "radiofrance.fr",
    "afp.com", "reuters.com", "apnews.com", "bbc.co.uk", "bbc.com", "theguardian.com", "nytimes.com", "nationalgeographic.com", "nationalgeographic.fr", "futura-sciences.com",
    "sciencesetavenir.fr", "mayoclinic.org", "louvre.fr", "bnf.fr", "culture.gouv.fr", "imdb.com", "allocine.fr",
];

/// Le domaine d'une adresse (« fr.wikipedia.org » → « wikipedia.org »).
fn domaine_de(url: &str) -> String {
    crate::page_outils::hote(url).map(|h| crate::page_outils::domaine(&h)).unwrap_or_default()
}

fn dans(liste: &[&str], url: &str) -> bool {
    let h = crate::page_outils::hote(url).unwrap_or_default();
    liste.iter().any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

/// Ce que vaut une source : 1 reconnue, 0 inconnue, −1 douteuse, `None` satirique (écartée).
pub fn fiabilite(url: &str) -> Option<i8> {
    let h = crate::page_outils::hote(url).unwrap_or_default();
    if dans(SATIRIQUES, url) {
        return None;
    }
    if dans(DOUTEUX, url) {
        return Some(-1);
    }
    let officiel = h.ends_with(".gouv.fr") || h.ends_with(".gov") || h.ends_with(".gov.uk") || h.ends_with(".edu") || h.ends_with(".gouv.qc.ca") || h.ends_with(".admin.ch");
    Some(if officiel || dans(FIABLES, url) { 1 } else { 0 })
}

/// Les mots qui portent l'information d'une phrase et que la question ne dit pas : noms
/// propres et nombres d'abord (« Vinci », « 1885 »), sinon les autres mots pleins.
fn mots_de_reponse(phrase: &str, question: &std::collections::HashSet<String>) -> (Vec<String>, Vec<String>) {
    let mut forts = Vec::new();
    // Les petits mots qui prennent une majuscule en tête de phrase : pas des noms propres.
    const TETES: &[&str] = &[
        "le", "la", "les", "un", "une", "des", "du", "de", "ce", "cet", "cette", "ces", "il", "elle", "ils", "elles", "on", "en", "au", "aux", "dans", "pour", "avec", "depuis",
        "selon", "après", "avant", "plusieurs", "chaque", "son", "sa", "ses", "leur", "leurs", "mais", "bien", "dès", "lors", "entre", "par", "sur", "the", "a", "an", "this",
        "that", "these", "those", "it", "he", "she", "they", "there", "their", "his", "her", "its", "in", "on", "at", "of", "for", "with", "from", "after", "before", "since",
        "when", "while", "although", "however", "today", "is", "was", "who", "what", "which", "voici", "article",
    ];
    for m in phrase.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'' && c != '’').flat_map(|m| m.split(['\'', '’'])) {
        let m = m.trim_matches('-');
        let nom = m.chars().next().is_some_and(char::is_uppercase) && m.chars().count() > 1 && !TETES.contains(&m.to_lowercase().as_str());
        let fort = m.chars().any(|c| c.is_ascii_digit()) || nom;
        if fort {
            let c = mots_cles(m).into_iter().next().unwrap_or_else(|| m.to_lowercase());
            if !question.contains(&c) && !forts.contains(&c) {
                forts.push(c);
            }
        }
    }
    let faibles = mots_cles(phrase).into_iter().filter(|m| !question.contains(m) && !forts.contains(m)).collect();
    (forts, faibles)
}

/// La question attend-elle un nombre (date, année, quantité) ?
fn attend_un_nombre(question: &str) -> bool {
    let q = format!(" {} ", question.to_lowercase());
    [" combien ", " quand ", " en quelle année ", " quelle année ", " quelle date ", " date de ", " hauteur ", " distance ", " how many ", " how much ", " when ", " what year ", " which year ", " how tall ", " how long ", " how far "]
        .iter()
        .any(|m| q.contains(m))
}

/// Une phrase est confirmée si une autre source, d'un autre domaine, reprend ce qu'elle
/// apporte : un de ses nombres quand la question attend un nombre, sinon un de ses noms
/// propres (deux de ses mots pleins quand elle n'en a pas). `autres` : (domaine, mots du
/// texte) de chaque source.
fn confirmee(phrase: &str, domaine: &str, question: &str, autres: &[(String, std::collections::HashSet<String>)]) -> bool {
    let (forts, faibles) = mots_de_reponse(phrase, &mots_cles(question));
    let ailleurs = |m: &String| autres.iter().any(|(d, mots)| d != domaine && mots.contains(m));
    let (nombres, noms): (Vec<&String>, Vec<&String>) = forts.iter().partition(|m| m.chars().any(|c| c.is_ascii_digit()));
    if attend_un_nombre(question) && !nombres.is_empty() {
        return nombres.iter().any(|m| ailleurs(m));
    }
    if !noms.is_empty() {
        return noms.iter().any(|m| ailleurs(m));
    }
    autres.iter().filter(|(d, _)| d != domaine).any(|(_, mots)| faibles.iter().filter(|m| mots.contains(*m)).count() >= 2)
}

/// Ne garde, de chaque page, que les phrases confirmées par une source indépendante ; les sites
/// satiriques et douteux sont écartés, comme témoins aussi. `temoins` : d'autres textes (les
/// extraits du moteur) qui peuvent confirmer sans être cités.
pub fn garder_le_confirme(question: &str, pages: &[PageTrouvee], temoins: &[PageTrouvee]) -> Vec<PageTrouvee> {
    let sures = |p: &&PageTrouvee| fiabilite(&p.url).is_some_and(|f| f >= 0);
    let autres: Vec<(String, std::collections::HashSet<String>)> =
        pages.iter().chain(temoins).filter(sures).map(|p| (domaine_de(&p.url), mots_cles(&p.texte).into_iter().chain(mots_de_reponse(&p.texte, &Default::default()).0).collect())).collect();
    pages
        .iter()
        .filter(sures)
        .filter_map(|p| {
            let d = domaine_de(&p.url);
            let gardees: Vec<String> = crate::resumeur::phrases_du_texte(&p.texte).into_iter().filter(|ph| {
                let ok = confirmee(ph, &d, question, &autres);
                if std::env::var_os("PIOUPIOU_TRACE").is_some() {
                    eprintln!("{} [{d}] {:?} {ph}", if ok { "✓" } else { "✗" }, mots_de_reponse(ph, &mots_cles(question)).0);
                }
                ok
            }).collect();
            (!gardees.is_empty()).then(|| PageTrouvee { titre: p.titre.clone(), url: p.url.clone(), texte: gardees.join("\n") })
        })
        .collect()
}

fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    let (mut p, mut na, mut nb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        p += x * y;
        na += x * x;
        nb += y * y;
    }
    p / (na.sqrt() * nb.sqrt()).max(1e-6)
}

/// Poids des parts du classement : sens, mots de la question repris, place donnée par le moteur.
/// Choisis le 28/11 sur 50 demandes écrites à la main : l'ordre du moteur compte autant qu'un
/// demi-point de sens, pour ne pas reculer une bonne page qu'il met en tête.
pub const POIDS_SENS: f32 = 0.5;
pub const POIDS_MOTS: f32 = 0.5;
pub const POIDS_PLACE: f32 = 0.1;
/// Une source reconnue monte d'autant, une source douteuse descend d'autant.
pub const POIDS_FIABLE: f32 = 0.15;

impl Assistant {
    /// La note d'un résultat pour la demande (plus haut : plus pertinent).
    pub fn note_resultat(&self, demande: &str, r: &Resultat, place: usize) -> f32 {
        self.note_avec(demande, r, place, (POIDS_SENS, POIDS_MOTS, POIDS_PLACE))
    }

    /// La note avec d'autres poids (sens, mots repris, place), pour les mesures.
    pub fn note_avec(&self, demande: &str, r: &Resultat, place: usize, (ps, pm, pp): (f32, f32, f32)) -> f32 {
        let texte = format!("{} {}", r.titre, r.extrait);
        let cles = mots_cles(demande);
        let repris = if cles.is_empty() { 0.0 } else { mots_cles(&texte).intersection(&cles).count() as f32 / cles.len() as f32 };
        let sens = crate::modele::sens_installe().map_or(0.0, |e| {
            use crate::preentrainement::Sens;
            cosinus(&e.sens(demande), &e.sens(&texte))
        });
        let fiable = fiabilite(&r.url).unwrap_or(-1) as f32;
        ps * sens + pm * repris - pp * place as f32 + POIDS_FIABLE * fiable
    }

    /// Les résultats, les plus pertinents pour la demande en tête.
    pub fn classer_resultats(&self, demande: &str, resultats: &[Resultat]) -> Vec<Resultat> {
        self.classer_avec(demande, resultats, (POIDS_SENS, POIDS_MOTS, POIDS_PLACE))
    }

    pub fn classer_avec(&self, demande: &str, resultats: &[Resultat], poids: (f32, f32, f32)) -> Vec<Resultat> {
        let mut notes: Vec<(f32, &Resultat)> = resultats.iter().enumerate().map(|(i, r)| (self.note_avec(demande, r, i, poids), r)).collect();
        notes.sort_by(|a, b| b.0.total_cmp(&a.0));
        notes.into_iter().map(|(_, r)| r.clone()).collect()
    }

    /// La réponse tirée des seuls extraits du moteur, avec leurs sources ; `None` s'ils ne
    /// suffisent pas (il faut alors lire les pages). Mêmes garde-fous que pour les pages.
    pub fn repondre_par_extraits(&self, demande: &str, resultats: &[Resultat]) -> Option<String> {
        let pages = pages_des_extraits(resultats);
        if pages.is_empty() {
            return None;
        }
        self.resumer_recherche(demande, &pages)
    }

    /// Les pages à donner à [`super::appels::Entree::pages_web`] pour cette demande : la requête
    /// nettoyée part au moteur, ses résultats sont classés, puis les 3 premiers extraits s'ils
    /// suffisent à répondre (aucun téléchargement), sinon les 3 premières pages, lues en même
    /// temps. `charger` est la fonction de l'appli qui télécharge une adresse (à travers son
    /// pare-feu) et rend son HTML ; `lisible` décode le texte des pages (toutes les entités,
    /// avec le décodeur de l'appli). Vide si le moteur ne répond pas.
    pub fn pages_pour_la_demande(&self, demande: &str, charger: &(dyn Fn(&str) -> Option<String> + Sync), lisible: fn(&str) -> String) -> Vec<PageTrouvee> {
        // Un texte collé ou joint, ou ce qui est à mettre dans un document, ne quitte jamais l'ordinateur.
        if porte_un_texte(demande) || demande_un_document(demande) {
            return Vec::new();
        }
        // Une demande d'actualité : les flux RSS de sources reconnues, pas le moteur.
        if self.pour_actualite(demande)
            && let Some(d) = super::actualite::lire(demande)
        {
            return super::actualite::pages(&d, charger);
        }
        let q: String = url::form_urlencoded::byte_serialize(requete(demande).as_bytes()).collect();
        let Some(html) = charger(&format!("https://html.duckduckgo.com/html/?q={q}")) else { return Vec::new() };
        self.pages_des_resultats(demande, &resultats(&html, 10), charger, lisible)
    }

    /// La suite de [`Self::pages_pour_la_demande`], une fois les résultats du moteur lus. Les sites
    /// satiriques sont écartés ; chaque phrase gardée doit être confirmée par une autre source
    /// (un autre domaine), parmi les extraits et les pages lues. Rien de confirmé : vide.
    pub fn pages_des_resultats(&self, demande: &str, resultats: &[Resultat], charger: &(dyn Fn(&str) -> Option<String> + Sync), lisible: fn(&str) -> String) -> Vec<PageTrouvee> {
        let sures: Vec<Resultat> = resultats.iter().filter(|r| fiabilite(&r.url).is_some_and(|f| f >= 0)).cloned().collect();
        let classes = self.classer_resultats(demande, &sures);
        // Les 3 premiers, chacun d'un site différent : des sources indépendantes.
        let mut premiers: Vec<Resultat> = Vec::new();
        for r in &classes {
            if premiers.len() < 3 && !premiers.iter().any(|p| domaine_de(&p.url) == domaine_de(&r.url)) {
                premiers.push(r.clone());
            }
        }
        let premiers = &premiers[..];
        // Tous les extraits servent de témoins ; les 3 premiers peuvent être cités.
        let temoins = pages_des_extraits(&classes);
        let extraits = garder_le_confirme(demande, &pages_des_extraits(premiers), &temoins);
        let reponse = (!extraits.is_empty()).then(|| self.resumer_recherche(demande, &extraits)).flatten();
        if std::env::var_os("PIOUPIOU_TRACE").is_some() {
            eprintln!("extraits gardés {} / réponse : {reponse:?}", extraits.len());
        }
        if reponse.is_some() {
            return extraits;
        }
        garder_le_confirme(demande, &lire_pages(premiers, charger, lisible), &temoins)
    }

    /// Tout le chemin, jusqu'à la réponse sourcée. Une réponse trouvée reste 10 minutes en
    /// mémoire : la même demande revient aussitôt.
    pub fn chercher_sur_le_web(&self, demande: &str, charger: &(dyn Fn(&str) -> Option<String> + Sync), lisible: fn(&str) -> String) -> Option<String> {
        if self.pour_actualite(demande) {
            return super::actualite::point_des_pages(demande, &self.pages_pour_la_demande(demande, charger, lisible));
        }
        let cle = requete(demande).to_lowercase();
        if let Some(r) = CACHE.lock().ok().and_then(|c| c.get(&cle).filter(|(t, _)| t.elapsed() < GARDE).map(|(_, r)| r.clone())) {
            return Some(r);
        }
        let reponse = self.resumer_recherche(demande, &self.pages_pour_la_demande(demande, charger, lisible))?;
        if let Ok(mut c) = CACHE.lock() {
            if c.len() > 256 {
                c.clear();
            }
            c.insert(cle, (Instant::now(), reponse.clone()));
        }
        Some(reponse)
    }
}

/// Les extraits du moteur, comme des pages courtes (un extrait coupé finit par « … »).
pub fn pages_des_extraits(resultats: &[Resultat]) -> Vec<PageTrouvee> {
    resultats
        .iter()
        .filter(|r| !r.extrait.is_empty())
        .map(|r| {
            let t = r.extrait.trim();
            let texte = match t.strip_suffix("...") {
                Some(debut) => format!("{}…", debut.trim_end()),
                None => t.to_string(),
            };
            PageTrouvee { titre: r.titre.clone(), url: r.url.clone(), texte }
        })
        .collect()
}

/// Les pages des résultats, téléchargées en même temps, en texte lisible.
pub fn lire_pages(resultats: &[Resultat], charger: &(dyn Fn(&str) -> Option<String> + Sync), lisible: fn(&str) -> String) -> Vec<PageTrouvee> {
    std::thread::scope(|s| {
        let fils: Vec<_> = resultats
            .iter()
            .map(|r| {
                s.spawn(move || {
                    let html = charger(&r.url)?;
                    Some(PageTrouvee { titre: r.titre.clone(), url: r.url.clone(), texte: lisible(&crate::resumeur::html_en_texte(&html)) })
                })
            })
            .collect();
        fils.into_iter().filter_map(|f| f.join().ok().flatten()).collect()
    })
}

/// Une réponse trouvée reste en mémoire 10 minutes (même demande : réponse immédiate).
const GARDE: Duration = Duration::from_secs(600);
static CACHE: std::sync::LazyLock<Mutex<HashMap<String, (Instant, String)>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requete_sans_consigne() {
        assert_eq!(requete("Peux-tu me dire qui a inventé l'imprimerie ?"), "qui a inventé l'imprimerie ?");
        assert_eq!(requete("Cherche sur internet la date de naissance de Napoléon"), "la date de naissance de Napoléon");
        assert_eq!(requete("Please look up who composed the Moonlight Sonata"), "who composed the Moonlight Sonata");
        assert_eq!(requete("Can you tell me what the tallest mountain in Africa is?"), "what the tallest mountain in Africa is?");
        assert_eq!(requete("Qui a peint la Joconde ?"), "Qui a peint la Joconde ?");
        // Trop court sans la consigne : la demande reste telle quelle.
        assert_eq!(requete("cherche Rust"), "cherche Rust");
    }

    #[test]
    fn un_texte_colle_ne_part_jamais() {
        for d in [
            "Qui est le client ?\n\nAtelier Bourdin, facture F-2026-0417",
            "Quel est le loyer ? Madame Perrin loue à Monsieur Haddad un appartement de 48 m² pour 720 € par mois",
            "Total de janvier ?\nVille;Janvier\nLyon;120",
            "Résume ce document\n\n<<<pieces-jointes>>>\n[Pièce jointe] a.txt",
            "Explique simplement ce texte : le locataire peut donner congé à tout moment avec un préavis d'un mois au bailleur",
            "Que veut dire « le locataire est tenu de s'assurer contre les risques locatifs et d'en justifier » ?",
        ] {
            assert!(porte_un_texte(d), "{d}");
        }
        for d in ["Qui a écrit Les Misérables ?", "Bonjour,\nqui a peint la Joconde ?\nMerci", "Quelle est la capitale de l'Australie ?", "Que veut dire « carpe diem » ?"] {
            assert!(!porte_un_texte(d), "{d}");
        }
    }

    #[test]
    fn un_document_a_ecrire_ne_part_jamais() {
        for d in ["Écris mon CV : Samir Haddad, soudeur, permis B.", "Peux-tu m'écrire une lettre de résiliation pour FitClub ?", "I need a complaint letter about my kettle, order C-7714.", "Il me faut une attestation d'employeur pour Marc Villeneuve", "Rédige une déclaration sur l'honneur pour Odile Perrin"] {
            assert!(demande_un_document(d), "{d}");
        }
        for d in ["Comment rédiger une lettre de résiliation ?", "Qui a écrit Les Misérables ?", "How do I write a complaint letter?", "Écris un article sur Napoléon", "Qui a inventé le courrier ?"] {
            assert!(!demande_un_document(d), "{d}");
        }
    }

    #[test]
    fn sources_fiables_ou_non() {
        assert_eq!(fiabilite("https://www.legorafi.fr/2026/x"), None);
        assert_eq!(fiabilite("https://www.naturalnews.com/x"), Some(-1));
        assert_eq!(fiabilite("https://fr.wikipedia.org/wiki/X"), Some(1));
        assert_eq!(fiabilite("https://www.economie.gouv.fr/x"), Some(1));
        assert_eq!(fiabilite("https://blog-de-paul.fr/x"), Some(0));
        // « legorafi.fr » ne déteint pas sur un domaine qui finit pareil.
        assert_eq!(fiabilite("https://paslegorafi.fr/x"), Some(0));
    }

    #[test]
    fn seul_le_confirme_reste() {
        let p = |url: &str, texte: &str| PageTrouvee { titre: String::new(), url: url.into(), texte: texte.into() };
        let pages = [
            p("https://www.legorafi.fr/a", "Les Fleurs du mal ont été écrites par Jean-Claude Van Damme."),
            p("https://site-a.fr/b", "Montréal a été fondée en 1498 par des explorateurs."),
            p("https://fr.wikipedia.org/c", "Montréal est fondée en 1642 par Paul de Chomedey de Maisonneuve."),
            p("https://www.britannica.com/d", "Montreal was founded in 1642 as Ville-Marie."),
        ];
        let gardees = garder_le_confirme("En quelle année a été fondée Montréal ?", &pages, &[]);
        let urls: Vec<&str> = gardees.iter().map(|p| p.url.as_str()).collect();
        assert_eq!(urls, ["https://fr.wikipedia.org/c", "https://www.britannica.com/d"]);
        // Une source seule n'est jamais gardée.
        assert!(garder_le_confirme("Qui a fondé la boulangerie Martin ?", &[p("https://annuaire.fr/m", "La boulangerie Martin a été fondée par Paul Martin en 1952.")], &[]).is_empty());
    }

    #[test]
    fn resultats_avec_extrait() {
        let html = r#"<a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ffr.wikipedia.org%2Fwiki%2FLa_Joconde&amp;rut=x">La Joconde — Wikipédia</a>
            <a class="result__snippet" href="x"><b>La</b> <b>Joconde</b> est un tableau de Léonard de Vinci, réalisé entre 1503 et 1506 ...</a>
            <a rel="nofollow" class="result__a" href="https://duckduckgo.com/y.js?ad_domain=pub">Publicité</a>
            <a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexemple.fr%2F&amp;rut=y">Exemple &amp; Cie</a>"#;
        let r = resultats(html, 10);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].url, "https://fr.wikipedia.org/wiki/La_Joconde");
        assert_eq!(r[0].extrait, "La Joconde est un tableau de Léonard de Vinci, réalisé entre 1503 et 1506 ...");
        assert_eq!(r[1].titre, "Exemple & Cie");
        assert_eq!(r[1].extrait, "");
    }
}
