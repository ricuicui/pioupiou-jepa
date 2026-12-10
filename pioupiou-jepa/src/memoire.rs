// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Mémoire de conversation : retrouver ce que la personne a dit plus tôt (« comment s'appelle
//! mon chien, déjà ? », « rappelle-moi le jour de ma réunion »).
//!
//! La conversation arrive écrite en texte devant le nouveau message, comme Ricuicui et le banc
//! local l'écrivent :
//!
//! ```text
//! Conversation jusqu'ici :
//! Utilisateur : Mon chien s'appelle Filou.
//! Assistant : Joli nom !
//!
//! Nouveau message : Comment s'appelle mon chien ?
//! ```
//!
//! C'est l'aiguilleur JEPA qui décide d'appeler cet outil (tâche `conversation.rappel`, lue sur
//! le nouveau message seul). L'outil, lui :
//! 1. reconnaît ce qui est demandé (un nom, la ville, un jour, une date, une heure, un code, une
//!    salle) et de quoi (« mon chien », « ma réunion ») ;
//! 2. relève, dans les phrases de la personne seulement (jamais celles de l'assistant), celles
//!    qui disent une valeur de cette sorte ;
//! 3. garde la phrase qui parle de la même chose, et vérifie avec le sens JEPA que c'est bien,
//!    parmi toutes les phrases porteuses d'une valeur, la plus proche de la question ;
//! 4. suit une correction plus loin (« finalement, c'est jeudi ») ;
//! 5. ne répond que si une seule valeur reste. Au moindre doute (deux valeurs, une question qui
//!    demande un calcul, un fait nouveau dans la question), rien.

/// Une conversation lue : les phrases de la personne, dans l'ordre, et son nouveau message.
#[derive(Debug, Clone, PartialEq)]
pub struct Conversation {
    pub dits: Vec<String>,
    pub message: String,
    pub en: bool,
    /// Tout le fil, dans l'ordre (vrai : la personne, faux : l'assistant). L'assistant n'est
    /// jamais une source de faits ; seuls ses noms proposés servent, quand la personne en choisit un.
    pub fil: Vec<(bool, String)>,
}

/// Le sens JEPA des phrases déjà lues, gardé en mémoire : une phrase de la conversation n'est
/// encodée qu'une fois, même si on lui pose dix questions. Au plus `CACHE_MAX` phrases (les plus
/// anciennes sortent d'abord). Un seul encodeur de sens est installé par programme.
pub const CACHE_MAX: usize = 1024;

type Cache = (std::collections::HashMap<String, std::sync::Arc<Vec<f32>>>, std::collections::VecDeque<String>);

fn cache() -> &'static std::sync::Mutex<Cache> {
    static C: std::sync::OnceLock<std::sync::Mutex<Cache>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

/// Le sens d'un texte, pris dans le cache, sinon calculé par `enc` puis rangé. Le calcul se
/// fait hors du verrou : deux fils peuvent encoder en même temps.
pub fn sens_en_cache(t: &str, enc: &dyn Fn(&str) -> Vec<f32>) -> std::sync::Arc<Vec<f32>> {
    if let Some(v) = cache().lock().ok().and_then(|c| c.0.get(t).cloned()) {
        return v;
    }
    let v = std::sync::Arc::new(enc(t));
    if let Ok(mut c) = cache().lock()
        && !c.0.contains_key(t)
    {
        c.0.insert(t.to_string(), v.clone());
        c.1.push_back(t.to_string());
        while c.1.len() > CACHE_MAX {
            if let Some(vieux) = c.1.pop_front() {
                c.0.remove(&vieux);
            }
        }
    }
    v
}

/// Nombre de phrases dans le cache (pour les tests et le diagnostic).
pub fn taille_cache() -> usize {
    cache().lock().map(|c| c.0.len()).unwrap_or(0)
}

/// Prépare en tâche de fond le sens des phrases d'un message (à appeler quand la personne
/// envoie un message) : la question suivante trouvera tout dans le cache. Ne bloque jamais :
/// sans encodeur installé, rien n'est fait.
pub fn prechauffer(message: &str) {
    let Some(enc) = crate::modele::sens_installe() else { return };
    let ps = phrases(message);
    if ps.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new().name("memoire-sens".into()).spawn(move || {
        for p in ps {
            sens_en_cache(&p, &|t: &str| enc.encoder(t));
        }
    });
}

// ——— Souvenirs gardés sur le disque, d'une session à l'autre ———
//
// L'appli choisit le fichier (`installer_fichier`) ; sans cela, rien n'est gardé. Les messages
// de la personne (jamais ceux de l'assistant) sont chiffrés par le coffre de Pioupiou
// (AES-256-GCM), dans les mêmes limites que la conversation : les 20 derniers, 8 000 caractères.
// L'écriture se fait dans un fil à part : elle ne bloque jamais l'interface.

struct Souvenirs {
    chemin: std::path::PathBuf,
    dits: Vec<String>,
}

fn souvenirs_globaux() -> &'static std::sync::Mutex<Option<Souvenirs>> {
    static S: std::sync::OnceLock<std::sync::Mutex<Option<Souvenirs>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

thread_local! {
    static DEDANS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Garde les derniers messages dans les limites (`MAX_MESSAGES`, `MAX_CARACTERES`).
fn borner(dits: &mut Vec<String>) {
    if dits.len() > MAX_MESSAGES {
        dits.drain(..dits.len() - MAX_MESSAGES);
    }
    let mut total = 0;
    let garder = dits.iter().rev().take_while(|d| {
        total += d.chars().count();
        total <= MAX_CARACTERES
    }).count();
    dits.drain(..dits.len() - garder);
}

/// Lit les souvenirs d'un fichier (chiffré) ; un fichier absent ou abîmé donne une mémoire vide.
pub fn lire_fichier(chemin: &std::path::Path) -> Vec<String> {
    let Ok(o) = std::fs::read(chemin) else { return vec![] };
    let Ok(clair) = crate::coffre::dechiffrer(&o) else { return vec![] };
    let mut v: Vec<String> = serde_json::from_slice(&clair).unwrap_or_default();
    borner(&mut v);
    v
}

/// Écrit les souvenirs (chiffrés), d'abord dans un fichier à côté puis renommé : un arrêt
/// pendant l'écriture ne laisse jamais un fichier à moitié écrit.
pub fn ecrire_fichier(chemin: &std::path::Path, dits: &[String]) -> Result<(), String> {
    let clair = serde_json::to_vec(dits).map_err(|e| e.to_string())?;
    let o = crate::coffre::chiffrer(&clair)?;
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = chemin.with_extension("tmp");
    std::fs::write(&tmp, o).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, chemin).map_err(|e| e.to_string())
}

/// L'appli donne le fichier des souvenirs (par ex. `…/Application Support/ricuicui/pioupiou-memoire.bin`) :
/// ils sont relus, puis chaque nouveau message y est gardé. Rend le nombre de messages relus.
pub fn installer_fichier(chemin: &std::path::Path) -> usize {
    let dits = lire_fichier(chemin);
    let n = dits.len();
    if let Ok(mut g) = souvenirs_globaux().lock() {
        *g = Some(Souvenirs { chemin: chemin.to_path_buf(), dits });
    }
    n
}

/// Les souvenirs en mémoire (vide si aucun fichier n'est installé).
pub fn souvenirs() -> Vec<String> {
    souvenirs_globaux().lock().ok().and_then(|g| g.as_ref().map(|s| s.dits.clone())).unwrap_or_default()
}

/// Tout oublier : la mémoire et le fichier sont vidés (le fichier reste, vide et chiffré).
pub fn oublier() {
    if let Ok(mut g) = souvenirs_globaux().lock()
        && let Some(s) = g.as_mut()
    {
        s.dits.clear();
    }
    enregistrer();
}

/// Écrit sur le disque les souvenirs tels qu'ils sont maintenant. Une seule écriture à la fois, et
/// l'état est relu juste avant d'écrire : un fil en retard ne remet jamais un message oublié (30/11).
fn enregistrer() {
    static ECRITURE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _seul = ECRITURE.lock();
    let etat = souvenirs_globaux().lock().ok().and_then(|g| g.as_ref().map(|s| (s.chemin.clone(), s.dits.clone())));
    if let Some((chemin, dits)) = etat {
        let _ = ecrire_fichier(&chemin, &dits);
    }
}

/// Les souvenirs servent à cette demande : un fichier est installé (même encore vide), la liaison
/// « memoire.souvenirs » passe, et on n'est pas déjà dans un appel imbriqué.
pub fn souvenirs_actifs() -> bool {
    !DEDANS.with(|d| d.get())
        && super::etoile::est_reliee(super::etoile::Liaison::MemoireSouvenirs)
        && souvenirs_globaux().lock().is_ok_and(|g| g.is_some())
}

/// La demande précédée des souvenirs, s'il y en a et qu'on n'est pas déjà dans un appel
/// imbriqué. Les messages déjà présents dans la conversation envoyée ne sont pas répétés.
pub fn avec_souvenirs(demande: &str) -> Option<String> {
    if DEDANS.with(|d| d.get()) {
        return None;
    }
    let anciens = souvenirs();
    if anciens.is_empty() {
        return None;
    }
    let (deja, message, en) = match lire(demande) {
        Some(c) => (c.dits, c.message, c.en),
        None => (vec![], demande.trim().to_string(), crate::outils::anglais(demande)),
    };
    let qui = if en { "User" } else { "Utilisateur" };
    let mut t = String::from(if en { "Conversation so far:\n" } else { "Conversation jusqu'ici :\n" });
    // 07/12 : la demande en cours, déjà retenue par un envoi précédent, n'est jamais son propre
    // souvenir (« Mets le mode sombre… » répondu par « D'après ce que tu m'as dit : « Mets le mode sombre… » »).
    let meme = |a: &String| a.trim().eq_ignore_ascii_case(message.trim());
    for d in anciens.iter().filter(|a| !deja.contains(a) && !meme(a)).chain(deja.iter()) {
        // Un message sur plusieurs lignes reste un seul message.
        t.push_str(&format!("{qui} : {}\n", d.replace('\n', " ")));
    }
    t.push_str(if en { "\nNew message: " } else { "\nNouveau message : " });
    t.push_str(&message);
    Some(t)
}

/// Exécute `f` sans ajouter de souvenirs aux appels imbriqués.
pub fn sans_souvenirs<T>(f: impl FnOnce() -> T) -> T {
    DEDANS.with(|d| d.set(true));
    let r = f();
    DEDANS.with(|d| d.set(false));
    r
}

/// Retient le nouveau message de la personne (celui de la demande, sans la conversation
/// jointe), puis enregistre le fichier dans un fil à part.
pub fn retenir(demande: &str) {
    let message = lire(demande).map(|c| c.message).unwrap_or_else(|| demande.trim().to_string());
    if message.is_empty() {
        return;
    }
    let retenu = souvenirs_globaux().lock().is_ok_and(|mut g| {
        g.as_mut().is_some_and(|s| {
            s.dits.push(message);
            borner(&mut s.dits);
            true
        })
    });
    if retenu {
        let _ = std::thread::Builder::new().name("memoire-disque".into()).spawn(enregistrer);
    }
}

/// Au plus ce nombre de messages de la personne sont gardés (les derniers).
pub const MAX_MESSAGES: usize = 20;
/// Au plus ce nombre de caractères sont gardés en tout (les messages les plus récents).
pub const MAX_CARACTERES: usize = 8_000;

/// La conversation écrite devant le nouveau message, s'il y en a une.
pub fn lire(demande: &str) -> Option<Conversation> {
    let t = demande.trim_start();
    let (corps, en) = if let Some(r) = t.strip_prefix("Conversation jusqu'ici :") {
        (r, false)
    } else if let Some(r) = t.strip_prefix("Conversation so far:") {
        (r, true)
    } else {
        return None;
    };
    let marque = if en { "\nNew message:" } else { "\nNouveau message :" };
    let i = corps.rfind(marque)?;
    let (avant, message) = (&corps[..i], corps[i + marque.len()..].trim());
    let mut dits = Vec::new();
    let mut fil: Vec<(bool, String)> = Vec::new();
    for l in avant.lines() {
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        if let Some(x) = l.strip_prefix("Utilisateur :").or_else(|| l.strip_prefix("User :")).or_else(|| l.strip_prefix("User:")) {
            dits.push(x.trim().to_string());
            fil.push((true, x.trim().to_string()));
        } else if let Some(x) = l.strip_prefix("Assistant :").or_else(|| l.strip_prefix("Assistant:")) {
            // Ce que l'assistant a dit n'est jamais une source.
            fil.push((false, x.trim().to_string()));
        } else if let Some((qui, d)) = fil.last_mut() {
            // Suite d'un message sur plusieurs lignes : elle appartient à celui qui parlait (08/12 :
            // la suite d'une réponse de l'assistant n'est jamais rangée dans les phrases de la personne).
            d.push('\n');
            d.push_str(l);
            if *qui && let Some(d) = dits.last_mut() {
                d.push('\n');
                d.push_str(l);
            }
        }
    }
    // Mémoire limitée : seulement les derniers messages de la personne, et pas plus de
    // `MAX_CARACTERES` en tout (les plus récents d'abord). Ce qui est plus ancien est oublié.
    borner(&mut dits);
    if message.is_empty() || dits.is_empty() {
        return None;
    }
    // Le fil garde au plus les 2 × `MAX_MESSAGES` dernières lignes.
    if fil.len() > 2 * MAX_MESSAGES {
        fil.drain(..fil.len() - 2 * MAX_MESSAGES);
    }
    Some(Conversation { dits, message: message.to_string(), en, fil })
}

/// Le message relu avec ce que la personne a dit avant (ses messages, dans l'ordre, puis le
/// nouveau message), pour un outil qui a besoin des données d'avant.
fn racines(t: &str) -> Vec<String> {
    t.split(|ch: char| !ch.is_alphanumeric()).filter(|m| m.chars().count() >= 5).map(|m| m.to_lowercase().chars().take(5).collect()).collect()
}

/// Les phrases de la personne qui partagent un mot (5 premières lettres) avec la question (07/12).
pub fn dits_lies(c: &Conversation) -> Vec<&String> {
    let q = racines(&c.message);
    c.dits.iter().filter(|d| racines(d).iter().any(|r| q.contains(r))).collect()
}

/// Faut-il calculer sur le fil ? Au moins deux phrases liées à la question portent un nombre
/// (« 3 baguettes… 2 de plus ») ; une seule (« le four est à 180 degrés ») : un rappel suffit (07/12).
pub fn calcul_sur_le_fil(c: &Conversation) -> bool {
    // Un fil court (3 phrases ou moins) : toujours essayer le calcul, comme avant (banc public).
    if c.dits.len() <= 3 {
        return true;
    }
    let q = racines(&c.message);
    let lies = dits_lies(c);
    let bas = c.message.to_lowercase();
    let regroupe = ["tout", "total", "semaine", "reste", "aujourd", "ensemble", "left", "after", "après", "altogether", "per week", "in all", "need", "faut", "dois", "arriv"].iter().any(|m| bas.contains(m));
    let chiffre = |d: &String| d.chars().any(|x| x.is_ascii_digit());
    if lies.iter().filter(|d| chiffre(d)).count() < 2 {
        // 07/12 : « Combien il me reste ? », « À quelle heure j'arrive ? » : les faits à combiner ne
        // partagent pas toujours un mot avec la question (« kilos » / « kg ») ; tout le fil compte alors.
        return regroupe && c.dits.iter().filter(|d| chiffre(d)).count() == 2;
    }
    // Une phrase nettement plus proche que les autres (« Combien je cours le mercredi ? » →
    // « Le mercredi je cours 8 km ») : c'est un rappel, sauf si la question regroupe (« en tout »,
    // « par semaine », « reste », « aujourd'hui »…).
    let mut scores: Vec<usize> = lies.iter().map(|d| racines(d).iter().filter(|r| q.contains(r)).count()).collect();
    scores.sort_unstable_by(|a, b| b.cmp(a));
    regroupe || scores.len() < 2 || scores[0] == scores[1]
}

pub fn recomposer(c: &Conversation) -> String {
    // 07/12 : dans un long fil, seules les phrases qui partagent un mot avec la question (mêmes 5
    // premières lettres : « achetées » / « acheté ») servent ; sinon les nombres des autres sujets
    // (« 8 h 12 ») se mêlent au calcul. Si aucune ne partage de mot, tout le fil.
    let liees = dits_lies(c);
    let chiffrees = liees.iter().filter(|d| d.chars().any(|x| x.is_ascii_digit())).count();
    let dits: Vec<&String> = if chiffrees < 2 || c.dits.len() <= 3 { c.dits.iter().filter(|d| d.chars().any(|x| x.is_ascii_digit()) || c.dits.len() <= 3).collect() } else { liees };
    let mut t = String::new();
    for d in dits {
        let d = d.trim();
        t.push_str(d);
        if !d.ends_with(['.', '!', '?', ':']) {
            t.push('.');
        }
        t.push(' ');
    }
    t.push_str(&c.message);
    t
}

/// Les nombres d'un texte (chiffres ; et « un », « une », « one » dans une phrase sans chiffre,
/// où ils comptent : « un ami s'est désisté »).
#[allow(dead_code)]
fn nombres_dits(t: &str) -> Vec<f64> {
    let mut v = Vec::new();
    for p in phrases(t) {
        let m = mots(&p.replace(['\u{202f}', '\u{a0}'], ""));
        let chiffres: Vec<f64> = m.iter().filter_map(|x| x.bas.replace(',', ".").parse::<f64>().ok()).collect();
        if chiffres.is_empty() {
            let mots_nombres = [("un", 1.0), ("une", 1.0), ("one", 1.0), ("deux", 2.0), ("two", 2.0), ("trois", 3.0), ("three", 3.0)];
            for x in &m {
                if let Some((_, n)) = mots_nombres.iter().find(|(w, _)| *w == x.bas) {
                    v.push(*n);
                }
            }
        }
        v.extend(chiffres);
    }
    v
}

/// La réponse d'un outil à une suite de conversation. Pour un calcul, seul le résultat (après
/// le dernier « = ») est rendu. Depuis le 03/12 (cap de Tony : la meilleure hypothèse plutôt
/// qu'un silence), un calcul qui n'utilise pas chaque nombre dit est gardé aussi.
pub fn suite_sure(c: &Conversation, action: &str, texte: &str) -> Option<String> {
    if !action.starts_with("calcul") && action != "pourcentage" && action != "conversion.unites" {
        return Some(texte.to_string());
    }
    let _ = c;
    let resultat = texte.rsplit('=').next()?.trim();
    resultat.chars().any(|c| c.is_ascii_digit()).then(|| resultat.to_string())
}

/// Ce qui est demandé.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sorte {
    /// Le nom d'un proche, d'un animal (« mon chien »).
    Nom,
    /// Le nom de la personne elle-même.
    MonNom,
    Ville,
    Jour,
    Date,
    Heure,
    Code,
    Salle,
    /// Le surnom demandé (« appelle-moi Nanou », « call me Doc »).
    Surnom,
    /// Un mot de code, un mot secret (« the code word: blue falcon »).
    MotCode,
    /// D'où part, où arrive le sujet (« mon vol part de Nantes »).
    Depart,
    Arrivee,
    /// Le métier d'un proche (« mon voisin est boulanger »), 03/12.
    Metier,
    /// Qui la personne doit appeler (« je dois appeler le plombier »), 03/12.
    Appel,
    /// Le niveau, l'étage (« ma voiture est au niveau -2 »), 03/12.
    Niveau,
}

/// Des métiers, au singulier (français et anglais) : « il est X » ne se lit que pour eux.
const METIERS: &[&str] = &[
    "boulanger", "boulangère", "boulangere", "boucher", "bouchère", "plombier", "électricien", "electricien", "électricienne", "menuisier", "maçon", "macon", "peintre",
    "médecin", "medecin", "infirmier", "infirmière", "infirmiere", "dentiste", "pharmacien", "pharmacienne", "vétérinaire", "veterinaire", "kiné", "kinésithérapeute",
    "avocat", "avocate", "notaire", "comptable", "banquier", "banquière", "professeur", "professeure", "prof", "instituteur", "institutrice", "enseignant", "enseignante",
    "facteur", "factrice", "pompier", "policier", "policière", "gendarme", "cuisinier", "cuisinière", "serveur", "serveuse", "coiffeur", "coiffeuse", "fleuriste",
    "jardinier", "jardinière", "agriculteur", "agricultrice", "mécanicien", "mecanicien", "chauffeur", "pilote", "architecte", "ingénieur", "ingenieur", "ingénieure",
    "développeur", "developpeur", "développeuse", "journaliste", "photographe", "musicien", "musicienne", "chanteur", "chanteuse", "vendeur", "vendeuse", "caissier",
    "caissière", "libraire", "pâtissier", "patissier", "pâtissière", "charcutier", "secrétaire", "secretaire", "électricienne", "traducteur", "traductrice", "chirurgien",
    "baker", "butcher", "plumber", "electrician", "carpenter", "builder", "painter", "doctor", "nurse", "dentist", "pharmacist", "vet", "veterinarian", "physiotherapist",
    "lawyer", "solicitor", "accountant", "banker", "teacher", "professor", "postman", "firefighter", "firefighter", "policeman", "police officer", "cook", "chef",
    "waiter", "waitress", "hairdresser", "barber", "florist", "gardener", "farmer", "mechanic", "driver", "pilot", "architect", "engineer", "developer", "programmer",
    "journalist", "photographer", "musician", "singer", "shop assistant", "cashier", "librarian", "secretary", "translator", "surgeon", "nanny",
];

/// Ce qu'on appelle un voyage dans une question (« la date de mon déplacement »).
const VOYAGES: &[&str] = &["déplacement", "deplacement", "voyage", "départ", "depart", "séjour", "sejour", "trip", "journey", "travel"];

/// Une phrase qui dit un voyage de la personne (« je vais à Lyon », « I'm flying to Rome »).
fn dit_un_voyage(p: &str) -> bool {
    let b = format!(" {} ", mots(p).iter().map(|x| x.bas.as_str()).collect::<Vec<_>>().join(" "));
    [" je vais à ", " je vais a ", " je vais en ", " je pars ", " je partirai ", " i m going to ", " i am going to ", " i leave for ", " i m leaving for ", " i m flying to ", " i fly to ", " i m travelling to ", " i m traveling to "]
        .iter()
        .any(|x| b.contains(x))
}

/// Le niveau dit dans une phrase, signe compris (« niveau -2 », « level 3 », « au 4e étage »).
fn niveaux(p: &str) -> Vec<String> {
    let bas = p.to_lowercase().replace('−', "-");
    let mut v: Vec<String> = Vec::new();
    for cle in ["niveau", "level", "étage", "etage", "floor", "sous-sol"] {
        let mut depart = 0;
        while let Some(i) = bas[depart..].find(cle) {
            let i = depart + i + cle.len();
            depart = i;
            let reste = bas[i..].trim_start();
            let (signe, reste) = if let Some(r) = reste.strip_prefix('-') {
                ("-", r)
            } else if let Some(r) = reste.strip_prefix("moins ") {
                ("-", r)
            } else if let Some(r) = reste.strip_prefix("minus ") {
                ("-", r)
            } else {
                ("", reste)
            };
            let n: String = reste.chars().take_while(char::is_ascii_digit).collect();
            if !n.is_empty() && n.len() <= 3 {
                let x = format!("{signe}{n}");
                if !v.contains(&x) {
                    v.push(x);
                }
            }
        }
    }
    v
}

/// Un mot : tel qu'écrit et en minuscules.
#[derive(Debug, Clone)]
struct Mot {
    brut: String,
    bas: String,
}

fn mots(t: &str) -> Vec<Mot> {
    let t = t.replace(['’', '‘', 'ʼ'], "'");
    let mut v = Vec::new();
    let mut cur = String::new();
    let pousser = |cur: &mut String, v: &mut Vec<Mot>| {
        let m = cur.trim_matches('-').to_string();
        if !m.is_empty() {
            v.push(Mot { bas: m.to_lowercase(), brut: m });
        }
        cur.clear();
    };
    let c: Vec<char> = t.chars().collect();
    for (i, &x) in c.iter().enumerate() {
        // « 10:30 » reste un seul mot ; les autres ponctuations coupent.
        let deux_points_heure = x == ':' && i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1).is_some_and(char::is_ascii_digit);
        if x.is_alphanumeric() || x == '-' || deux_points_heure {
            cur.push(x);
        } else {
            pousser(&mut cur, &mut v);
        }
    }
    pousser(&mut cur, &mut v);
    v
}

/// Les phrases d'un message (coupées après . ! ? ; et aux retours à la ligne).
fn phrases(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let c: Vec<char> = t.chars().collect();
    for (i, &x) in c.iter().enumerate() {
        cur.push(x);
        // Un point entre deux chiffres (« 3.5 ») ne coupe pas.
        let point_nombre = x == '.' && i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1).is_some_and(char::is_ascii_digit);
        if (matches!(x, '.' | '!' | '?' | ';' | '\n') && !point_nombre) || i + 1 == c.len() {
            let p = cur.trim().to_string();
            if p.chars().any(char::is_alphanumeric) {
                v.push(p);
            }
            cur.clear();
        }
    }
    v
}

const JOURS_FR: &[&str] = &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const JOURS_EN: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const MOIS_FR: &[&str] = &["janvier", "février", "fevrier", "mars", "avril", "mai", "juin", "juillet", "août", "aout", "septembre", "octobre", "novembre", "décembre", "decembre"];
const MOIS_EN: &[&str] = &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// Mots qui ne sont jamais un nom propre, même avec une majuscule.
const PAS_UN_NOM: &[&str] = &[
    "je", "j", "tu", "il", "elle", "on", "nous", "vous", "ils", "elles", "le", "la", "les", "l", "un", "une", "des", "mon", "ma", "mes", "ton", "ta", "son", "sa", "ses", "notre", "votre",
    "et", "mais", "ou", "donc", "c", "ce", "cette", "ça", "oui", "non", "merci", "bonjour", "salut", "finalement", "en", "au", "aux", "du", "de", "d", "à", "chez", "pour", "avec", "sur",
    "i", "you", "he", "she", "it", "we", "they", "the", "a", "an", "my", "your", "his", "her", "our", "their", "and", "but", "or", "so", "yes", "no", "thanks", "hello", "hi", "actually",
    "in", "at", "on", "to", "of", "for", "with", "from", "is", "am", "are", "was", "this", "that", "ok", "okay", "dr", "mr", "mrs", "ms", "mme", "m",
];

fn est_nom_propre(m: &Mot) -> bool {
    let premiere = m.brut.chars().next();
    premiere.is_some_and(char::is_uppercase)
        && m.brut.chars().skip(1).any(char::is_lowercase)
        && m.brut.chars().all(|c| c.is_alphabetic() || c == '-')
        && !PAS_UN_NOM.contains(&m.bas.as_str())
        && !JOURS_FR.contains(&m.bas.as_str())
        && !JOURS_EN.contains(&m.bas.as_str())
        && !MOIS_FR.contains(&m.bas.as_str())
        && !MOIS_EN.contains(&m.bas.as_str())
}

/// Le nom propre qui commence au mot `i` (jusqu'à trois mots : « New York », « Le Havre »).
fn nom_a(m: &[Mot], i: usize) -> Option<String> {
    let mut j = i;
    // « Le Havre », « La Rochelle » : l'article avec majuscule fait partie du nom.
    if m.get(j).is_some_and(|x| matches!(x.bas.as_str(), "le" | "la") && x.brut.starts_with(['L'])) && m.get(j + 1).is_some_and(est_nom_propre) {
        j += 1;
    }
    if !m.get(j).is_some_and(est_nom_propre) {
        return None;
    }
    let mut fin = j + 1;
    while fin < m.len() && fin < j + 3 && est_nom_propre(&m[fin]) {
        fin += 1;
    }
    Some(m[i..fin].iter().map(|x| x.brut.as_str()).collect::<Vec<_>>().join(" "))
}

/// Mots qui annoncent un calcul ou un fait nouveau : la réponse ne serait plus celle d'avant.
const CALCUL: &[&str] = &[
    "combien", "maintenant", "reste", "restent", "total", "plus", "moins", "retard", "avance", "ajoute", "ajouter", "après", "avant", "fini", "finira", "durée", "dure", "aura", "auras", "si",
    "how", "now", "left", "remaining", "total", "more", "less", "late", "delay", "after", "before", "until", "finish", "finished", "if", "will", "still", "add",
];

/// Mots qui disent qu'une valeur dite avant est corrigée.
const CORRECTION: &[&str] = &[
    "finalement", "plutôt", "plutot", "déplacé", "deplace", "déplacée", "reporté", "reportée", "repoussé", "repoussée", "avancé", "avancée", "changé", "changée", "change", "erreur",
    "trompé", "trompée", "corrige", "actually", "moved", "instead", "changed", "rescheduled", "postponed", "pushed", "correction", "mistake", "wrong",
];

/// Mots devant un nom qui ne sont pas le sujet (« mon nouveau vélo »).
const ADJECTIFS: &[&str] = &["petit", "petite", "nouveau", "nouvelle", "vieux", "vieille", "grand", "grande", "cher", "chère", "meilleur", "meilleure", "new", "little", "old", "best", "dear", "favourite", "favorite", "next", "prochain", "prochaine"];

/// La question : ce qui est demandé, et de quoi (« chien »), avec les autres mots utiles.
#[derive(Debug, Clone, PartialEq)]
struct Question {
    sorte: Sorte,
    sujet: Option<String>,
    /// Mots de la question qui peuvent désigner la chose (sujet, nom qui suit, « code »…).
    reperes: Vec<String>,
}

/// Le complément du sujet dans un texte : le nom après « avec », « chez », « with »… juste après
/// le sujet (« ma réunion avec l'avocat » → « avocat », « mon rendez-vous chez le coiffeur » →
/// « coiffeur »). Deux choses de même sorte se distinguent par lui (03/12, épreuve Dialogues de jojo).
fn complement(m: &[Mot], sujet: &str) -> Option<String> {
    let i = parle_de(m, sujet)?;
    let petits = ["le", "la", "les", "l", "un", "une", "mon", "ma", "mes", "the", "a", "an", "my", "mr", "mme", "m", "dr", "docteur"];
    for k in i + 1..(i + 3).min(m.len()) {
        if matches!(m[k].bas.as_str(), "avec" | "chez" | "with" | "auprès" | "aupres") {
            return m[k + 1..].iter().find(|x| !petits.contains(&x.bas.as_str())).map(|x| x.bas.clone());
        }
    }
    None
}

fn contient(t: &str, motif: &str) -> bool {
    t.contains(motif)
}

/// Le nom qui suit un possessif (« mon », « ma », « my »…), adjectif sauté.
fn apres_possessif(m: &[Mot]) -> Vec<(usize, String)> {
    let mut v = Vec::new();
    for i in 0..m.len() {
        if matches!(m[i].bas.as_str(), "mon" | "ma" | "mes" | "my" | "notre" | "nos" | "our" | "votre" | "vos") {
            let mut j = i + 1;
            if m.get(j).is_some_and(|x| ADJECTIFS.contains(&x.bas.as_str())) {
                j += 1;
            }
            if let Some(x) = m.get(j) {
                v.push((j, x.bas.clone()));
            }
        }
    }
    v
}

fn comprendre(message: &str) -> Option<Question> {
    // Un merci ou un « ok » devant la question ne compte pas (« Merci ! Et mon code ? »).
    let ps = phrases(message);
    let q = ps.iter().rev().find(|p| p.contains('?')).or(ps.last())?.clone();
    // Un fait nouveau ou un calcul dans le message : pas un simple souvenir.
    if ps.len() > 2 || message.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    if mots(message).iter().any(|x| CALCUL.contains(&x.bas.as_str())) {
        return None;
    }
    let m = mots(&q);
    let bas = format!(" {} ", m.iter().map(|x| x.bas.as_str()).collect::<Vec<_>>().join(" "));
    let poss = apres_possessif(&m);
    let sujet = poss.first().map(|(_, s)| s.clone());
    let mut reperes: Vec<String> = poss.iter().map(|(_, s)| s.clone()).collect();
    for (j, _) in &poss {
        // « my parking spot », « ma place de parking » : le nom qui suit est un repère aussi.
        if let Some(x) = m.get(j + 1)
            && !PAS_UN_NOM.contains(&x.bas.as_str())
        {
            reperes.push(x.bas.clone());
        }
    }
    let nom_de_soi = |s: &str| matches!(s, "nom" | "prénom" | "prenom" | "name" | "first");
    // Le surnom : « comment tu dois m'appeler », « what should you call me ».
    if contient(&bas, " tu dois m appeler ") || contient(&bas, " tu m appelles ") || contient(&bas, " dois-tu m appeler ") || contient(&bas, " vous devez m appeler ")
        || contient(&bas, " should you call me ") || contient(&bas, " do you call me ") || contient(&bas, " did i ask you to call me ")
    {
        return Some(Question { sorte: Sorte::Surnom, sujet: None, reperes: vec![] });
    }
    if ["code word", "secret word", "password", "mot de passe", "mot secret", "mot de code"].iter().any(|x| bas.contains(&format!(" {x} "))) {
        return Some(Question { sorte: Sorte::MotCode, sujet: None, reperes: vec![] });
    }
    if let Some(s) = sujet.clone().filter(|s| !nom_de_soi(s)) {
        if contient(&bas, " d où part ") || contient(&bas, " d où décolle ") || contient(&bas, " leave from ") || contient(&bas, " depart from ") || contient(&bas, " departing from ") {
            return Some(Question { sorte: Sorte::Depart, sujet: Some(s), reperes });
        }
        if contient(&bas, " où arrive ") || contient(&bas, " où atterrit ") || (contient(&bas, " where ") && (contient(&bas, " arrive ") || contient(&bas, " land "))) {
            return Some(Question { sorte: Sorte::Arrivee, sujet: Some(s), reperes });
        }
    }
    // Le nom de la personne elle-même.
    if contient(&bas, " comment je m appelle ")
        || ((contient(&bas, " my name ") || contient(&bas, " my first name ")) && !contient(&bas, " call me "))
        || (sujet.as_deref().is_some_and(nom_de_soi) && poss.len() == 1 && !contient(&bas, " de ") && !contient(&bas, " of "))
    {
        return Some(Question { sorte: Sorte::MonNom, sujet: None, reperes: vec![] });
    }
    // Le métier, la personne à appeler, le niveau (03/12).
    if [" métier ", " metier ", " profession ", " job ", " occupation "].iter().any(|x| contient(&bas, x))
        || (contient(&bas, " what does my ") && contient(&bas, " do for a living "))
    {
        let sujet = sujet.clone().filter(|s| !nom_de_soi(s))?;
        return Some(Question { sorte: Sorte::Metier, sujet: Some(sujet), reperes });
    }
    if (contient(&bas, " qui ") && (contient(&bas, " appeler ") || contient(&bas, " rappeler ") || contient(&bas, " téléphoner ")))
        || (contient(&bas, " who ") && contient(&bas, " call "))
    {
        return Some(Question { sorte: Sorte::Appel, sujet: None, reperes: vec![] });
    }
    if [" quel niveau ", " quel étage ", " quel etage ", " which level ", " what level ", " which floor ", " what floor "].iter().any(|x| contient(&bas, x)) {
        let sujet = sujet.clone().filter(|s| !nom_de_soi(s))?;
        return Some(Question { sorte: Sorte::Niveau, sujet: Some(sujet), reperes });
    }
    let sorte = if contient(&bas, " s appelle ") || contient(&bas, " appelle-t-il ") || contient(&bas, " appelle-t-elle ") || contient(&bas, " le nom de ") || contient(&bas, " le prénom de ")
        || contient(&bas, " called ") || contient(&bas, " s name ") || contient(&bas, " name of ") || contient(&bas, " named ")
    {
        Sorte::Nom
    } else if contient(&bas, " ma ville ") || contient(&bas, " où j habite ") || contient(&bas, " où est-ce que j habite ") || contient(&bas, " où je vis ") || contient(&bas, " where do i live ")
        || contient(&bas, " my city ") || contient(&bas, " my town ") || contient(&bas, " my home town ") || contient(&bas, " my hometown ")
        // « Dans quelle ville est-ce que je vis ? », « What city do I live in? » (03/12) : la personne elle-même.
        || ((contient(&bas, " ville ") || contient(&bas, " city ") || contient(&bas, " town "))
            && [" je vis ", " j habite ", " do i live ", " did i say i live ", " i live ", " at home ", " chez moi ", " à la maison "].iter().any(|x| contient(&bas, x)))
    {
        return Some(Question { sorte: Sorte::Ville, sujet: None, reperes: vec![] });
    } else if contient(&bas, " quel jour ") || contient(&bas, " le jour ") || contient(&bas, " which day ") || contient(&bas, " what day ") || contient(&bas, " the day ") {
        Sorte::Jour
    } else if ((contient(&bas, " quand ") || contient(&bas, " when "))
        && [" je pars ", " pars-je ", " je vais ", " am i leaving ", " do i leave ", " am i going ", " am i flying "].iter().any(|x| contient(&bas, x)))
        || contient(&bas, " quelle date ") || contient(&bas, " la date ") || contient(&bas, " what date ") || contient(&bas, " the date ") || contient(&bas, " which date ") {
        Sorte::Date
    } else if contient(&bas, " quelle heure ") || contient(&bas, " l heure ") || contient(&bas, " what time ") || contient(&bas, " the time ") {
        Sorte::Heure
    } else if contient(&bas, " quelle salle ") || contient(&bas, " which room ") || contient(&bas, " what room ")
        || [" où dois-je aller ", " où je dois aller ", " où est-ce que je dois aller ", " where do i need to go ", " where should i go ", " where do i have to go ", " where am i supposed to go "].iter().any(|x| contient(&bas, x)) {
        Sorte::Salle
    } else if contient(&bas, " code ") || contient(&bas, " numéro ") || contient(&bas, " number ") || contient(&bas, " pin ") || contient(&bas, " digicode ") {
        Sorte::Code
    } else {
        return None;
    };
    // Hors salle, il faut savoir de quoi on parle.
    let sujet = sujet.filter(|s| !nom_de_soi(s));
    // Sans possessif, la chose nommée par la question (03/12) : « le code du portail », « the gate
    // code », « la salle de l'atelier », « which room is the workshop in ».
    let sujet = sujet.or_else(|| match sorte {
        Sorte::Code => chose_du_code(&m),
        Sorte::Salle => chose_de_la_salle(&m),
        // « Je pars quand en Écosse ? », « When am I leaving for Rome? » : le lieu du voyage.
        Sorte::Date | Sorte::Jour
            if [" je pars ", " pars-je ", " je vais ", " i leave ", " am i leaving ", " do i leave ", " am i going ", " i m leaving ", " i m going "].iter().any(|x| contient(&bas, x)) =>
        {
            m.iter().skip(1).find(|x| est_nom_propre(x)).map(|x| x.bas.clone())
        }
        _ => None,
    });
    if sujet.is_none() && sorte != Sorte::Salle {
        return None;
    }
    if sorte == Sorte::Code {
        reperes.extend(["code", "numéro", "numero", "number", "pin", "digicode", "n"].map(String::from));
    }
    Some(Question { sorte, sujet, reperes })
}

/// Petits mots qui ne nomment pas une chose.
const PETITS: &[&str] = &[
    "le", "la", "les", "l", "un", "une", "des", "du", "de", "d", "the", "a", "an", "of", "for", "pour", "quel", "quelle", "what", "which", "s", "is", "was",
    "est", "c", "quoi", "sa", "son", "its", "this", "that", "ce", "cette", "y", "en", "in", "at", "à", "a", "dans", "se", "tient", "lieu", "has", "have",
    // « Dans quelle salle dois-je aller cet après-midi ? » : ni verbe ni moment (03/12).
    "dois", "doit", "dois-je", "je", "j", "aller", "vais", "faut", "il", "need", "go", "should", "i", "do", "to", "we", "must", "après-midi", "apres-midi",
    "afternoon", "today", "aujourd", "hui", "matin", "soir", "morning", "evening", "tonight", "demain", "tomorrow",
];

/// La chose dont on demande le code : « le code du portail » → portail, « le digicode de
/// l'immeuble » → immeuble, « the gate code » → gate.
fn chose_du_code(m: &[Mot]) -> Option<String> {
    let i = m.iter().position(|x| matches!(x.bas.as_str(), "code" | "digicode" | "pin"))?;
    if matches!(m.get(i + 1).map(|x| x.bas.as_str()), Some("de" | "du" | "des" | "d" | "of" | "for")) {
        return m[i + 1..].iter().find(|x| !PETITS.contains(&x.bas.as_str())).map(|x| x.bas.clone());
    }
    let avant = m.get(i.checked_sub(1)?)?;
    (!PETITS.contains(&avant.bas.as_str()) && !avant.bas.chars().all(|c| c.is_ascii_digit())).then(|| avant.bas.clone())
}

/// Ce qui a lieu dans la salle : « dans quelle salle se tient l'atelier » → atelier, « quelle
/// salle pour le cours » → cours, « which room is the workshop in » → workshop.
fn chose_de_la_salle(m: &[Mot]) -> Option<String> {
    let i = m.iter().position(|x| matches!(x.bas.as_str(), "salle" | "room"))?;
    m[i + 1..].iter().find(|x| !PETITS.contains(&x.bas.as_str()) && x.bas.chars().all(char::is_alphabetic)).map(|x| x.bas.clone())
}

/// Un mot de la phrase est-il ce sujet (pluriel et « rendez-vous » / « rdv » acceptés) ?
fn meme_mot(a: &str, sujet: &str) -> bool {
    let sans_s = |x: &str| x.strip_suffix('s').or_else(|| x.strip_suffix('x')).unwrap_or(x).to_string();
    let rdv = |x: &str| if x == "rdv" { "rendez-vous".to_string() } else { x.to_string() };
    sans_s(&rdv(a)) == sans_s(&rdv(sujet))
}

fn parle_de(m: &[Mot], sujet: &str) -> Option<usize> {
    m.iter().position(|x| meme_mot(&x.bas, sujet))
}

/// Les heures d'une phrase, en (heures, minutes) : « 10 h », « 10h30 », « 14:15 », « 8 am ».
fn heures(m: &[Mot]) -> Vec<(u32, u32)> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < m.len() {
        let b = m[i].bas.as_str();
        let suiv = m.get(i + 1).map(|x| x.bas.as_str());
        let minutes = |s: Option<&str>| s.and_then(|s| s.parse::<u32>().ok()).filter(|&n| n < 60 && s.is_some_and(|s| s.len() == 2));
        let mut trouve = None;
        if let Some((h, mn)) = b.split_once(':') {
            if let (Ok(h), Ok(mn)) = (h.parse::<u32>(), mn.parse::<u32>())
                && h < 24
                && mn < 60
            {
                let pm = matches!(suiv, Some("pm")) && h < 12;
                trouve = Some((if pm { h + 12 } else { h }, mn, 1 + usize::from(matches!(suiv, Some("am" | "pm")))));
            }
        } else if let Some((h, mn)) = b.split_once('h').filter(|(h, _)| !h.is_empty() && h.chars().all(|c| c.is_ascii_digit())) {
            // « 10h », « 10h30 »
            if let Ok(h) = h.parse::<u32>()
                && h < 24
            {
                if mn.is_empty() {
                    let mm = minutes(suiv);
                    trouve = Some((h, mm.unwrap_or(0), 1 + usize::from(mm.is_some())));
                } else if let Some(mm) = minutes(Some(mn)) {
                    trouve = Some((h, mm, 1));
                }
            }
        } else if let Ok(h) = b.parse::<u32>()
            && h < 24
            && b.len() <= 2
        {
            match suiv {
                Some("h" | "heures" | "heure") => {
                    let mm = minutes(m.get(i + 2).map(|x| x.bas.as_str()));
                    trouve = Some((h, mm.unwrap_or(0), 2 + usize::from(mm.is_some())));
                }
                Some("am") if (1..=12).contains(&h) => trouve = Some((h % 12, 0, 2)),
                Some("pm") if (1..=12).contains(&h) => trouve = Some((h % 12 + 12, 0, 2)),
                _ => {}
            }
        }
        if let Some((h, mn, pas)) = trouve {
            if !v.contains(&(h, mn)) {
                v.push((h, mn));
            }
            i += pas;
        } else {
            i += 1;
        }
    }
    v
}

/// Les dates d'une phrase (« 14 mars », « le 1er juin », « March 3 », « 3 March »).
fn dates(m: &[Mot]) -> Vec<String> {
    let mut v = Vec::new();
    let mois = |s: &str| MOIS_FR.contains(&s) || MOIS_EN.contains(&s);
    let jour = |s: &str| {
        let s = s.strip_suffix("er").or_else(|| s.strip_suffix("st")).or_else(|| s.strip_suffix("nd")).or_else(|| s.strip_suffix("rd")).or_else(|| s.strip_suffix("th")).unwrap_or(s);
        s.parse::<u32>().ok().filter(|n| (1..=31).contains(n))
    };
    for i in 0..m.len() {
        // « may » anglais est aussi un verbe : seulement devant ou après un nombre.
        if let (Some(_), Some(x)) = (jour(&m[i].bas), m.get(i + 1))
            && mois(&x.bas)
        {
            let d = format!("{} {}", m[i].brut, x.brut);
            if !v.contains(&d) {
                v.push(d);
            }
        } else if mois(&m[i].bas)
            && MOIS_EN.contains(&m[i].bas.as_str())
            && let Some(x) = m.get(i + 1)
            && jour(&x.bas).is_some()
            && !m.get(i + 2).is_some_and(|y| mois(&y.bas))
        {
            let d = format!("{} {}", m[i].brut, x.brut);
            if !v.contains(&d) {
                v.push(d);
            }
        }
    }
    v
}

/// Les surnoms demandés dans une phrase (« appelle-moi Capitaine », « qu'on m'appelle Nanou »,
/// « call me Sam »).
fn surnoms(m: &[Mot]) -> Vec<String> {
    let mut v = Vec::new();
    let b = |k: usize| m.get(k).map(|x| x.bas.as_str()).unwrap_or("");
    for i in 0..m.len() {
        let k = if b(i) == "appelle-moi" || b(i) == "appelez-moi" {
            Some(i + 1)
        } else if b(i) == "m" && b(i + 1) == "appelle" && b(i.wrapping_sub(1)) == "on" {
            Some(i + 2)
        } else if b(i) == "call" && b(i + 1) == "me" {
            Some(i + 2)
        } else {
            None
        };
        if let Some(k) = k
            && let Some(n) = nom_a(m, k)
            && !v.contains(&n)
        {
            v.push(n);
        }
    }
    v
}

/// Le mot de code dit dans une phrase (« Remember the code word: blue falcon. », « Le mot de
/// passe est : tournesol. ») : au plus quatre mots.
fn mot_code(p: &str) -> Vec<String> {
    let bas = p.to_lowercase().replace(['’'], "'");
    for marque in ["code word", "secret word", "password", "passphrase", "mot de passe", "mot secret", "mot de code", "mot code"] {
        let Some(i) = bas.find(marque) else { continue };
        let mut reste = p[i + marque.len()..].trim_start();
        // « Le mot de passe du club est : girafe bleue » : ce qui suit les deux-points.
        if let Some(j) = reste.find(':').filter(|&j| reste[..j].split_whitespace().count() <= 4) {
            reste = reste[j + 1..].trim_start();
        }
        for debut in [":", "is", "est", "c'est", "="] {
            if let Some(r) = reste.strip_prefix(debut) {
                reste = r.trim_start();
            }
        }
        let reste = reste.trim_end_matches(|c: char| matches!(c, '.' | '!' | '?' | ' ' | '"' | '»')).trim_start_matches(['"', '«', ' ']).trim();
        let n = reste.split_whitespace().count();
        if (1..=4).contains(&n) && reste.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-') {
            return vec![reste.to_string()];
        }
    }
    vec![]
}

/// Les valeurs de la sorte demandée dans une phrase, et si la phrase parle du sujet.
fn valeurs(q: &Question, p: &str) -> (Vec<String>, bool) {
    let m = mots(p);
    let sujet_ici = q.sujet.as_deref().and_then(|s| parle_de(&m, s)).or_else(|| {
        // « la date de mon déplacement » : la phrase qui dit le voyage en parle.
        (matches!(q.sorte, Sorte::Date | Sorte::Jour) && q.sujet.as_deref().is_some_and(|s| VOYAGES.contains(&s)) && dit_un_voyage(p)).then_some(0)
    });
    let mut v: Vec<String> = Vec::new();
    let mut ajouter = |x: String| {
        if !v.iter().any(|y| y.to_lowercase() == x.to_lowercase()) {
            v.push(x);
        }
    };
    match q.sorte {
        Sorte::Jour => {
            for x in &m {
                if JOURS_FR.contains(&x.bas.as_str()) || JOURS_EN.contains(&x.bas.as_str()) {
                    ajouter(x.brut.clone());
                }
            }
        }
        Sorte::Date => dates(&m).into_iter().for_each(&mut ajouter),
        Sorte::Heure => heures(&m).into_iter().for_each(|(h, mn)| ajouter(format!("{h}:{mn:02}"))),
        Sorte::Code => {
            // Un nombre juste après un repère (« le code de mon casier est 4718 », « spot 47 »).
            for (i, x) in m.iter().enumerate() {
                if x.bas.len() >= 2 && x.bas.chars().all(|c| c.is_ascii_digit()) {
                    let avant = &m[i.saturating_sub(6)..i];
                    if avant.iter().any(|a| q.reperes.iter().any(|r| meme_mot(&a.bas, r))) {
                        ajouter(x.brut.clone());
                    }
                }
            }
        }
        Sorte::Salle => {
            for (i, x) in m.iter().enumerate() {
                if matches!(x.bas.as_str(), "salle" | "room")
                    && let Some(y) = m.get(i + 1)
                    && (est_nom_propre(y) || (y.bas.len() <= 4 && y.bas.chars().all(|c| c.is_ascii_alphanumeric()) && y.bas.chars().any(|c| c.is_ascii_digit())))
                {
                    ajouter(format!("{} {}", x.brut, y.brut));
                }
                // « the Maple room » (03/12).
                if x.bas == "room"
                    && i > 0
                    && est_nom_propre(&m[i - 1])
                {
                    ajouter(format!("{} {}", m[i - 1].brut, x.brut));
                }
            }
        }
        Sorte::Ville => {
            for i in 0..m.len() {
                let b = |k: usize| m.get(k).map(|x| x.bas.as_str()).unwrap_or("");
                let debut = if (b(i) == "habite" || b(i) == "vis") && b(i + 1) == "à" {
                    Some(i + 2)
                } else if b(i) == "live" && b(i + 1) == "in" && matches!(b(i.wrapping_sub(1)), "i" | "now" | "currently") {
                    Some(i + 2)
                } else {
                    None
                };
                // « j'habite », « je vis » : c'est bien la personne (pas « ma sœur habite à… »).
                let moi = i > 0 && matches!(b(i - 1), "j" | "je" | "i" | "now" | "currently" | "maintenant");
                if let Some(k) = debut
                    && moi
                    && let Some(n) = nom_a(&m, k)
                {
                    ajouter(n);
                }
            }
        }
        Sorte::Surnom => surnoms(&m).into_iter().for_each(&mut ajouter),
        Sorte::MotCode => mot_code(p).into_iter().for_each(&mut ajouter),
        Sorte::Depart | Sorte::Arrivee => {
            if let Some(i) = sujet_ici {
                let b = |k: usize| m.get(k).map(|x| x.bas.as_str()).unwrap_or("");
                for k in i + 1..(i + 14).min(m.len()) {
                    let apres = match (q.sorte, b(k), b(k + 1)) {
                        (Sorte::Depart, "part" | "partira" | "partait" | "décolle" | "decolle", "de" | "d" | "depuis") => Some(k + 2),
                        (Sorte::Depart, "leaves" | "departs" | "left", "from") => Some(k + 2),
                        (Sorte::Arrivee, "arrive" | "arrivera" | "atterrit", "à" | "a" | "en") => Some(k + 2),
                        (Sorte::Arrivee, "arrives" | "lands", "in" | "at") => Some(k + 2),
                        _ => None,
                    };
                    if let Some(a) = apres
                        && let Some(n) = nom_a(&m, a)
                    {
                        ajouter(n);
                    }
                }
            }
        }
        Sorte::Metier => {
            if let Some(i) = sujet_ici {
                let b = |k: usize| m.get(k).map(|x| x.bas.as_str()).unwrap_or("");
                for k in i + 1..(i + 12).min(m.len()) {
                    let apres = match (b(k), b(k + 1)) {
                        ("est" | "is", _) => Some(k + 1),
                        ("works" | "travaille", "as" | "comme") => Some(k + 2),
                        _ => None,
                    };
                    if let Some(mut a) = apres {
                        if matches!(b(a), "un" | "une" | "a" | "an") {
                            a += 1;
                        }
                        let deux = format!("{} {}", b(a), b(a + 1));
                        if METIERS.contains(&deux.as_str()) {
                            ajouter(deux);
                        } else if METIERS.contains(&b(a)) {
                            ajouter(m[a].bas.clone());
                        }
                    }
                }
            }
        }
        Sorte::Appel => {
            let b = |k: usize| m.get(k).map(|x| x.bas.as_str()).unwrap_or("");
            for k in 0..m.len() {
                // « je dois appeler le plombier », « I need to call the bank » (pas « appelle-moi »).
                let devoir = matches!(b(k.wrapping_sub(1)), "dois" | "devais" | "faut" | "vais" | "to" | "must") || (b(k.wrapping_sub(2)) == "il" && b(k.wrapping_sub(1)) == "faut");
                if matches!(b(k), "appeler" | "rappeler" | "téléphoner" | "call") && devoir {
                    let mut a = k + 1;
                    while matches!(b(a), "le" | "la" | "l" | "les" | "the" | "my" | "mon" | "ma" | "mes" | "à" | "a" | "au") {
                        a += 1;
                    }
                    let w = b(a);
                    if !w.is_empty() && !matches!(w, "moi" | "me" | "you" | "it" | "him" | "her" | "them" | "back" | "demain" | "tomorrow" | "ce" | "this") && !w.chars().any(|c| c.is_ascii_digit()) {
                        ajouter(m[a].brut.clone());
                    }
                }
            }
        }
        Sorte::Niveau => {
            if sujet_ici.is_some() {
                niveaux(p).into_iter().for_each(&mut ajouter);
            }
        }
        Sorte::MonNom => {
            for i in 0..m.len() {
                let b = |k: usize| m.get(k).map(|x| x.bas.as_str()).unwrap_or("");
                let k = if (b(i) == "m" && b(i + 1) == "appelle" && matches!(b(i.wrapping_sub(1)), "je")) || (matches!(b(i), "prénom" | "prenom" | "nom") && b(i.wrapping_sub(1)) == "mon" && b(i + 1) == "est")
                {
                    Some(i + 2)
                } else if b(i) == "name" && b(i.wrapping_sub(1)) == "my" && b(i + 1) == "is" {
                    Some(i + 2)
                } else {
                    None
                };
                if let Some(k) = k
                    && let Some(n) = nom_a(&m, k)
                {
                    ajouter(n);
                }
            }
        }
        Sorte::Nom => {
            if let Some(i) = sujet_ici {
                let b = |k: usize| m.get(k).map(|x| x.bas.as_str()).unwrap_or("");
                // « ma sœur Inès », « my dog Rex »
                if let Some(n) = nom_a(&m, i + 1) {
                    ajouter(n);
                }
                // « mon chat s'appelle Pistache », « my cat is called Tom », « named Tom »
                for k in i + 1..(i + 5).min(m.len()) {
                    let apres = match b(k) {
                        "appelle" | "nomme" | "nommé" | "nommée" | "called" | "named" => Some(k + 1),
                        "name" if b(k + 1) == "is" => Some(k + 2),
                        _ => None,
                    };
                    if let Some(a) = apres
                        && let Some(n) = nom_a(&m, a)
                    {
                        ajouter(n);
                        break;
                    }
                }
                // « Inès est ma sœur », « Rex is my dog »
                if i >= 3 && matches!(b(i - 2), "est" | "is") && matches!(b(i - 1), "ma" | "mon" | "my") && let Some(n) = nom_a(&m, i - 3) {
                    ajouter(n);
                }
            }
        }
    }
    let parle = match q.sorte {
        Sorte::MonNom | Sorte::Ville | Sorte::Surnom | Sorte::MotCode | Sorte::Appel => true,
        // Une salle ou un code pour une chose nommée : la phrase doit parler de cette chose (03/12 :
        // « le code de mon casier » ne répond plus à « le code de mon vélo »).
        Sorte::Salle => q.sujet.is_none() || sujet_ici.is_some(),
        Sorte::Code => {
            // Le sujet, ou un autre mot propre de la question (« my parking spot » : « spot »).
            let generiques = ["code", "numéro", "numero", "number", "pin", "digicode", "n"];
            let propre = q.reperes.iter().filter(|r| !generiques.contains(&r.as_str())).any(|r| parle_de(&m, r).is_some());
            !v.is_empty() && (sujet_ici.is_some() || propre)
        }
        _ => sujet_ici.is_some(),
    };
    (v, parle)
}

/// La réponse, si une seule valeur reste. `sens` encode un texte (le sens JEPA).
pub fn repondre(c: &Conversation, sens: &dyn Fn(&str) -> Vec<f32>) -> Option<String> {
    // Une question sur une valeur (« what did I say my dog was called? ») passe avant la relecture.
    let relue = if comprendre(&c.message).is_none() { relire(c) } else { None };
    if let Some(t) = relue.or_else(|| liste(c)).or_else(|| salut(c)).or_else(|| raisonner(c)) {
        return Some(t);
    }
    let q = comprendre(&c.message)?;
    // « Quel est mon nom ? » quand la personne n'a donné qu'un surnom (« Call me Sam »).
    if q.sorte == Sorte::MonNom && let Some(t) = retrouver(c, &q, sens) {
        return Some(t);
    }
    let q = if q.sorte == Sorte::MonNom { Question { sorte: Sorte::Surnom, sujet: None, reperes: vec![] } } else { q };
    retrouver(c, &q, sens)
}

/// « Tu m'as dit » ou « vous m'avez dit » (ou en anglais), devant la valeur retrouvée.
fn dire(c: &Conversation, valeur: &str) -> String {
    let vous = mots(&c.message).iter().any(|x| matches!(x.bas.as_str(), "vous" | "votre" | "vos"));
    if c.en {
        format!("From what you told me: {valeur}.")
    } else if vous {
        format!("D'après ce que vous m'avez dit : {valeur}.")
    } else {
        format!("D'après ce que tu m'as dit : {valeur}.")
    }
}

/// Le message, en minuscules, entouré d'espaces, apostrophes coupées (« m'appeler » → « m appeler »).
fn en_bas(t: &str) -> String {
    format!(" {} ", mots(t).iter().map(|x| x.bas.as_str()).collect::<Vec<_>>().join(" "))
}

/// Relire une demande d'avant : « quelle était ma première question ? », « répète ce que je
/// viens de te dire », « what did I ask you before? ». La phrase est rendue telle quelle.
fn relire(c: &Conversation) -> Option<String> {
    let b = en_bas(&c.message);
    let demande = [
        " ma première question ", " ma premiere question ", " ma première demande ", " ma dernière question ", " ma derniere question ", " ma dernière demande ", " ma question précédente ",
        " ma demande précédente ", " ce que je t ai demandé ", " ce que je t ai demande ", " ce que je viens de te dire ", " ce que je viens de te demander ", " répète ce que je t ai dit ",
        " my first question ", " my last question ", " my previous question ", " my first request ", " my last request ", " what did i ask ", " what i asked ", " what did i just say ",
        " what i just said ", " repeat what i said ",
    ];
    if !demande.iter().any(|d| b.contains(d)) {
        return None;
    }
    // « ce que je t'ai dit sur mon dentiste » : une question sur un sujet, pas une relecture.
    if [" sur ", " à propos ", " about ", " concernant ", " regarding "].iter().any(|x| b.contains(x)) {
        return None;
    }
    let premiere = [" première ", " premiere ", " first ", " au début ", " at the start ", " at the beginning "].iter().any(|x| b.contains(x));
    let d = if premiere { c.dits.first()? } else { c.dits.last()? };
    let d = d.trim();
    Some(if c.en { format!("You said: \"{d}\"") } else if b.contains(" vous ") || b.contains(" votre ") { format!("Vous m'avez dit : « {d} »") } else { format!("Tu m'as dit : « {d} »") })
}

/// Un article ou un petit mot devant un article de liste (« du beurre », « the bread »).
const ARTICLES: &[&str] = &["du", "de", "des", "la", "le", "les", "l", "un", "une", "d", "the", "some", "a", "an", "aussi", "also", "puis", "then"];

fn sans_article(t: &str) -> String {
    let t = t.trim().trim_end_matches(['.', '!', '?', ';']).trim().replace(['’'], "'");
    let mut t = t.as_str();
    'boucle: loop {
        let bas = t.to_lowercase();
        for a in ARTICLES {
            for fin in [" ", "'"] {
                if bas.starts_with(&format!("{a}{fin}")) {
                    t = t[a.len() + 1..].trim_start();
                    continue 'boucle;
                }
            }
        }
        break;
    }
    t.to_string()
}

/// La liste tenue dans la conversation (« Liste de courses : lait, œufs, pain. » puis « Ajoute
/// du beurre et enlève le pain. »), demandée par « que contient ma liste ? », « relis-moi la
/// liste », « what's on my list now? ». Au moindre ajout ou retrait mal compris : rien.
fn liste(c: &Conversation) -> Option<String> {
    let b = en_bas(&c.message);
    let demandee = (b.contains(" liste ") || b.contains(" list "))
        && [" contient ", " relis ", " relis-moi ", " redis-moi ", " rappelle-moi ", " qu y a-t-il ", " what s on ", " what is on ", " read ", " read me ", " remind me ", " tell me "]
            .iter()
            .any(|x| b.contains(x));
    if !demandee {
        return None;
    }
    let mut items: Option<Vec<String>> = None;
    for d in &c.dits {
        let bas = en_bas(d);
        if items.is_none() {
            // Le début : « … liste … : a, b, c ».
            if (bas.contains(" liste ") || bas.contains(" list ")) && let Some((_, reste)) = d.split_once(':') {
                let v: Vec<String> = reste.split([',', ';']).flat_map(|x| x.split(" et ").flat_map(|y| y.split(" and ")).map(String::from).collect::<Vec<_>>()).map(|x| sans_article(&x)).filter(|x| !x.is_empty()).collect();
                if v.is_empty() || v.iter().any(|x| x.split_whitespace().count() > 4) {
                    return None;
                }
                items = Some(v);
            }
            continue;
        }
        let liste = items.as_mut()?;
        // « Remplace le riz par des pâtes », « replace the rice with pasta ».
        let bas_d = d.to_lowercase();
        if let Some(r) = ["remplace ", "replace ", "change "].iter().find_map(|v| bas_d.trim_start().strip_prefix(v)) {
            let (ancien, nouveau) = r.split_once(" par ").or_else(|| r.split_once(" with ")).or_else(|| r.split_once(" by ")).or_else(|| r.split_once(" en "))?;
            let (ancien, nouveau) = (sans_article(ancien), sans_article(nouveau));
            let i = liste.iter().position(|x| meme_mot(&x.to_lowercase(), &ancien))?;
            if nouveau.is_empty() || nouveau.split_whitespace().count() > 4 {
                return None;
            }
            liste[i] = nouveau;
            continue;
        }
        // Les changements : « ajoute X », « enlève Y », « remove Y and add Z ».
        let mut verbe: Option<bool> = None;
        let mut touche = false;
        for morceau in d.split([',', ';', '.']).flat_map(|x| x.split(" et ").flat_map(|y| y.split(" and ")).map(String::from).collect::<Vec<_>>()) {
            let m = morceau.trim();
            if m.is_empty() {
                continue;
            }
            let premier = m.split_whitespace().next().unwrap_or("").to_lowercase();
            let reste = m[m.find(char::is_whitespace).unwrap_or(m.len())..].trim();
            let (v, objet) = match premier.as_str() {
                "ajoute" | "rajoute" | "ajoutes" | "mets" | "add" | "put" => (Some(true), reste),
                "enlève" | "enleve" | "retire" | "supprime" | "efface" | "remove" | "delete" | "drop" => (Some(false), reste),
                _ if verbe.is_some() => (verbe, m),
                _ => (None, m),
            };
            let Some(ajout) = v else {
                // Une phrase sans changement compris : ne doit parler ni de la liste ni de ce
                // qu'elle contient (sinon un changement n'a pas été compris).
                let bm = en_bas(m);
                if bm.contains(" liste ") || bm.contains(" list ") || liste.iter().any(|x| mots(x).iter().any(|w| w.bas.len() > 2 && bm.split_whitespace().any(|y| meme_mot(y, &w.bas)))) {
                    return None;
                }
                continue;
            };
            verbe = Some(ajout);
            touche = true;
            let objet = sans_article(objet.trim_end_matches(" à la liste").trim_end_matches(" de la liste").trim_end_matches(" to the list").trim_end_matches(" from the list"));
            if objet.is_empty() || objet.split_whitespace().count() > 4 {
                return None;
            }
            let meme = |x: &String| meme_mot(&x.to_lowercase(), &objet.to_lowercase());
            if ajout {
                if !liste.iter().any(meme) {
                    liste.push(objet);
                }
            } else {
                let i = liste.iter().position(meme)?;
                liste.remove(i);
            }
        }
        let _ = touche;
    }
    let v = items?;
    if v.is_empty() {
        return None;
    }
    Some(dire(c, &v.join(", ")))
}

/// Saluer avec le nom ou le surnom donné (« Souhaite-moi une bonne nuit. » après « Je préfère
/// qu'on m'appelle Nanou. » → « Bonne nuit, Nanou ! »).
pub fn est_salut(message: &str) -> Option<&'static str> {
    let b = en_bas(message);
    let formes: &[(&str, &str)] = &[
        (" souhaite-moi une bonne nuit ", "Bonne nuit"), (" souhaite-moi bonne nuit ", "Bonne nuit"), (" souhaite-moi une bonne journée ", "Bonne journée"), (" souhaite-moi une bonne soirée ", "Bonne soirée"),
        (" dis-moi bonjour ", "Bonjour"), (" dis-moi bonsoir ", "Bonsoir"), (" dis-moi bonne nuit ", "Bonne nuit"), (" say good morning to me ", "Good morning"), (" say good night to me ", "Good night"),
        (" say goodnight to me ", "Good night"), (" say hello to me ", "Hello"), (" wish me good night ", "Good night"), (" wish me a good night ", "Good night"), (" wish me a good day ", "Have a good day"),
        (" say good evening to me ", "Good evening"),
    ];
    let mots_message = mots(message).len();
    formes.iter().find(|(f, _)| b.contains(f) && f.split_whitespace().count() + 2 >= mots_message).map(|(_, r)| *r)
}

fn salut(c: &Conversation) -> Option<String> {
    let formule = est_salut(&c.message)?;
    let mut noms: Vec<String> = Vec::new();
    for p in c.dits.iter().flat_map(|d| phrases(d)) {
        let m = mots(&p);
        noms.extend(surnoms(&m));
    }
    if noms.is_empty() {
        let q = Question { sorte: Sorte::MonNom, sujet: None, reperes: vec![] };
        for p in c.dits.iter().flat_map(|d| phrases(d)) {
            noms.extend(valeurs(&q, &p).0);
        }
    }
    // Le dernier nom donné (« appelle-moi plutôt Doc »).
    let n = noms.last()?;
    Some(format!("{formule}, {n} !"))
}

// ——— Raisonner sur ce que la personne a dit (03/12) ———
// Un conseil selon ce qu'elle a dit (allergie, régime, peur, main, préférence), une comparaison
// d'âges, le Nᵉ élément d'une liste, un choix parmi des noms proposés, le tutoiement ou le
// vouvoiement demandé, un nombre ou une couleur corrigés. Rien n'est inventé : la réponse cite la
// phrase de la personne. Au moindre doute (deux choix possibles, une personne inconnue), rien.

/// Familles d'aliments : les noms de la famille, puis ce qu'elle contient (fr, en).
const FAMILLES: &[(&[&str], &[&str])] = &[
    (
        &["viande", "meat"],
        &["viande", "poulet", "boeuf", "bœuf", "porc", "jambon", "lardon", "lardons", "steak", "veau", "agneau", "canard", "saucisse", "saucisson", "dinde", "chorizo", "bacon", "merguez", "meat", "chicken", "beef", "pork", "ham", "sausage", "turkey", "lamb", "duck", "veal"],
    ),
    (&["poisson", "fish"], &["poisson", "saumon", "thon", "cabillaud", "sardine", "truite", "anchois", "fish", "salmon", "tuna", "cod", "trout", "anchovy", "anchovies", "sardines"]),
    (
        &["fruits de mer", "crustacés", "crustaces", "coquillages", "shellfish", "seafood"],
        &["crevette", "crevettes", "moule", "moules", "crabe", "homard", "huître", "huîtres", "huitre", "huitres", "langoustine", "langoustines", "shrimp", "shrimps", "prawn", "prawns", "crab", "lobster", "mussel", "mussels", "oyster", "oysters", "scallop", "scallops", "shellfish", "seafood"],
    ),
    (
        &["lactose", "laitiers", "dairy"],
        &["lait", "fromage", "parmesan", "beurre", "crème", "creme", "yaourt", "gruyère", "gruyere", "emmental", "mozzarella", "camembert", "milk", "cheese", "butter", "cream", "yogurt", "yoghurt"],
    ),
    (&["oeufs", "œufs", "eggs"], &["oeuf", "œuf", "oeufs", "œufs", "omelette", "mayonnaise", "egg", "eggs", "omelet"]),
    (
        &["gluten"],
        &["blé", "ble", "farine", "pâtes", "pates", "pain", "semoule", "couscous", "pizza", "baguette", "brioche", "croissant", "wheat", "flour", "pasta", "bread", "noodles", "barley", "orge", "seigle", "rye"],
    ),
    (&["arachide", "arachides", "cacahuète", "cacahuètes", "cacahuete", "cacahuetes", "peanut", "peanuts"], &["arachide", "arachides", "cacahuète", "cacahuètes", "cacahuete", "cacahuetes", "peanut", "peanuts"]),
    (
        &["fruits à coque", "fruits a coque", "nuts", "tree nuts"],
        &["noix", "noisette", "noisettes", "amande", "amandes", "cajou", "nut", "nuts", "walnut", "walnuts", "hazelnut", "hazelnuts", "almond", "almonds", "cashew", "cashews", "pecan", "pecans"],
    ),
    (&["miel", "honey"], &["miel", "honey"]),
];

/// Ce que la personne a dit d'elle (ou d'un proche) et qui guide un conseil.
#[derive(Debug, Clone, PartialEq)]
enum Regle {
    /// Des aliments à éviter.
    Evite(Vec<String>),
    /// Elle n'aime pas avoir peur.
    Peur,
    /// Gauchère (vrai) ou droitière (faux).
    Gaucher(bool),
    /// Sa préférence : de quoi (« parfum de glace ») et quoi (« pistache »).
    Prefere(Vec<String>, String),
}

#[derive(Debug, Clone)]
struct Fait {
    regle: Regle,
    /// Qui : vide pour la personne elle-même, sinon les mots qui désignent le proche (« sister », « clara »).
    qui: Vec<String>,
    /// La phrase de la personne, citée dans la réponse.
    phrase: String,
}

/// « Le beurre de cacahuète » n'est pas du beurre : les mots composés d'abord.
fn aliments(t: &str) -> String {
    let mut b = en_bas(t);
    for (de, vers) in [
        (" beurre de cacahuète ", " cacahuète "),
        (" beurre de cacahuètes ", " cacahuète "),
        (" beurre de cacahuete ", " cacahuète "),
        (" beurre d arachide ", " arachide "),
        (" peanut butter ", " peanut "),
        (" almond butter ", " almond "),
        (" noix de coco ", " coco "),
        (" coconut ", " coco "),
        (" lait d amande ", " amande "),
        (" lait de soja ", " soja "),
        (" lait de coco ", " coco "),
        (" oat milk ", " oat "),
        (" soy milk ", " soy "),
        (" almond milk ", " almond "),
    ] {
        b = b.replace(de, vers);
    }
    b
}

/// Les aliments d'une famille nommée (« fruits de mer » → crevette, moule…), ou le mot lui-même.
fn membres(nom: &str) -> Vec<String> {
    let nom = nom.trim();
    if let Some((_, m)) = FAMILLES.iter().find(|(noms, _)| noms.iter().any(|n| *n == nom)) {
        return m.iter().map(|x| x.to_string()).collect();
    }
    let mut v = vec![nom.to_string()];
    // Le singulier et le pluriel.
    if let Some(s) = nom.strip_suffix('s').or_else(|| nom.strip_suffix('x')) {
        v.push(s.to_string());
    } else {
        v.push(format!("{nom}s"));
    }
    v
}

/// Ce qui suit un mot (« allergique aux » → « noix »), jusqu'à trois mots, sans les petits mots devant.
fn apres(b: &str, motifs: &[&str]) -> Option<String> {
    let (i, motif) = motifs.iter().filter_map(|m| b.find(m).map(|i| (i, *m))).min_by_key(|(i, _)| *i)?;
    let reste: Vec<&str> = b[i + motif.len()..].split_whitespace().collect();
    let petits = ["de", "d", "du", "des", "la", "le", "les", "l", "au", "aux", "à", "a", "an", "the", "any", "some", "eating"];
    let r: Vec<&str> = reste.iter().copied().skip_while(|x| petits.contains(x)).take_while(|x| !matches!(*x, "et" | "and" | "ni" | "nor" | "mais" | "but" | "je" | "i" | "donc" | "so" | "car" | "because" | "alors")).take(3).collect();
    if r.is_empty() {
        return None;
    }
    // « fruits de mer », « fruits à coque » : deux ou trois mots ; sinon le premier.
    let deux = r.join(" ");
    if FAMILLES.iter().any(|(noms, _)| noms.iter().any(|n| deux.starts_with(n) && n.contains(' '))) {
        return FAMILLES.iter().flat_map(|(noms, _)| noms.iter()).find(|n| n.contains(' ') && deux.starts_with(*n)).map(|n| n.to_string());
    }
    Some(r[0].to_string())
}

/// Qui parle dans la phrase : la personne (vide) ou un proche (« ma sœur Clara » → sœur, clara).
fn qui_dans(p: &str) -> Option<Vec<String>> {
    let m = mots(p);
    let premier = m.iter().find(|x| !matches!(x.bas.as_str(), "rappel" | "reminder" | "au" | "fait" | "by" | "the" | "way" | "btw" | "note" | "par" | "contre" | "also" | "aussi" | "ah" | "oh" | "bon" | "alors"))?;
    if matches!(premier.bas.as_str(), "je" | "j" | "i" | "moi" | "me" | "ne" | "n") {
        return Some(vec![]);
    }
    let b = en_bas(p);
    if [" je suis ", " je mange ", " i m ", " i am ", " i eat ", " je ne ", " i don t ", " i never ", " je déteste ", " je deteste ", " i hate "].iter().any(|x| b.contains(x)) {
        return Some(vec![]);
    }
    // « Mon parfum de glace préféré… », « My favourite colour… » : la personne elle-même.
    if [" préféré ", " préférée ", " prefere ", " preferee ", " favourite ", " favorite "].iter().any(|x| b.contains(x)) {
        return Some(vec![]);
    }
    if matches!(premier.bas.as_str(), "mon" | "ma" | "mes" | "my") {
        let i = m.iter().position(|x| x.bas == premier.bas)?;
        let v: Vec<String> = m[i + 1..].iter().take_while(|x| !matches!(x.bas.as_str(), "est" | "is" | "a" | "has" | "are" | "sont" | "ne" | "n" | "doesn" | "can" | "peut")).map(|x| x.bas.clone()).collect();
        return (!v.is_empty() && v.len() <= 3).then_some(v);
    }
    None
}

/// Les faits d'une phrase de la personne.
fn faits(p: &str) -> Vec<Fait> {
    let b = en_bas(p);
    let mut r = Vec::new();
    let Some(qui) = qui_dans(p) else { return r };
    let mut ajoute = |regle: Regle| r.push(Fait { regle, qui: qui.clone(), phrase: p.trim().to_string() });
    let famille = |noms: &[&str]| -> Vec<String> { noms.iter().flat_map(|n| membres(n)).collect() };
    if [" végan ", " végane ", " vegan ", " végétalien ", " végétalienne ", " vegetalien ", " vegetalienne "].iter().any(|x| b.contains(x)) {
        ajoute(Regle::Evite(famille(&["viande", "poisson", "fruits de mer", "laitiers", "oeufs", "miel"])));
    } else if [" végétarien ", " végétarienne ", " vegetarien ", " vegetarienne ", " vegetarian "].iter().any(|x| b.contains(x)) {
        ajoute(Regle::Evite(famille(&["viande", "poisson", "fruits de mer"])));
    }
    if [" lactose intolerant ", " intolérant au lactose ", " intolérante au lactose ", " intolerant au lactose "].iter().any(|x| b.contains(x)) {
        ajoute(Regle::Evite(famille(&["laitiers"])));
    }
    if [" sans gluten ", " gluten-free ", " gluten free ", " coeliaque ", " cœliaque ", " céliaque ", " celiac ", " coeliac "].iter().any(|x| b.contains(x)) {
        ajoute(Regle::Evite(famille(&["gluten"])));
    }
    let interdits = [" allergique à ", " allergique a ", " allergique au ", " allergique aux ", " allergic to ", " intolérant au ", " intolérante au ", " intolérant à ", " intolérante à ", " intolerant to ", " jamais de ", " never any ", " ne mange pas de ", " ne mange jamais de ", " don t eat ", " never eat ", " ne supporte pas le ", " ne supporte pas les "];
    if let Some(x) = apres(&b, &interdits) {
        let x = if x == "lactose" { "laitiers".to_string() } else { x };
        ajoute(Regle::Evite(membres(&x)));
    }
    if [" déteste avoir peur ", " deteste avoir peur ", " horreur d avoir peur ", " aime pas avoir peur ", " aime pas les films qui font peur ", " hate being scared ", " hate getting scared ", " don t like being scared ", " don t like scary ", " hate scary ", " scare easily "].iter().any(|x| b.contains(x)) {
        ajoute(Regle::Peur);
    }
    if [" gaucher ", " gauchère ", " gauchere ", " left-handed ", " left handed ", " a lefty "].iter().any(|x| b.contains(x)) {
        ajoute(Regle::Gaucher(true));
    } else if [" droitier ", " droitière ", " droitiere ", " right-handed ", " right handed "].iter().any(|x| b.contains(x)) {
        ajoute(Regle::Gaucher(false));
    }
    // « Mon parfum de glace préféré, c'est la pistache », « My favourite colour is green ».
    let m = mots(p);
    if let Some(k) = m.iter().position(|x| matches!(x.bas.as_str(), "préféré" | "préférée" | "prefere" | "preferee" | "favourite" | "favorite")) {
        let debut = m[..k].iter().rposition(|x| matches!(x.bas.as_str(), "mon" | "ma" | "mes" | "my"));
        let (chose, apres_k): (Vec<String>, usize) = match debut {
            // « mon parfum de glace préféré »
            Some(d) if d + 1 < k => (m[d + 1..k].iter().map(|x| x.bas.clone()).filter(|x| !matches!(x.as_str(), "de" | "d" | "du" | "des")).collect(), k + 1),
            // « my favourite colour »
            Some(d) if d + 1 == k => {
                let fin = m[k + 1..].iter().position(|x| matches!(x.bas.as_str(), "is" | "est" | "c" | "was")).map(|i| k + 1 + i).unwrap_or(m.len());
                (m[k + 1..fin].iter().map(|x| x.bas.clone()).collect(), fin)
            }
            _ => (vec![], 0),
        };
        let valeur: Vec<&Mot> = m[apres_k.min(m.len())..].iter().skip_while(|x| matches!(x.bas.as_str(), "is" | "est" | "c" | "was" | "le" | "la" | "les" | "l" | "the" | "a" | "an" | "un" | "une")).take(4).collect();
        if !chose.is_empty() && chose.len() <= 3 && !valeur.is_empty() && valeur.len() <= 3 {
            ajoute(Regle::Prefere(chose, valeur.iter().map(|x| x.brut.as_str()).collect::<Vec<_>>().join(" ")));
        }
    }
    r
}

/// Les mots de peur (« un film d'horreur »).
const PEUR: &[&str] = &["horreur", "épouvante", "epouvante", "effrayant", "horror", "scary", "frightening", "slasher"];

/// Ce que dit une règle d'une option : contre (vrai), pour (faux), ou rien.
fn juge(regle: &Regle, option: &str) -> Option<bool> {
    let b = aliments(option);
    let mots_option: Vec<&str> = b.split_whitespace().collect();
    match regle {
        Regle::Evite(liste) => {
            // « des pâtes sans gluten » : la famille écartée est déjà retirée.
            if [" sans ", " free ", "-free "].iter().any(|x| b.contains(x)) && FAMILLES.iter().any(|(noms, membres)| noms.iter().chain(membres.iter()).any(|n| b.contains(&format!("sans {n}")) || b.contains(&format!("{n}-free")) || b.contains(&format!("{n} free"))) && liste.iter().any(|x| membres.contains(&x.as_str()))) {
                return None;
            }
            let multi = liste.iter().any(|x| x.contains(' ') && b.contains(&format!(" {x} ")));
            (multi || mots_option.iter().any(|w| liste.iter().any(|x| x == w))).then_some(true)
        }
        Regle::Peur => mots_option.iter().any(|w| PEUR.contains(w)).then_some(true),
        Regle::Gaucher(g) => {
            let gauche = mots_option.iter().any(|w| matches!(*w, "gaucher" | "gauchère" | "gauchers" | "gauchere" | "left-handed" | "left" | "lefty" | "gauche"));
            let droite = mots_option.iter().any(|w| matches!(*w, "droitier" | "droitière" | "droitiers" | "droitiere" | "right-handed" | "right" | "droite"));
            match (gauche, droite) {
                (true, false) => Some(!g),
                (false, true) => Some(*g),
                _ => None,
            }
        }
        Regle::Prefere(_, v) => {
            let v = en_bas(v);
            b.contains(v.as_str()).then_some(false)
        }
    }
}

/// Les deux options d'un choix : « une comédie ou un film d'horreur ? », « the chicken burger or
/// the bean burger? » ; ou, après « lequel me conseilles-tu ? », celles de « j'hésite entre A et B ».
fn options(c: &Conversation) -> Option<(String, String)> {
    let msg = c.message.trim().trim_end_matches(['?', '.', '!', ' ']).replace(['’'], "'");
    let bas = format!(" {} ", msg.to_lowercase());
    let coupe = |t: &str, mot: &str| -> Option<(String, String)> {
        let n = t.matches(mot).count();
        if n != 1 {
            return None;
        }
        let (g, d) = t.split_once(mot)?;
        let d = d.trim().to_string();
        let g = g.trim();
        // L'option de gauche commence comme celle de droite (« pour droitier ou pour gaucher »),
        // sinon au dernier article.
        let premier = d.split_whitespace().next()?.to_lowercase();
        let articles = ["un", "une", "le", "la", "les", "des", "du", "the", "a", "an", "pour", "for", "en", "in"];
        let mg: Vec<&str> = g.split_whitespace().collect();
        let i = if articles.contains(&premier.as_str()) {
            mg.iter().rposition(|w| w.to_lowercase() == premier).or_else(|| mg.iter().rposition(|w| articles.contains(&w.to_lowercase().as_str())))
        } else {
            mg.iter().rposition(|w| articles.contains(&w.to_lowercase().as_str()))
        }?;
        let g = mg[i..].join(" ");
        (g.split_whitespace().count() <= 5 && d.split_whitespace().count() <= 5).then_some((g, d))
    };
    if let Some(o) = coupe(&msg, " ou ").or_else(|| coupe(&msg, " or ")) {
        return Some(o);
    }
    // « Lequel me conseilles-tu ? », « Which one should I pick? »
    let demande = [" lequel ", " laquelle ", " lesquels ", " which one ", " which should ", " which would "].iter().any(|x| bas.contains(x))
        || ((bas.contains(" which ") || bas.contains(" que ")) && [" recommend ", " conseilles ", " conseillez ", " suggest "].iter().any(|x| bas.contains(x)));
    if !demande {
        return None;
    }
    let dernier = c.dits.last()?;
    let b = dernier.replace(['’'], "'");
    let bl = b.to_lowercase();
    let (i, mot, et) = [(" entre ", " et "), (" between ", " and ")].iter().find_map(|(m, e)| bl.find(m).map(|i| (i, *m, *e)))?;
    let reste = &b[i + mot.len()..];
    let reste = reste.split(['.', '?', '!', ';']).next()?;
    let (g, d) = reste.split_once(et)?;
    let (g, d) = (g.trim().to_string(), d.trim().to_string());
    (!g.is_empty() && !d.is_empty() && g.split_whitespace().count() <= 5 && d.split_whitespace().count() <= 5).then_some((g, d))
}

/// Le fait s'applique-t-il à la question (la personne, ou le proche nommé dans la question) ?
fn concerne(f: &Fait, message: &str) -> bool {
    let b = en_bas(message);
    if f.qui.is_empty() {
        // Une question sur un autre nommé (« pour Clara ») n'est pas sur la personne.
        return !mots(message).iter().skip(1).any(est_nom_propre);
    }
    f.qui.iter().any(|w| w.len() > 2 && b.contains(&format!(" {w} ")))
}

fn citer(c: &Conversation, debut: &str, phrase: &str) -> String {
    let vous = mots(&c.message).iter().any(|x| matches!(x.bas.as_str(), "vous" | "votre" | "vos"));
    if c.en {
        format!("{debut}, since you told me: \"{phrase}\"")
    } else if vous {
        format!("{debut}, d'après ce que vous m'avez dit : « {phrase} »")
    } else {
        format!("{debut}, d'après ce que tu m'as dit : « {phrase} »")
    }
}

fn majuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Un conseil : un choix entre deux options, un oui/non (seulement « non » : on ne garantit
/// jamais qu'un plat est sans risque), ou un choix selon une préférence.
fn conseil(c: &Conversation) -> Option<String> {
    let fs: Vec<Fait> = c.dits.iter().flat_map(|d| phrases(d)).flat_map(|p| faits(&p)).filter(|f| concerne(f, &c.message)).collect();
    if fs.is_empty() {
        return None;
    }
    let b = en_bas(&c.message);
    if let Some((g, d)) = options(c) {
        // Pour chaque option : contre (une règle l'écarte), pour (elle va avec une règle).
        let avis = |o: &str| -> (Option<&Fait>, Option<&Fait>) {
            (fs.iter().find(|f| juge(&f.regle, o) == Some(true)), fs.iter().find(|f| juge(&f.regle, o) == Some(false)))
        };
        let (ag, ad) = (avis(&g), avis(&d));
        let choix = match (ag, ad) {
            ((Some(_), _), (None, pour)) => Some((d.clone(), ag.0.or(pour))),
            ((None, pour), (Some(_), _)) => Some((g.clone(), ad.0.or(pour))),
            ((None, Some(f)), (None, None)) => Some((g.clone(), Some(f))),
            ((None, None), (None, Some(f))) => Some((d.clone(), Some(f))),
            _ => None,
        };
        let (o, f) = choix?;
        return Some(citer(c, &majuscule(&o), &f?.phrase));
    }
    // Oui / non : « Je peux manger ce gâteau aux noix ? », « Is a shrimp salad a good choice for me? »
    let question = [
        " je peux ", " puis-je ", " peut-on ", " on peut ", " je pourrais ", " est-ce bon pour moi ", " c est bon pour moi ", " ça me va ", " sans risque ", " je mets ", " je mange ",
        " can i ", " may i ", " could i ", " is it ok ", " is it safe ", " good choice for me ", " good idea for me ", " safe for me ", " ok for me ", " should i eat ", " can she ", " can he ", " can my ", " is it ok for ", " peut-il ", " peut-elle ", " peut manger ", " peut boire ", " peut avoir ",
    ]
    .iter()
    .any(|x| b.contains(x));
    if question {
        let contre = fs.iter().find(|f| matches!(f.regle, Regle::Evite(_)) && juge(&f.regle, &c.message) == Some(true))?;
        return Some(citer(c, if c.en { "No" } else { "Non" }, &contre.phrase));
    }
    // Un choix selon la préférence : « Choisis-moi une glace », « Pick a colour for my new mug ».
    let choisir = [" choisis ", " choisis-moi ", " choisissez ", " propose-moi ", " pick ", " choose ", " suggest ", " recommande-moi ", " recommend "].iter().any(|x| b.contains(x));
    if choisir {
        let mut trouve = fs.iter().filter_map(|f| match &f.regle {
            Regle::Prefere(chose, v) if chose.iter().any(|w| w.len() > 2 && b.split_whitespace().any(|x| meme_mot(x, w))) => Some((v.clone(), f.phrase.clone())),
            _ => None,
        });
        let (v, phrase) = trouve.next()?;
        if trouve.next().is_some() {
            return None;
        }
        return Some(citer(c, &majuscule(&v), &phrase));
    }
    None
}

/// Les âges dits : « Léo a 10 ans, Jade 7 ans et Sacha 4 ans », « My sister Ana is 30 ».
fn ages(p: &str) -> Vec<(String, f64)> {
    let m = mots(p);
    let mut v = Vec::new();
    for (i, x) in m.iter().enumerate() {
        if !est_nom_propre(x) {
            continue;
        }
        let mut j = i + 1;
        while j < m.len() && j <= i + 3 && matches!(m[j].bas.as_str(), "a" | "is" | "est" | "has" | "aged" | "âgé" | "âgée" | "de" | "of" | "just" | "turned" | "vient" | "d" | "avoir" | "now") {
            j += 1;
        }
        let Some(n) = m.get(j).and_then(|y| y.bas.parse::<f64>().ok()) else { continue };
        let unite = m.get(j + 1).map(|y| y.bas.as_str());
        let age = matches!(unite, Some("ans" | "an" | "years" | "year" | "yrs")) || (matches!(unite, None | Some("and" | "et")) && m[i + 1..j].iter().any(|y| matches!(y.bas.as_str(), "is" | "est" | "has" | "aged" | "turned")));
        if age {
            v.push((x.brut.clone(), n));
        }
    }
    v
}

/// Qui est le plus jeune, le plus âgé, celui du milieu.
fn comparer(c: &Conversation) -> Option<String> {
    if c.message.chars().any(|x| x.is_ascii_digit()) {
        return None;
    }
    let b = en_bas(&c.message);
    let jeune = [" plus jeune ", " cadet ", " cadette ", " youngest ", " younger "].iter().any(|x| b.contains(x));
    let vieux = [" plus âgé ", " plus âgée ", " plus agé ", " plus age ", " plus vieux ", " plus vieille ", " aîné ", " aînée ", " aine ", " ainee ", " oldest ", " older ", " eldest ", " elder "].iter().any(|x| b.contains(x));
    let milieu = [" du milieu ", " au milieu ", " middle ", " entre les deux "].iter().any(|x| b.contains(x));
    let qui = [" qui ", " lequel ", " laquelle ", " who ", " which ", " c est lequel ", " c est laquelle "].iter().any(|x| b.contains(x));
    if !qui || (jeune as u8 + vieux as u8 + milieu as u8) != 1 {
        return None;
    }
    let ps: Vec<String> = c.dits.iter().flat_map(|d| phrases(d)).collect();
    let mut tous: Vec<(String, f64)> = Vec::new();
    for p in &ps {
        for (n, a) in ages(p) {
            if let Some(x) = tous.iter_mut().find(|(m, _)| *m == n) {
                x.1 = a;
            } else {
                tous.push((n, a));
            }
        }
    }
    let nom = if tous.len() >= 2 {
        let mut t = tous.clone();
        t.sort_by(|a, b| a.1.total_cmp(&b.1));
        if t.windows(2).any(|w| w[0].1 == w[1].1) {
            return None;
        }
        if jeune {
            t[0].0.clone()
        } else if vieux {
            t[t.len() - 1].0.clone()
        } else if t.len() == 3 {
            t[1].0.clone()
        } else {
            return None;
        }
    } else if milieu {
        // « J'ai trois chats : Tigre, Moka et Plume. » puis « Moka est le plus âgé, Plume la plus jeune. »
        let liste = ps.iter().filter(|p| p.contains(':') || p.matches(',').count() >= 1).map(|p| p.split_once(':').map(|x| x.1.to_string()).unwrap_or(p.clone())).find_map(|p| {
            let noms: Vec<String> = mots(&p).iter().filter(|x| est_nom_propre(x)).map(|x| x.brut.clone()).collect();
            (noms.len() == 3).then_some(noms)
        })?;
        let mut aine = None;
        let mut cadet = None;
        for p in &ps {
            for morceau in p.split([',', ';']) {
                let bm = en_bas(morceau);
                let nom = mots(morceau).iter().find(|x| liste.contains(&x.brut)).map(|x| x.brut.clone());
                if [" plus âgé ", " plus âgée ", " plus vieux ", " plus vieille ", " aîné ", " aînée ", " oldest ", " eldest "].iter().any(|x| bm.contains(x)) {
                    aine = aine.or(nom);
                } else if [" plus jeune ", " cadet ", " cadette ", " youngest "].iter().any(|x| bm.contains(x)) {
                    cadet = cadet.or(nom);
                }
            }
        }
        let (a, j) = (aine?, cadet?);
        let reste: Vec<&String> = liste.iter().filter(|n| **n != a && **n != j).collect();
        if reste.len() != 1 {
            return None;
        }
        reste[0].clone()
    } else {
        return None;
    };
    Some(dire(c, &nom))
}

const RANGS: &[(&str, i32)] = &[
    ("premier", 1), ("première", 1), ("premiere", 1), ("deuxième", 2), ("deuxieme", 2), ("second", 2), ("seconde", 2), ("troisième", 3), ("troisieme", 3), ("quatrième", 4), ("quatrieme", 4),
    ("cinquième", 5), ("dernier", -1), ("dernière", -1), ("derniere", -1), ("first", 1), ("third", 3), ("fourth", 4), ("fifth", 5), ("last", -1),
];

/// Le rang dit dans un texte (« le deuxième », « the last one »), s'il n'y en a qu'un.
fn rang(t: &str) -> Option<i32> {
    let m = mots(t);
    let v: Vec<i32> = m.iter().filter_map(|x| RANGS.iter().find(|(w, _)| *w == x.bas).map(|(_, r)| *r)).collect();
    (v.len() == 1).then(|| v[0])
}

fn pris(liste: &[String], r: i32) -> Option<String> {
    if r == -1 { liste.last().cloned() } else { liste.get((r - 1) as usize).cloned() }
}

/// Une énumération (« A, B et C », « A, B or C ») : ses éléments, s'il y en a au moins deux.
fn enumeration(t: &str) -> Vec<String> {
    let t = t.trim().trim_end_matches(['.', '!', '?', ' ']);
    let t = [", dans cet ordre", " dans cet ordre", ", in that order", " in that order", ", in this order", " in this order"].iter().fold(t.to_string(), |t, f| t.replace(f, ""));
    let v: Vec<String> = t.split(',').flat_map(|x| x.split(" et ").flat_map(|y| y.split(" and ")).flat_map(|y| y.split(" ou ")).flat_map(|y| y.split(" or ")).map(|y| y.trim().to_string()).collect::<Vec<_>>()).filter(|x| !x.is_empty()).collect();
    if v.len() >= 2 && v.iter().all(|x| x.split_whitespace().count() <= 4) { v } else { vec![] }
}

/// « Quel est le deuxième livre de ma liste ? » : la liste dite par la personne, jamais modifiée après.
fn element(c: &Conversation) -> Option<String> {
    let b = en_bas(&c.message);
    if c.message.chars().any(|x| x.is_ascii_digit()) || !(b.contains(" liste ") || b.contains(" list ")) || b.contains(" combien ") || b.contains(" how many ") {
        return None;
    }
    let r = rang(&c.message)?;
    // La dernière liste dite ; un changement après (« ajoute », « enlève ») : `liste` s'en charge.
    let (k, d) = c.dits.iter().enumerate().rev().find(|(_, d)| {
        let bd = en_bas(d);
        bd.contains(" liste ") || bd.contains(" list ")
    })?;
    if c.dits[k + 1..].iter().any(|x| {
        let bx = en_bas(x);
        [" ajoute ", " enlève ", " enleve ", " retire ", " remplace ", " add ", " remove ", " replace ", " mets ", " put "].iter().any(|v| bx.contains(v))
    }) {
        return None;
    }
    let corps = d.split_once(':').map(|x| x.1.to_string()).or_else(|| {
        let bl = d.to_lowercase().replace('’', "'");
        ["j'ai ", "i have ", "i've got ", "there are ", "il y a "].iter().find_map(|m| bl.find(m).map(|i| d[i + m.len()..].to_string()))
    })?;
    let v = enumeration(&corps);
    if v.len() < 2 {
        return None;
    }
    Some(dire(c, &pris(&v, r)?))
}

/// Les noms proposés par l'assistant (« Filou, Gaston ou Praline. ») juste avant le message de la
/// personne d'indice `k` dans le fil. Seuls les noms propres d'une énumération comptent.
fn proposes(c: &Conversation) -> Option<(Vec<String>, usize)> {
    // La dernière réponse de l'assistant qui propose des noms (les « D'accord. » d'après ne comptent pas).
    c.fil.iter().enumerate().rev().filter(|(_, (personne, _))| !personne).find_map(|(i, (_, t))| noms_proposes(t).map(|n| (n, i)))
}

fn noms_proposes(t: &str) -> Option<Vec<String>> {
    let noms: Vec<String> = enumeration(t)
        .iter()
        .filter_map(|x| {
            let m = mots(x);
            let dernier = m.last()?;
            est_nom_propre(dernier).then(|| dernier.brut.clone())
        })
        .collect();
    (noms.len() >= 2).then_some(noms)
}

/// Un choix parmi des noms proposés : « J'aime bien le dernier. » puis « écris une phrase avec ce
/// prénom » ; « lequel de ces prénoms est le plus court ? ».
fn propositions(c: &Conversation) -> Option<String> {
    let (noms, i) = proposes(c)?;
    let b = en_bas(&c.message);
    // Le plus court, le plus long : un seul.
    let court = [" plus court ", " shortest "].iter().any(|x| b.contains(x));
    let long = [" plus long ", " longest "].iter().any(|x| b.contains(x));
    if court || long {
        let n = |x: &String| x.chars().count();
        let cible = if court { noms.iter().map(n).min()? } else { noms.iter().map(n).max()? };
        let v: Vec<&String> = noms.iter().filter(|x| n(x) == cible).collect();
        return (v.len() == 1).then(|| dire(c, v[0]));
    }
    // Le choix de la personne, après la proposition.
    let apres: Vec<&String> = c.fil[i + 1..].iter().filter(|(p, _)| *p).map(|(_, t)| t).collect();
    let choix = apres.iter().rev().find_map(|t| {
        let bt = en_bas(t);
        if !([" j aime ", " je prends ", " je choisis ", " je préfère ", " je prefere ", " va pour ", " i like ", " i ll take ", " i choose ", " i pick ", " i prefer ", " let s go with "].iter().any(|x| bt.contains(x)) || bt.trim().split_whitespace().count() <= 3) {
            return None;
        }
        if let Some(n) = noms.iter().find(|n| mots(t).iter().any(|x| x.brut == **n)) {
            return Some(n.clone());
        }
        pris(&noms, rang(t)?)
    })?;
    let avec = [" ce prénom ", " ce nom ", " ce prenom ", " that name ", " this name ", " use it ", " with it ", " avec lui ", " avec elle ", " phrase ", " sentence "].iter().any(|x| b.contains(x));
    if !avec {
        return None;
    }
    // L'animal ou la personne nommée : « pour ma chienne », « for my cat ».
    let qui = c.dits.iter().chain(std::iter::once(&c.message)).find_map(|d| {
        let m = mots(d);
        let k = m.iter().position(|x| matches!(x.bas.as_str(), "ma" | "mon" | "my"))?;
        let x = m.get(k + 1)?;
        (x.bas.chars().all(char::is_alphabetic) && x.bas.len() > 2).then(|| format!("{} {}", m[k].bas, x.bas))
    });
    Some(match (c.en, qui) {
        (true, Some(q)) => format!("Meet {choix}, {q}!"),
        (true, None) => format!("Meet {choix}!"),
        (false, Some(q)) => format!("Voici {q}, {choix} !"),
        (false, None) => format!("Voici {choix} !"),
    })
}

/// Tutoyer ou vouvoyer comme demandé : « Dis-moi bonjour et demande-moi comment je vais. »
fn adresse(c: &Conversation) -> Option<String> {
    if c.en {
        return None;
    }
    let mut vous: Option<bool> = None;
    for d in &c.dits {
        let b = en_bas(d);
        if [" tutoie ", " tutoie-moi ", " tutoyer ", " tutoies ", " me tutoie ", " tutoyez "].iter().any(|x| b.contains(x)) {
            vous = Some(false);
        }
        if [" vouvoie ", " vouvoie-moi ", " vouvoyer ", " vouvoies ", " me vouvoie ", " vouvoyez "].iter().any(|x| b.contains(x)) {
            vous = Some(true);
        }
    }
    let vous = vous?;
    let t = c.message.trim().trim_end_matches(['.', '!', '?', ' ']).replace('’', "'");
    let mut sortie: Vec<String> = Vec::new();
    for morceau in t.split(" et ").flat_map(|x| x.split(", ")) {
        let m = morceau.trim();
        let bm = m.to_lowercase();
        let salut = [("dis-moi bonjour", "Bonjour !"), ("dis-moi bonsoir", "Bonsoir !"), ("salue-moi", "Bonjour !"), ("dis-moi salut", "Salut !"), ("souhaite-moi une bonne journée", "Bonne journée !"), ("souhaite-moi bonne nuit", "Bonne nuit !")];
        if let Some((_, s)) = salut.iter().find(|(f, _)| bm == *f) {
            sortie.push(s.to_string());
            continue;
        }
        let q = bm.strip_prefix("demande-moi ")?;
        if q == "comment je vais" || q == "comment ça va" {
            sortie.push(if vous { "Comment allez-vous ?" } else { "Comment vas-tu ?" }.into());
            continue;
        }
        let r = q.strip_prefix("si ")?;
        let verbes = [
            ("j'ai ", "As-tu", "Avez-vous"), ("je suis ", "Es-tu", "Êtes-vous"), ("je vais ", "Vas-tu", "Allez-vous"), ("je veux ", "Veux-tu", "Voulez-vous"), ("je peux ", "Peux-tu", "Pouvez-vous"),
            ("j'aime ", "Aimes-tu", "Aimez-vous"), ("je fais ", "Fais-tu", "Faites-vous"), ("je dors ", "Dors-tu", "Dormez-vous"), ("je mange ", "Manges-tu", "Mangez-vous"), ("je viens ", "Viens-tu", "Venez-vous"),
        ];
        let (f, tu, vo) = verbes.iter().find(|(f, _, _)| r.starts_with(f))?;
        let reste = &r[f.len()..];
        // « mon », « ma », « mes » de la personne deviennent ceux de l'autre.
        let reste: Vec<String> = reste
            .split_whitespace()
            .map(|w| match (w, vous) {
                ("mon", false) => "ton".into(),
                ("ma", false) => "ta".into(),
                ("mes", false) => "tes".into(),
                ("mon" | "ma", true) => "votre".into(),
                ("mes", true) => "vos".into(),
                ("je" | "j'" | "me" | "moi", _) => return String::new(),
                _ => w.to_string(),
            })
            .collect();
        if reste.iter().any(|w| w.is_empty()) {
            return None;
        }
        sortie.push(format!("{} {} ?", if vous { vo } else { tu }, reste.join(" ")));
    }
    (!sortie.is_empty()).then(|| sortie.join(" "))
}

const COULEURS: &[&str] = &[
    "rouge", "bleu", "bleue", "vert", "verte", "jaune", "orange", "violet", "violette", "rose", "noir", "noire", "blanc", "blanche", "gris", "grise", "marron", "beige", "turquoise", "red", "blue", "green", "yellow",
    "purple", "pink", "black", "white", "grey", "gray", "brown",
];
const NUANCES: &[&str] = &["sauge", "marine", "ciel", "foncé", "foncée", "clair", "claire", "pâle", "pale", "olive", "émeraude", "emeraude", "pastel", "canard", "navy", "dark", "light", "sage", "pastel", "forest", "sky"];

/// Une valeur corrigée plus loin : « une table pour 4 personnes » puis « finalement on sera 6 » ;
/// « repeindre en bleu » puis « non, plutôt en vert sauge ».
fn corrigee(c: &Conversation) -> Option<String> {
    if c.message.chars().any(|x| x.is_ascii_digit()) {
        return None;
    }
    let b = en_bas(&c.message);
    let ps: Vec<String> = c.dits.iter().flat_map(|d| phrases(d)).collect();
    let corrige = |p: &str| {
        let bp = en_bas(p);
        mots(p).iter().any(|x| CORRECTION.contains(&x.bas.as_str())) || [" ah non ", " non ", " oups ", " oops ", " no wait ", " en fait "].iter().any(|x| bp.contains(x))
    };
    if [" combien de personnes ", " pour combien ", " how many people ", " how many guests ", " for how many "].iter().any(|x| b.contains(x)) {
        let mut v: Vec<(String, bool)> = Vec::new();
        for p in &ps {
            let m = mots(p);
            for (i, x) in m.iter().enumerate() {
                if x.bas.parse::<u32>().is_err() {
                    continue;
                }
                let avant = if i > 0 { m[i - 1].bas.as_str() } else { "" };
                let avant2 = if i > 1 { m[i - 2].bas.as_str() } else { "" };
                let apres = m.get(i + 1).map(|y| y.bas.as_str()).unwrap_or("");
                let ok = matches!(apres, "personnes" | "personne" | "people" | "guests" | "convives" | "invités")
                    || matches!((avant2, avant), ("on", "sera") | ("nous", "serons") | ("ll", "be") | ("will", "be") | ("table", "pour") | ("table", "for"));
                if ok {
                    v.push((x.bas.clone(), corrige(p)));
                }
            }
        }
        let (dernier, corrige_le) = v.last()?.clone();
        if v.len() > 1 && !corrige_le {
            return None;
        }
        return Some(dire(c, &dernier));
    }
    if [" quelle couleur ", " what colour ", " what color ", " which colour ", " which color "].iter().any(|x| b.contains(x)) {
        let mut derniere: Option<String> = None;
        let mut n = 0;
        for p in &ps {
            let m = mots(p);
            let couleurs: Vec<usize> = m.iter().enumerate().filter(|(_, x)| COULEURS.contains(&x.bas.as_str())).map(|(i, _)| i).collect();
            if couleurs.is_empty() {
                continue;
            }
            // Dans une phrase qui corrige, la couleur qui suit le mot de correction.
            let k = if corrige(p) && n > 0 {
                let mc = m.iter().position(|x| CORRECTION.contains(&x.bas.as_str()) || matches!(x.bas.as_str(), "non" | "no"))?;
                *couleurs.iter().find(|&&i| i > mc)?
            } else if couleurs.len() == 1 {
                couleurs[0]
            } else {
                return None;
            };
            let mut t = m[k].bas.clone();
            if let Some(x) = m.get(k + 1).filter(|x| NUANCES.contains(&x.bas.as_str())) {
                t = format!("{t} {}", x.bas);
            }
            if n > 0 && !corrige(p) {
                return None;
            }
            derniere = Some(t);
            n += 1;
        }
        return Some(dire(c, &derniere?));
    }
    None
}

/// Une liste tenue au fil de la conversation, plus large que `liste` (03/12) : « J'ai trois
/// réunions demain : à 9 h, à 11 h et à 15 h. » puis « Annule celle de 11 h. » ; « Bruno ne vient
/// plus, mais Fanny et Gil s'ajoutent » ; « I finished the first one ». Demandée par « combien… »,
/// « le premier… », « le dernier… », « que reste-t-il ? ». Un changement mal compris : rien.
fn liste_large(c: &Conversation) -> Option<String> {
    let b = en_bas(&c.message);
    let ps: Vec<String> = c.dits.iter().flat_map(|d| phrases(d)).collect();
    // Le début : « … : a, b et c ».
    let (k, tete, mut items) = ps.iter().enumerate().find_map(|(k, p)| {
        let (g, d) = p.split_once(':')?;
        let v: Vec<String> = enumeration(d).into_iter().map(|x| sans_article(&x)).collect();
        (v.len() >= 2).then(|| (k, en_bas(g), v))
    })?;
    // La question parle de cette liste.
    let nom_de_liste = tete.split_whitespace().filter(|w| w.len() > 3).any(|w| b.split_whitespace().any(|x| meme_mot(x, w)));
    if !(b.contains(" liste ") || b.contains(" list ") || nom_de_liste) {
        return None;
    }
    let combien = [" combien ", " how many "].iter().any(|x| b.contains(x));
    let premier = [" premier ", " première ", " premiere ", " first "].iter().any(|x| b.contains(x));
    let dernier = [" dernier ", " dernière ", " derniere ", " last "].iter().any(|x| b.contains(x));
    let quels = [" quelles ", " quels ", " lesquels ", " lesquelles ", " which ", " what s left ", " what is left ", " what remains ", " que reste ", " qu est-ce qui reste ", " what s still "].iter().any(|x| b.contains(x));
    if !(combien || premier || dernier || quels) {
        return None;
    }
    let cle = |x: &str| -> Vec<String> { mots(x).iter().filter(|w| w.bas.len() > 2 || w.bas.chars().all(|c| c.is_ascii_digit())).filter(|w| !PETITS.contains(&w.bas.as_str())).map(|w| w.bas.clone()).collect() };
    const RETRAIT: &[&str] = &[
        " enlève ", " enleve ", " retire ", " supprime ", " efface ", " oublie ", " oublie-le ", " oublie-la ", " annule ", " ne vient plus ", " ne viendra pas ", " ne vient pas ", " fini ", " finie ", " terminé ", " terminée ",
        " remove ", " delete ", " drop ", " cancel ", " forget ", " finished ", " done ", " isn t coming ", " can t come ", " won t come ", " not coming ", " completed ",
    ];
    const AJOUT: &[&str] = &[" ajoute ", " rajoute ", " mets ", " s ajoute ", " s ajoutent ", " ajoutent ", " add ", " put ", " are joining ", " is joining ", " join "];
    for p in &ps[k + 1..] {
        let bp = en_bas(p);
        let retire = RETRAIT.iter().any(|x| bp.contains(x));
        let ajoute = AJOUT.iter().find(|x| bp.contains(*x));
        let cites: Vec<usize> = items.iter().enumerate().filter(|(_, it)| cle(it).iter().any(|w| bp.split_whitespace().any(|x| meme_mot(x, w)))).map(|(i, _)| i).collect();
        if retire {
            let mut a_enlever = cites.clone();
            if a_enlever.is_empty() {
                let r = rang(p)?;
                let i = if r == -1 { items.len().checked_sub(1)? } else { (r - 1) as usize };
                if i >= items.len() {
                    return None;
                }
                a_enlever.push(i);
            }
            if ajoute.is_none() && a_enlever.len() > 1 {
                return None;
            }
            for i in a_enlever.into_iter().rev() {
                items.remove(i);
            }
        }
        if let Some(verbe) = ajoute {
            let devant = [" en premier ", " au début ", " au debut ", " en tête ", " first ", " at the top ", " at the start "].iter().any(|x| bp.contains(x));
            let m = mots(p);
            let nouveaux_noms: Vec<String> = m.iter().skip(1).filter(|x| est_nom_propre(x) && !items.iter().any(|it| it.contains(&x.brut))).map(|x| x.brut.clone()).collect();
            let nouveaux = if !nouveaux_noms.is_empty() {
                nouveaux_noms
            } else {
                // L'objet après le verbe : « mets les billets », « ajoute un pull ».
                let v = verbe.trim();
                let i = m.iter().position(|x| x.bas == v || (v.starts_with("s ") && x.bas == v[2..]))?;
                let objet: Vec<&str> = m[i + 1..].iter().map(|x| x.brut.as_str()).take_while(|x| !matches!(x.to_lowercase().as_str(), "à" | "au" | "en" | "to" | "at" | "on")).collect();
                let o = sans_article(&objet.join(" "));
                if o.is_empty() || o.split_whitespace().count() > 4 {
                    return None;
                }
                vec![o]
            };
            for n in nouveaux {
                if devant {
                    items.insert(0, n);
                } else {
                    items.push(n);
                }
            }
        }
        if !retire && ajoute.is_none() && !cites.is_empty() {
            // Un élément nommé sans changement compris : on ne sait pas ce qu'il devient.
            return None;
        }
    }
    if items.is_empty() {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if combien {
        parts.push(items.len().to_string());
    }
    if premier && !dernier {
        parts.push(format!("{} {}", if c.en { "first:" } else { "premier :" }, items[0]));
    }
    if dernier && !premier {
        parts.push(format!("{} {}", if c.en { "last:" } else { "dernier :" }, items[items.len() - 1]));
    }
    if quels || (combien && !premier && !dernier) {
        parts.push(items.join(", "));
    }
    Some(dire(c, &parts.join(" ; ")))
}

/// La meilleure hypothèse de la mémoire quand aucun outil n'a répondu (cap de Tony, 03/12 :
/// plus aucun silence) : la phrase de la personne la plus proche de la question par le sens
/// JEPA, citée telle quelle. La réponse cite la phrase,
/// sans formule de doute (cap de Tony du 03/12). Une salutation ou un remerciement seuls ne sont jamais cités.
/// Une phrase de refus (« je ne peux pas », « I can't »…) n'est jamais citée non plus : la réponse se lirait
/// comme un refus de Pioupiou (cap de Tony du 03/12).
pub fn hypothese(c: &Conversation, sens: &dyn Fn(&str) -> Vec<f32>) -> Option<String> {
    // 08/12 : un ordre déjà exécuté (« Mets le mode sombre… » suivi de « ✓ Mode sombre activé. » ou
    // « Dans l'ordre : … ») n'est pas un fait de la personne : jamais cité pour la demande suivante.
    let executes: Vec<&str> = c.fil.windows(2).filter(|w| w[0].0 && !w[1].0 && { let r = w[1].1.trim_start(); r.starts_with('✓') || r.starts_with("Dans l'ordre") || r.starts_with("In order") }).map(|w| w[0].1.trim()).collect();
    let mut ps: Vec<String> = c.dits.iter().filter(|d| !executes.contains(&d.trim())).flat_map(|d| phrases(d)).filter(|p| mots(p).len() >= 3 && !refus(p)).collect();
    // Rien que des refus chez la personne : on cherche aussi dans tout le fil, réponses comprises.
    // Tout ce que la personne a dit était des ordres déjà faits : rien à citer (le message seul répond).
    if ps.is_empty() && !executes.is_empty() {
        return None;
    }
    if ps.is_empty() {
        ps = c.fil.iter().flat_map(|(_, d)| phrases(d)).filter(|p| mots(p).len() >= 3 && !refus(p)).collect();
    }
    // Encore rien : les refus de la personne, redits comme une contrainte (« I can't eat » → « I must not eat »).
    if ps.is_empty() {
        ps = c.dits.iter().flat_map(|d| phrases(d)).map(|p| contrainte(&p)).filter(|p| mots(p).len() >= 3 && !refus(p)).collect();
    }
    if ps.is_empty() {
        return None;
    }
    let eq = sens(&c.message);
    let (i, _) = ps.iter().enumerate().map(|(i, p)| (i, crate::modele::cosinus(&eq, &sens(p)))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    let p = ps[i].trim();
    Some(if c.en {
        format!("From what you told me: \"{p}\"")
    } else if mots(&c.message).iter().any(|x| matches!(x.bas.as_str(), "vous" | "votre" | "vos")) {
        format!("D'après ce que vous m'avez dit : « {p} »")
    } else {
        format!("D'après ce que tu m'as dit : « {p} »")
    })
}

/// Tout ce qui demande de raisonner un peu sur ce qui a été dit (voir plus haut).
fn raisonner(c: &Conversation) -> Option<String> {
    conseil(c).or_else(|| liste_large(c)).or_else(|| comparer(c)).or_else(|| element(c)).or_else(|| propositions(c)).or_else(|| adresse(c)).or_else(|| corrigee(c))
}

/// Retrouver la valeur demandée dans la conversation (voir l'en-tête du module).
fn retrouver(c: &Conversation, q: &Question, sens: &dyn Fn(&str) -> Vec<f32>) -> Option<String> {
    let q = q.clone();
    let ps: Vec<String> = c.dits.iter().flat_map(|d| phrases(d)).collect();
    // Chaque phrase : ses valeurs, si elle parle du sujet, si elle corrige.
    let lues: Vec<(Vec<String>, bool, bool)> = ps
        .iter()
        .map(|p| {
            let (v, parle) = valeurs(&q, p);
            let m = mots(p);
            let bas = format!(" {} ", m.iter().map(|x| x.bas.as_str()).collect::<Vec<_>>().join(" "));
            let corrige = m.iter().any(|x| CORRECTION.contains(&x.bas.as_str())) || bas.contains(" en fait ");
            (v, parle, corrige)
        })
        .collect();
    // Qui appeler : une seule personne dite en tout, sinon rien (03/12).
    if q.sorte == Sorte::Appel {
        let mut toutes: Vec<String> = lues.iter().flat_map(|l| l.0.iter().map(|x| x.to_lowercase())).collect();
        toutes.sort();
        toutes.dedup();
        if toutes.len() > 1 {
            return None;
        }
        // Une autre phrase parle d'appeler quelqu'un sans qu'on le lise (« je dois aussi appeler ma mère ») : doute.
        let parle_d_appeler = |p: &str| mots(p).iter().any(|x| matches!(x.bas.as_str(), "appeler" | "rappeler" | "téléphoner" | "call"));
        if (0..ps.len()).any(|i| parle_d_appeler(&ps[i]) && lues[i].0.is_empty()) {
            return None;
        }
    }
    // La phrase de départ : la dernière qui parle du sujet et porte une valeur.
    let depart = (0..ps.len()).rev().find(|&i| lues[i].1 && !lues[i].0.is_empty())?;
    // Le sens JEPA : parmi les phrases qui portent une valeur de cette sorte, celle de départ
    // doit être la plus proche de la question (sinon c'est d'autre chose qu'on parle).
    let eq = sens(&c.message);
    let proximite = |i: usize| crate::modele::cosinus(&eq, &sens(&ps[i]));
    let porteuses: Vec<usize> = (0..ps.len()).filter(|&i| !lues[i].0.is_empty()).collect();
    let p_depart = proximite(depart);
    if porteuses.iter().any(|&i| i != depart && !lues[i].2 && proximite(i) > p_depart + 1e-6 && !lues[i].1) {
        return None;
    }
    if p_depart < SENS_MIN {
        return None;
    }
    let mut choisie = depart;
    // Une correction plus loin (« finalement, c'est jeudi ») remplace la valeur.
    for i in depart + 1..ps.len() {
        if !lues[i].0.is_empty() && lues[i].2 {
            choisie = i;
        }
    }
    // Une correction plus loin dont on ne lit pas la valeur (« Actually, it's Oscar. » pour un
    // nom) : l'ancienne valeur serait fausse ; « c'est X » / « it's X » se lit, sinon rien.
    let mut corrigee: Option<String> = None;
    for i in choisie + 1..ps.len() {
        if lues[i].2 && lues[i].0.is_empty() {
            let m = mots(&ps[i]);
            let b = |k: usize| m.get(k).map(|x| x.bas.as_str()).unwrap_or("");
            let lu = (0..m.len()).find_map(|k| match (b(k), b(k + 1)) {
                ("c", "est") | ("it", "s") | ("it", "is") | ("s", "appelle") => nom_a(&m, k + 2),
                _ => None,
            });
            match lu {
                Some(n) if matches!(q.sorte, Sorte::Nom | Sorte::MonNom | Sorte::Surnom | Sorte::Ville) => corrigee = Some(n),
                _ => return None,
            }
        }
    }
    // Le complément de la question (« avec l'avocat ») doit être dans la phrase retenue.
    if let Some(s) = q.sujet.as_deref()
        && let Some(c) = complement(&mots(&c.message), s)
        && !mots(&ps[depart]).iter().chain(mots(&ps[choisie]).iter()).any(|x| meme_mot(&x.bas, &c))
    {
        return None;
    }
    if let Some(n) = corrigee {
        return Some(dire(c, &n));
    }
    let v = &lues[choisie].0;
    if v.len() != 1 {
        return None;
    }
    // Une autre phrase sur le même sujet, plus haut, avec une autre valeur et sans correction
    // ensuite : déjà réglé par « la dernière » ; mais deux phrases du même message qui se
    // contredisent sans mot de correction : doute.
    if choisie == depart
        && (0..depart).any(|i| lues[i].1 && !lues[i].0.is_empty() && lues[i].0 != *v && !lues[depart].2)
        && q.sorte != Sorte::MonNom
    {
        return None;
    }
    Some(dire(c, &v[0]))
}

/// Proximité de sens minimale entre la question et la phrase retrouvée.
pub const SENS_MIN: f32 = 0.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// Un sens de test : sac de mots haché (le vrai est l'encodeur JEPA).
    fn sac(t: &str) -> Vec<f32> {
        let mut v = vec![0.0; 64];
        for m in mots(t) {
            let h = m.bas.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
            v[(h % 64) as usize] += 1.0;
        }
        v
    }

    fn conv(dits: &[&str], message: &str) -> Conversation {
        Conversation { dits: dits.iter().map(|s| s.to_string()).collect(), message: message.into(), en: false, fil: vec![] }
    }

    #[test]
    fn lit_la_conversation_ecrite() {
        let t = "Conversation jusqu'ici :\nUtilisateur : Mon lapin s'appelle Caramel.\nAssistant : Mignon !\n\nNouveau message : Comment s'appelle mon lapin ?";
        let c = lire(t).unwrap();
        assert_eq!(c.dits, vec!["Mon lapin s'appelle Caramel."]);
        assert_eq!(c.message, "Comment s'appelle mon lapin ?");
        assert!(lire("Comment s'appelle mon lapin ?").is_none());
    }

    #[test]
    fn memoire_limitee() {
        let mut t = String::from("Conversation jusqu'ici :\nUtilisateur : Mon lapin s'appelle Caramel.\n");
        for i in 0..MAX_MESSAGES {
            t.push_str(&format!("Utilisateur : Message numéro {i}.\n"));
        }
        t.push_str("\nNouveau message : Comment s'appelle mon lapin ?");
        let c = lire(&t).unwrap();
        assert_eq!(c.dits.len(), MAX_MESSAGES);
        assert!(!c.dits.iter().any(|d| d.contains("Caramel")));
        let long = "x".repeat(MAX_CARACTERES);
        let c = lire(&format!("Conversation jusqu'ici :\nUtilisateur : Mon lapin s'appelle Caramel.\nUtilisateur : {long}\nUtilisateur : Il fait beau.\n\nNouveau message : Et alors ?")).unwrap();
        assert_eq!(c.dits, vec!["Il fait beau."]);
    }

    #[test]
    fn retrouve_ce_qui_a_ete_dit() {
        let r = |d: &[&str], m: &str| repondre(&conv(d, m), &sac);
        assert_eq!(r(&["Mon lapin s'appelle Caramel."], "Comment s'appelle mon lapin ?").as_deref(), Some("D'après ce que tu m'as dit : Caramel."));
        assert_eq!(r(&["La réunion d'équipe est lundi.", "En fait, elle est reportée à mercredi."], "Quel jour est ma réunion ?").as_deref(), Some("D'après ce que tu m'as dit : mercredi."));
        assert_eq!(r(&["Je suis né à Brest mais j'habite à Grenoble depuis dix ans."], "Tu te rappelles ma ville ?").as_deref(), Some("D'après ce que tu m'as dit : Grenoble."));
        assert_eq!(r(&["Le digicode de mon immeuble est 2591, au deuxième étage."], "Redis-moi le code de mon immeuble.").as_deref(), Some("D'après ce que tu m'as dit : 2591."));
        assert_eq!(r(&["Mon cours de yoga commence à 18 h 30."], "À quelle heure est mon cours ?").as_deref(), Some("D'après ce que tu m'as dit : 18:30."));
        assert_eq!(r(&["Mon départ en vacances est prévu le 12 juillet."], "Rappelle-moi la date de mon départ.").as_deref(), Some("D'après ce que tu m'as dit : 12 juillet."));
    }

    #[test]
    fn relit_liste_surnom_salut() {
        let r = |d: &[&str], m: &str| repondre(&conv(d, m), &sac);
        assert_eq!(r(&["Ma liste pour la fête : chips, jus d'orange, gobelets.", "Retire les gobelets et ajoute des serviettes."], "Relis-moi la liste.").as_deref(), Some("D'après ce que tu m'as dit : chips, jus d'orange, serviettes."));
        assert_eq!(r(&["Ma liste : farine, sucre.", "Enlève le chocolat."], "Que contient ma liste ?"), None);
        assert_eq!(r(&["Ma liste : farine, sucre.", "Remplace le sucre par du miel."], "Que contient ma liste ?").as_deref(), Some("D'après ce que tu m'as dit : farine, miel."));
        assert_eq!(r(&["Ma liste : farine, sucre.", "Finalement pas de sucre."], "Que contient ma liste ?"), None);
        assert_eq!(r(&["Appelle-moi Chef, s'il te plaît.", "Quelle heure est-il à Tokyo ?"], "Et comment tu dois m'appeler ?").as_deref(), Some("D'après ce que tu m'as dit : Chef."));
        assert_eq!(r(&["Mes amis m'appellent Lulu, appelle-moi Lulu aussi."], "Souhaite-moi une bonne nuit.").as_deref(), Some("Bonne nuit, Lulu !"));
        assert_eq!(r(&["Combien font 3 fois 7 ?", "Et la capitale du Chili ?"], "Quelle était ma première question ?").as_deref(), Some("Tu m'as dit : « Combien font 3 fois 7 ? »"));
        assert_eq!(r(&["Le mot de passe du club est : girafe bleue."], "Redis-moi le mot de passe.").as_deref(), Some("D'après ce que tu m'as dit : girafe bleue."));
        assert_eq!(r(&["Mon train part de Rennes à 8 h et arrive à Paris."], "D'où part mon train ?").as_deref(), Some("D'après ce que tu m'as dit : Rennes."));
        assert_eq!(r(&["Mon train part de Rennes à 8 h et arrive à Paris."], "Où arrive mon train ?").as_deref(), Some("D'après ce que tu m'as dit : Paris."));
    }

    #[test]
    fn cache_du_sens() {
        let appels = std::sync::atomic::AtomicUsize::new(0);
        let enc = |t: &str| {
            appels.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            sac(t)
        };
        let t = "Phrase unique du test de cache 7f3a.";
        let a = sens_en_cache(t, &enc);
        let b = sens_en_cache(t, &enc);
        assert_eq!(a, b);
        assert_eq!(appels.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(taille_cache() >= 1 && taille_cache() <= CACHE_MAX);
    }

    #[test]
    fn souvenirs_sur_le_disque() {
        let d = std::env::temp_dir().join(format!("pioupiou-memoire-test-{}", std::process::id()));
        let f = d.join("souvenirs.bin");
        ecrire_fichier(&f, &["Mon chat s'appelle Tigrou.".to_string()]).unwrap();
        let brut = std::fs::read(&f).unwrap();
        assert!(!String::from_utf8_lossy(&brut).contains("Tigrou"), "le fichier doit être chiffré");
        assert_eq!(lire_fichier(&f), vec!["Mon chat s'appelle Tigrou."]);
        // Les souvenirs passent devant le nouveau message.
        let t = format!("Conversation jusqu'ici :\nUtilisateur : {}\n\nNouveau message : Comment s'appelle mon chat ?", lire_fichier(&f)[0]);
        assert_eq!(repondre(&lire(&t).unwrap(), &sac).as_deref(), Some("D'après ce que tu m'as dit : Tigrou."));
        std::fs::write(&f, b"abime").unwrap();
        assert!(lire_fichier(&f).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn se_tait_au_moindre_doute() {
        let r = |d: &[&str], m: &str| repondre(&conv(d, m), &sac);
        // Deux jours dans la même phrase.
        assert_eq!(r(&["Mon dentiste, c'est mardi ou jeudi."], "Quel jour est mon dentiste ?"), None);
        // Un calcul demandé.
        assert_eq!(r(&["Mon train part à 9 h."], "Il a 10 minutes de retard, à quelle heure part mon train ?"), None);
        // Rien de dit sur ce sujet.
        assert_eq!(r(&["Mon chat s'appelle Tigrou."], "Comment s'appelle mon chien ?"), None);
        // Pas de sujet.
        assert_eq!(r(&["Mon chat s'appelle Tigrou."], "Quel jour sommes-nous ?"), None);
    }
}

/// Vrai si la phrase se lit comme un refus ou un aveu d'ignorance, en français ou en anglais.
fn refus(p: &str) -> bool {
    let b = p.to_lowercase().replace('’', "'");
    ["ne peux pas", "ne peut pas", "ne sais pas", "pas compétent", "impossible", "can't", "cannot", "can not", "don't know", "unable"]
        .iter()
        .any(|x| b.contains(x))
}

/// Redit un refus de la personne comme une contrainte, sans formule de refus.
fn contrainte(p: &str) -> String {
    let mut s = p.replace('’', "'");
    for (a, b) in [
        ("can't", "must not"), ("Can't", "Must not"), ("cannot", "must not"), ("Cannot", "Must not"), ("can not", "must not"),
        ("am unable to", "must not"), ("I don't know", "I am unsure about"),
        ("ne peux pas", "dois éviter de"), ("ne peut pas", "doit éviter de"), ("ne sais pas", "cherche encore"),
    ] {
        s = s.replace(a, b);
    }
    s
}
