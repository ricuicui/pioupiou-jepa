// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Règles sûres, appliquées après l'aiguilleur là où une erreur ferait l'inverse de la
//! demande. L'aiguilleur reconnaît une commande de thème ; la règle choisit sombre ou clair
//! d'après les mots et la négation (« turn off dark mode » → clair).

const SOMBRE: &[&str] = &["sombre", "nuit", "noir", "fonce", "dark", "night", "black"];
const CLAIR: &[&str] = &["clair", "jour", "blanc", "light", "day", "white"];
const NEGATIONS: &[&str] = &[
    "off", "disable", "remove", "exit", "stop", "desactive", "desactiver", "enleve", "enlever", "coupe", "couper", "retire", "retirer",
    "quitte", "quitter", "sors", "sortir", "arrete", "arreter", "sans", "plus",
];

fn mots(texte: &str) -> Vec<String> {
    let sans_accents: String = texte
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' => 'u',
            'ç' => 'c',
            _ => c,
        })
        .collect();
    sans_accents.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect()
}

/// Petits mots permis entre une négation et le thème (« désactive LE MODE sombre »).
const LIENS: &[&str] = &["le", "la", "les", "l", "du", "de", "des", "d", "mode", "theme", "the", "a", "an", "my", "mon", "ma", "this", "ce"];

/// Le thème voulu : `Some(true)` sombre, `Some(false)` clair, `None` si la demande ne le dit pas.
/// Le dernier thème nommé l'emporte (« passe du sombre au clair ») ; une négation l'inverse
/// quand un seul thème est nommé et qu'elle porte sur lui : placée avant, séparée seulement
/// par de petits mots (« désactive le mode sombre », « turn off dark mode »). Ailleurs, « plus »,
/// « sans » ou « stop » ne nient rien (« passe en mode sombre sans attendre », « Stop! Switch
/// to dark mode »).
pub fn theme_voulu(texte: &str) -> Option<bool> {
    let m = mots(texte);
    let theme = |w: &str| if SOMBRE.contains(&w) { Some(true) } else if CLAIR.contains(&w) { Some(false) } else { None };
    let places: Vec<(usize, bool)> = m.iter().enumerate().filter_map(|(i, w)| theme(w).map(|t| (i, t))).collect();
    let &(_, dernier) = places.last()?;
    let un_seul = places.iter().all(|&(_, t)| t == dernier);
    let porte_sur = |j: usize| (0..j).rev().take_while(|&i| i + 4 >= j).any(|i| NEGATIONS.contains(&m[i].as_str()) && m[i + 1..j].iter().all(|w| LIENS.contains(&w.as_str())));
    let negation = un_seul && places.iter().any(|&(j, _)| porte_sur(j));
    Some(if negation { !dernier } else { dernier })
}

/// L'action finale d'une commande de thème, d'après la règle (les autres actions passent).
pub fn corriger_theme<'a>(action: &'a str, texte: &str) -> &'a str {
    if !action.starts_with("apparence.") {
        return action;
    }
    match theme_voulu(texte) {
        Some(true) => "apparence.sombre",
        Some(false) => "apparence.claire",
        None => action,
    }
}

/// Mots qui coupent le son / qui le remettent, comparés entiers (sans accents).
const SON_COUPER: &[&str] = &[
    "coupe", "couper", "arrete", "arreter", "eteins", "eteindre", "stop", "stoppe", "stopper", "desactive", "desactiver", "sourdine",
    "silence", "muet", "mute", "off", "disable",
];
const SON_ACTIVER: &[&str] = &[
    "active", "activer", "allume", "allumer", "rallume", "demarre", "demarrer", "remets", "remettre", "reactive", "unmute", "on", "enable",
    "start",
];

/// Le son voulu : `Some(true)` couper, `Some(false)` remettre, `None` si la demande ne le dit
/// pas clairement (aucun mot, ou des mots des deux côtés : « on coupe le son ? »).
pub fn son_voulu(texte: &str) -> Option<bool> {
    let m = mots(texte);
    let couper = m.iter().any(|w| SON_COUPER.contains(&w.as_str()));
    let activer = m.iter().any(|w| SON_ACTIVER.contains(&w.as_str()));
    match (couper, activer) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// Ce que disent les mots d'une demande sur le volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Volume {
    Monter,
    Baisser,
    /// Des mots des deux côtés, ou niés (« ne monte pas le son ») : ne rien exécuter.
    Doute,
}

const VOLUME_MONTER: &[&str] = &[
    "monte", "monter", "montes", "montez", "remonte", "remonter", "augmente", "augmenter", "augmentes", "augmentez", "hausse", "hausser",
    "louder", "raise", "increase", "up",
];
const VOLUME_BAISSER: &[&str] = &[
    "baisse", "baisser", "baisses", "baissez", "rebaisse", "diminue", "diminuer", "diminues", "diminuez", "reduis", "reduire", "reduisez",
    "quieter", "softer", "lower", "decrease", "reduce", "down",
];
const VOLUME_FORT: &[&str] = &["fort", "forte", "haut", "loud", "bruyant", "son", "volume", "sound", "bruit", "noise", "high"];
const VOLUME_BAS: &[&str] = &["bas", "doux", "doucement", "faible", "quiet", "low", "soft"];
/// Mots de remplissage permis entre « plus » et « fort » (« un peu plus, genre, fort »).
const VOLUME_LIENS: &[&str] = &["de", "du", "en", "un", "peu", "genre", "euh", "uh", "um", "like", "so"];
const VOLUME_NEGATIONS: &[&str] = &["pas", "ne", "n", "not", "t", "don", "dont", "never", "jamais", "stop", "arrete", "evite"];

/// Le volume voulu, en français et en anglais ; `None` si les mots ne le disent pas.
pub fn volume_voulu(texte: &str) -> Option<Volume> {
    // « + fort », « - fort » : écrits comme dans un SMS, dits « plus », « moins ».
    let texte = format!(" {texte}").replace('+', " plus ").replace(['\n', '\u{a0}'], " ");
    let m = mots(&texte.replace(" -", " moins ").replace(" −", " moins "));
    // Le mot après celui de rang `i`, remplissage passé.
    let suivant = |i: usize| m[i + 1..].iter().map(String::as_str).find(|w| !VOLUME_LIENS.contains(w)).unwrap_or("");
    let (mut monter, mut baisser) = (false, false);
    for (i, w) in m.iter().enumerate() {
        let w = w.as_str();
        let apres = suivant(i);
        let (fort, bas) = (VOLUME_FORT.contains(&apres), VOLUME_BAS.contains(&apres));
        let voulu = match w {
            w if VOLUME_MONTER.contains(&w) => Some(true),
            w if VOLUME_BAISSER.contains(&w) => Some(false),
            "plus" | "more" if fort => Some(true),
            "plus" | "more" if bas => Some(false),
            "moins" | "less" if fort => Some(false),
            "moins" | "less" if bas => Some(true),
            // « C'est trop fort » : baisser ; « trop bas », « pas assez fort » : monter.
            "trop" | "too" if fort => Some(false),
            "trop" | "too" if bas => Some(true),
            "assez" if fort && i > 0 && m[i - 1] == "pas" => Some(true),
            "enough" if i > 1 && m[i - 1] == "loud" && m[..i].iter().any(|x| x == "not" || x == "t") => Some(true),
            _ => None,
        };
        let Some(v) = voulu else { continue };
        // Niée juste avant (« ne monte pas », « don't turn it up ») ; « pas assez fort » ne l'est pas.
        let nie = !matches!(w, "assez" | "enough") && m[i.saturating_sub(3)..i].iter().any(|x| VOLUME_NEGATIONS.contains(&x.as_str()));
        if nie {
            return Some(Volume::Doute);
        }
        if v { monter = true } else { baisser = true }
    }
    match (monter, baisser) {
        (true, false) => Some(Volume::Monter),
        (false, true) => Some(Volume::Baisser),
        (true, true) => Some(Volume::Doute),
        (false, false) => None,
    }
}

/// La décision complète : l'action de l'aiguilleur, corrigée par les règles, et sa
/// confiance. Pour un thème, la règle choisit sombre ou clair : la confiance est celle de
/// la famille « thème » entière (sombre + clair).
pub fn decider(aiguilleur: &impl crate::modele::Classeur, texte: &str) -> (String, f32) {
    let (action, confiance) = decider_seul(aiguilleur, texte);
    // Garde-fou des guillemets : un texte cité ne choisit pas la tâche à lui seul
    // (« search my files for 'tax return 2025' » n'est pas « les impôts », banc local,
    // taches-098). Si le texte cité, lu seul, mène à cette tâche, mais que le reste de la
    // demande ne la soutient presque pas, Pioupiou n'est pas sûr : la confiance devient celle
    // du reste de la demande, et il s'abstient au lieu de se tromper.
    if let Some((sans, citations)) = sans_citations(texte)
        && citations.iter().any(|c| decider_seul(aiguilleur, c).0 == action)
    {
        // Même travail sur un texte ou sur une page (ecrire.comparer / page.comparer) : là, la
        // citation dit seulement « c'est un texte », elle ne choisit pas la tâche à tort.
        let meme_travail = |a: &str| a.split_once('.').map(|x| x.1) == action.split_once('.').map(|x| x.1);
        let reste = aiguilleur.classement(&sans, 8).iter().filter(|(a, _)| meme_travail(a)).fold(0.0, |s, (_, p)| s + p);
        if reste < SOUTIEN_HORS_CITATION {
            return (action, confiance.min(reste));
        }
    }
    (action, confiance)
}

/// Quand c'est le texte cité qui désigne la tâche, le reste de la demande doit lui donner au
/// moins ce poids. Mesuré le 25/11 (banc_aiguilleur, graines 7, 8, 9) : aucune réponse sûre
/// juste perdue sur les 1 000 demandes.
const SOUTIEN_HORS_CITATION: f32 = 0.1;

/// La demande où chaque citation ('…', "…", « … », “…”) est remplacée par « X », et les
/// citations ; `None` s'il n'y en a pas. Une apostrophe collée à un mot (« l'heure »,
/// « tomorrow's ») n'ouvre pas une citation.
pub fn sans_citations(texte: &str) -> Option<(String, Vec<String>)> {
    let c: Vec<char> = texte.chars().collect();
    let (mut sortie, mut citations, mut i) = (String::new(), Vec::new(), 0);
    while i < c.len() {
        let fin = match c[i] {
            '«' => Some('»'),
            '“' => Some('”'),
            '"' => Some('"'),
            '\'' | '‘' if (i == 0 || c[i - 1].is_whitespace() || c[i - 1] == '(') && c.get(i + 1).is_some_and(|x| !x.is_whitespace()) => {
                Some(if c[i] == '‘' { '’' } else { '\'' })
            }
            _ => None,
        };
        let fermante = fin.and_then(|f| (i + 1..c.len()).find(|&j| c[j] == f && (f != '\'' || c.get(j + 1).is_none_or(|x| !x.is_alphanumeric()))));
        match fermante {
            Some(j) if c[i + 1..j].iter().any(|x| x.is_alphanumeric()) => {
                citations.push(c[i + 1..j].iter().collect::<String>().trim().to_string());
                sortie.push(c[i]);
                sortie.push('X');
                sortie.push(c[j]);
                i = j + 1;
            }
            _ => {
                sortie.push(c[i]);
                i += 1;
            }
        }
    }
    (!citations.is_empty()).then_some((sortie, citations))
}

/// La décision sans le garde-fou des guillemets.
fn decider_seul(aiguilleur: &impl crate::modele::Classeur, texte: &str) -> (String, f32) {
    let classement = aiguilleur.classement(texte, 4);
    let Some((premier, confiance)) = classement.first().cloned() else { return (String::new(), 0.0) };
    // « aucune » : le JEPA dit que ce n'est aucune de ses tâches ; personne n'est sûr.
    if premier == "aucune" {
        return (premier, 0.0);
    }
    if premier.starts_with("apparence.") {
        let famille: f32 = classement.iter().filter(|(a, _)| a.starts_with("apparence.")).map(|(_, p)| p).sum();
        return (corriger_theme(&premier, texte).to_string(), famille);
    }
    // Son : l'aiguilleur reconnaît la commande, la règle choisit couper ou remettre d'après
    // les mots (« arrête le haut-parleur » : couper, même si l'aiguilleur hésite avec activer).
    if premier.starts_with("haut_parleur.")
        && let Some(couper) = son_voulu(texte)
    {
        let famille: f32 = classement.iter().filter(|(a, _)| a.starts_with("haut_parleur.")).map(|(_, p)| p).sum();
        return ((if couper { "haut_parleur.couper" } else { "haut_parleur.activer" }).to_string(), famille);
    }
    // Vote prudent (modele.rs) : sûr seulement si les membres les moins sûrs le sont aussi.
    let confiance = aiguilleur.prudence(texte, &premier).map_or(confiance, |p| confiance.min(p));
    (premier, confiance)
}

/// Ce que l'appli fait d'une demande, d'après le classement de l'aiguilleur.
#[derive(Debug, Clone, PartialEq)]
pub enum Suite {
    /// Sûr (confiance ≥ `seuil`) et permis par `executable` : exécuter.
    Executer(String),
    /// Hésitation entre deux commandes de l'appli, ensemble sûres : demander laquelle
    /// (« Agrandir ou réduire le texte ? »), ne jamais choisir à la place de l'utilisateur.
    Demander(String, String),
    /// Ni sûr ni partagé entre deux commandes : pas d'exécution, Pioupiou répond lui-même
    /// (assistant, ou « pas encore possible » pour une tâche non disponible). Il ne passe
    /// jamais la main à un autre modèle (décision du 23/11 : chaque modèle est indépendant).
    Repondre,
}

/// La suite à donner. `commandes` : les actions que l'appli sait exécuter ; `seuil` : 0,8 dans
/// Ricuicui. Mesuré le 23/11 (banc de l'aiguilleur, 10 graines × 1 000 demandes) : au-dessus de
/// 0,8, 99,9 % de justes, et les rares fautes sont entre deux tâches d'écriture (lettre / e-mail),
/// jamais sur une commande. Demander seulement si les deux premières sont des commandes
/// permises, qu'elles font ensemble au moins `seuil` et que la seconde pèse au moins 0,2.
pub fn suite(classement: &[(String, f32)], texte: &str, commandes: &[&str], seuil: f32) -> Suite {
    let commande = |a: &str| commandes.contains(&a) && executable(a, texte);
    match classement {
        [(a, p), ..] if *p >= seuil && commande(a) => Suite::Executer(a.clone()),
        [(a, p), (b, q), ..] if *p < seuil && *q >= 0.2 && p + q >= seuil && commande(a) && commande(b) => Suite::Demander(a.clone(), b.clone()),
        _ => Suite::Repondre,
    }
}

const LANGUES: &[&str] = &["francais", "anglais", "espagnol", "allemand", "italien", "french", "english", "spanish", "german", "italian"];

/// Débuts des verbes des commandes de l'appli (comparés entiers s'ils sont courts).
const VERBES_COMMANDE: &[&str] = &[
    "ouvr", "ferm", "mont", "augment", "baiss", "diminu", "mett", "agrand", "redui", "effac", "supprim", "vide", "coup", "activ", "desactiv", "pass", "quitt", "ajout", "rafraich", "dezoom",
    "copi", "recharg", "actualis", "revien", "reven", "retourn", "commenc", "lanc", "cherch", "zoom", "demarr", "arret", "open", "clos", "turn", "switch", "clear", "delet", "unmut", "enabl", "disabl",
    "reload", "refresh", "start", "rais", "lower", "search", "enter", "eras", "remov", "launch", "mute", "muting", "adding", "wip", "crank", "bascul", "rapetiss", "allum", "eteind", "fouill", "recul", "bookmark", "shrink", "enlarg", "increas", "decreas", "touche", "touching",
];
const VERBES_COURTS: &[&str] = &["met", "mets", "va", "vas", "aller", "vider", "set", "go", "add", "copy", "copying", "make", "making", "play", "put", "setting", "going", "putting"];

/// La commande est-elle dite à la négative (« N'efface pas les cookies », « touche pas à… », « nouvel
/// onglet ? non merci », « hands off my cookies ») ? La phrase est coupée en parties : il faut une partie
/// niée, et aucune partie qui demande `action` pour de bon (« je n'entends rien, monte le son »). Au doute,
/// la commande n'est pas faite. 01/12 : Pioupiou obéissait aux commandes niées (session « matrice de
/// l'encodeur principal » : l'encodeur voit à peine la négation).
pub fn commande_niee(action: &str, texte: &str) -> bool {
    let mut plat: String = texte
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' => 'u',
            'ç' => 'c',
            '’' => '\'',
            _ => c,
        })
        .collect();
    for (de, vers) in [("n't", " not"), ("cannot", "can not"), (" dont ", " do not "), (" et ", " , "), (" mais ", " , "), (" puis ", " , "), (" and ", " , "), (" but ", " , "), (" then ", " , "), (" - ", " , ")] {
        plat = plat.replace(de, vers);
    }
    if let Some(r) = plat.strip_prefix("dont ") {
        plat = format!("do not {r}");
    }
    // Ce dont parle l'action.
    let objet: &[&str] = match action.split('.').next().unwrap_or("") {
        "cookies" => &["cookie"],
        "onglet" => &["onglet", "tab", "tabs", "nouveau", "new"],
        "conversation" => &["conversation", "chat", "discussion", "nouvelle", "autre", "new"],
        "historique" => &["historique", "history"],
        "plein_ecran" => &["plein", "full", "ecran", "screen"],
        "navigation" => &["priv", "incognito"],
        "favoris" => &["favori", "favou", "favor", "bookmark"],
        "zoom" => &["zoom", "agrand", "redui", "dezoom", "page", "texte", "text", "bigger", "smaller", "shrink"],
        "volume" | "haut_parleur" => &["volume", "son", "sound", "bruit", "parleur", "speaker", "mute", "muting", "noise", "louder", "quieter", "fort", "up", "down", "baiss", "mont", "lower", "rais", "allum", "eteint", "off", "on"],
        "page" => &["page", "recharg", "refresh", "reload", "actualis", "back", "revien", "retour", "arriere", "preced", "previous"],
        "apparence" => &["mode", "theme", "sombre", "clair", "dark", "light", "night", "nuit"],
        "minuteur" => &["minut", "timer"],
        "lien" => &["lien", "adresse", "link", "url"],
        _ => &[],
    };
    let verbe = |w: &str| VERBES_COURTS.contains(&w) || VERBES_COMMANDE.iter().any(|v| w.starts_with(v));
    let nomme = |m: &[&str]| m.iter().any(|w| objet.iter().any(|o| if o.len() <= 3 { w == o } else { w.starts_with(o) }));
    // Niée ; demandée en parlant de l'action ; demandée par un verbe seul ; la partie niée parle d'une commande.
    let (mut niee, mut demandee, mut verbe_seul, mut meme) = (false, false, false, false);
    for partie in plat.split([',', ';', ':', '.', '!', '?']) {
        let mut m: Vec<&str> = partie.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect();
        let a = |m: &[&str], v: &[&str]| v.iter().any(|x| m.contains(x));
        let suite = |m: &[&str], s: &str| format!(" {} ", m.join(" ")).contains(&format!(" {s} "));
        if m.is_empty() {
            continue;
        }
        // Un refus seul (« non merci », « no way », « sûrement pas ») porte sur ce qui précède.
        let degre = a(&m, &["assez", "trop", "si", "so", "that", "too", "enough", "mal", "bad"]);
        if m.len() <= 4 && !degre && (a(&m[..1], &["non", "no", "nope", "never", "jamais", "surtout", "pas", "not", "surement", "certainement", "absolument", "certainly", "absolutely", "definitely"]) || suite(&m, "hors de question") || suite(&m, "pas question") || suite(&m, "not now") || suite(&m, "pas maintenant"))
            && !m.iter().any(|w| verbe(w)) && !nomme(&m)
        {
            niee = true;
            demandee = false;
            verbe_seul = false;
            continue;
        }
        // « Non, ferme l'onglet » dit sans virgule.
        if m[0] == "non" && m.len() > 1 && verbe(m[1]) {
            m.remove(0);
        }
        // Ce que la personne constate (« je n'entends rien », « this page does not load ») ne nie pas la commande.
        if let Some(i) = m.iter().position(|w| matches!(*w, "ne" | "n"))
            && i > 0
            && !matches!(m[i - 1], "merci" | "surtout" | "non" | "finalement" | "stp" | "please" | "alors" | "ah" | "oh")
            && let Some(x) = m[i + 1..].iter().find(|w| !matches!(**w, "me" | "m" | "te" | "t" | "se" | "s" | "le" | "la" | "les" | "l" | "lui" | "y" | "en" | "nous" | "vous" | "surtout" | "pas"))
            && !verbe(x)
            && !matches!(*x, "veux" | "veut" | "voudrais" | "voulais" | "veuille" | "souhaite" | "faut" | "faudrait" | "dois" | "doit" | "devrais" | "devrait" | "ai" | "a" | "est" | "suis" | "fais" | "fait" | "faire" | "pense" | "compte" | "demande" | "perds" | "perdez" | "oublie" | "oublies" | "oubliez" | "hesite" | "hesitez" | "peux" | "peut" | "pouvez" | "pourrais" | "pourriez")
        {
            let fin = m[i..].iter().position(|w| matches!(*w, "pas" | "rien" | "plus" | "jamais" | "guere")).map_or(m.len(), |k| i + k + 1);
            m.drain(i..fin);
        } else if let Some(i) = m.iter().position(|w| *w == "not")
            && m.get(i + 1).is_some_and(|x| ["see", "hear", "find", "read", "understand", "load", "work", "show", "respond", "display", "like", "remember", "know", "stand"].iter().any(|y| x.starts_with(y)))
        {
            m.drain(i..i + 2);
        }
        // « Ouvre un onglet sans fermer celui-ci » : seul ce qui suit « sans » est nié.
        if let Some(i) = m.iter().position(|w| matches!(*w, "sans" | "without")) {
            if m[..i].iter().any(|w| verbe(w)) {
                m.truncate(i);
            } else if m.get(i + 1).is_some_and(|w| !verbe(w)) {
                m.drain(i..i + 2);
            }
        }
        // « C'est pas assez fort », « not loud enough » : un constat.
        if let Some(i) = m.iter().position(|w| matches!(*w, "pas" | "not"))
            && !a(&m, &["ne", "n"])
            && !m.iter().any(|w| verbe(w))
            && (m.get(i + 1).is_some_and(|w| matches!(*w, "assez" | "trop" | "si" | "so" | "that" | "too")) || a(&m, &["enough"]))
        {
            m.drain(i..i + 1);
        }
        // « Je n'en ai plus besoin (ferme l'onglet) » : une raison. « Plus besoin de fermer » : un refus.
        if let Some(i) = m.iter().position(|w| *w == "besoin")
            && m[..i].contains(&"plus")
            && !(matches!(m.get(i + 1), Some(&"de" | &"d" | &"que")) && m[i + 1..].iter().any(|w| verbe(w)))
        {
            m.drain(..=i);
            niee = true;
        }
        if a(&m, &["anymore"]) && suite(&m, "not need") || suite(&m, "no longer") || suite(&m, "no more") {
            niee = true;
            continue;
        }
        let commande = m.iter().any(|w| verbe(w));
        // « N'oublie pas d'ajouter… », « tu ne peux pas fermer… ? », « why not… », « ne perds pas cette page ».
        let pourquoi = a(&m, &["pourquoi", "why"]);
        let nier = a(&m, &["ne", "n", "not", "pas", "never", "jamais", "aucun", "aucune"]);
        // « Reste en clair », « keep the speaker off » : ne rien changer (mais « garde cette page en favori » en demande un).
        let favoris = action.starts_with("favoris") && nomme(&m) || action.starts_with("lien") && a(&m, &["presse", "clipboard"]);
        let garder = m.iter().any(|w| ["reste", "garde", "gard", "conserv", "laiss"].iter().any(|g| w.starts_with(g)) || matches!(*w, "stay" | "staying" | "keep" | "keeping" | "leave" | "leaving"));
        // « Oublie le retour en arrière », « skip the refresh », « laisse tomber ».
        let renoncer = action != "conversation.effacer" && (a(&m, &["oublie", "oublies", "oubliez", "forget", "skip", "cancel", "drop", "scrap", "ditch", "annule", "annulez"]) || suite(&m, "laisse tomber") || suite(&m, "never mind") || suite(&m, "changed my mind") || suite(&m, "change d avis"));
        let polie = pourquoi
            || !suite(&m, "ne pas")
                && !suite(&m, "not to")
                && (nier && a(&m, &["oublie", "oublies", "oubliez", "hesite", "hesites", "hesitez", "forget", "hesitate", "fail", "perds", "perdez", "lose", "peur", "shy", "afraid"])
                    || nier && garder && !favoris
                    || ["ca not you", "can not you", "could not you", "would not you", "wo not you"].iter().any(|s| suite(&m, s))
                    || a(&m, &["ne"]) && a(&m, &["peux", "pouvez", "pourrais", "pourriez"]) && a(&m, &["tu", "vous"]));
        let negation = a(&m, &["ne", "n", "pas", "jamais", "aucun", "aucune", "inutile", "evite", "evitez", "eviter", "refuse", "not", "never", "no", "none", "avoid", "without", "sans", "non", "nope", "nul"])
            || garder && !favoris && (commande || nomme(&m))
            || renoncer && (commande || nomme(&m))
            || suite(&m, "plus besoin")
            || m.iter().any(|w| w.starts_with("interdi") || w.starts_with("forbid") || w.starts_with("abstien") || w.starts_with("abstenir"))
            || ["hands off", "hors de question", "rather you", "stop before", "refrain from", "ca not", "instead of"].iter().any(|s| suite(&m, s));
        if negation && !polie {
            niee = true;
            meme |= commande || nomme(&m);
        } else if commande || niee && nomme(&m) {
            // Une partie niée qui parle d'une commande : il faut que celle-ci parle bien de l'action demandée.
            let pronom = m.iter().position(|w| verbe(w)).is_some_and(|v| a(&m[v + 1..], &["le", "la", "les", "it", "them"]) && (m.len() == v + 2 || m.len() == v + 3 && a(&m[v + 2..], &["up", "down", "tous", "toutes", "all"])));
            demandee |= objet.is_empty() || pronom || nomme(&m);
            verbe_seul = true;
        }
    }
    niee && !demandee && !(verbe_seul && !meme)
}

/// L'appli peut-elle exécuter cette commande sans risque ? Un thème doit être nommé
/// (« mets Lucas dans les prospects » n'est pas « mets le thème sombre ») ; « aller sur un
/// site » ne vaut pas quand une langue est citée (« I want gov.uk in French » = traduire).
pub fn executable(action: &str, texte: &str) -> bool {
    // Jamais une commande de l'appli dite à la négative. Seulement elles : ailleurs, « sans le supprimer »
    // ou « que je n'ouvre jamais » précisent la demande (17 demandes voulues sur 9 016 étaient touchées).
    let commande = crate::assistant::appels::COMMANDES_APPLI.contains(&action) || action == "conversation.effacer";
    if commande && commande_niee(action, texte) {
        return false;
    }
    let m = mots(texte);
    let contient = |liste: &[&str]| m.iter().any(|w| liste.iter().any(|l| w.starts_with(l)));
    let mot_exact = |liste: &[&str]| m.iter().any(|w| liste.contains(&w.as_str()));
    match action {
        a if a.starts_with("apparence.") => theme_voulu(texte).is_some(),
        // Jamais l'inverse des mots de la demande.
        "haut_parleur.couper" => son_voulu(texte) != Some(false),
        "haut_parleur.activer" => son_voulu(texte) != Some(true),
        "volume.monter" => matches!(volume_voulu(texte), None | Some(Volume::Monter)),
        "volume.baisser" => matches!(volume_voulu(texte), None | Some(Volume::Baisser)),
        // « Résume / analyse / traduis le site X » n'est pas « va sur X ».
        "site.aller" => !contient(LANGUES) && !contient(AUTRES_ACTIONS_PAGE) && !mot_exact(AUTRES_ACTIONS_MOTS),
        // Comme dans Ricuicui : il faut un « % », une opération, une durée.
        "pourcentage" => texte.contains('%') || contient(&["pourcent", "percent"]),
        // « 12 fois 7 » compte comme « 12 × 7 ».
        "calcul" => texte.chars().filter(|c| c.is_ascii_digit()).count() >= 2 && crate::calcul::en_signes(texte).contains(['+', '-', '×', '*', '/', '÷', 'x']),
        // Une durée : un chiffre, ou un mot de durée entier (pas « minuteur » ni « Minecraft »).
        "minuteur" => texte.chars().any(|c| c.is_ascii_digit()) || mot_exact(DUREES),
        // « Ouvre github.com dans un nouvel onglet » : un onglet vide perdrait le site (02/12).
        "onglet.nouveau" => !texte.split_whitespace().any(|w| {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric());
            w.rsplit_once('.').is_some_and(|(nom, tld)| !nom.is_empty() && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()))
        }),
        _ => true,
    }
}

/// Débuts de mots d'une autre action sur une page : la demande ne veut pas seulement ouvrir le site.
const AUTRES_ACTIONS_PAGE: &[&str] = &[
    "resum", "summar", "analy", "audit", "tradu", "transl", "expliq", "explain", "verifi", "check", "trust", "fiab", "cookie",
    "traqueur", "tracker", "imprim", "print",
];

/// Mots courts, comparés entiers (« qui » ne doit pas exclure quizlet.com).
const AUTRES_ACTIONS_MOTS: &[&str] = &["qui", "who", "lien", "liens", "link", "links"];

/// Mots de durée d'un minuteur, comparés entiers.
const DUREES: &[&str] = &[
    "minute", "minutes", "min", "mn", "heure", "heures", "h", "hour", "hours", "seconde", "secondes", "sec", "second", "seconds", "quart",
    "demi", "half",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commandes_niees() {
        for (a, t) in [
            ("cookies.effacer", "N'efface pas les cookies"), ("cookies.effacer", "efface pas les cookies"), ("cookies.effacer", "Inutile d'effacer les cookies"), ("cookies.effacer", "don't clear the cookies"),
            ("cookies.effacer", "N'efface aucun cookie"), ("cookies.effacer", "N'efface pas les cookies, ferme l'onglet"), ("cookies.effacer", "ferme l'onglet et n'efface pas les cookies"), ("onglet.fermer", "ne ferme pas la page, monte le son"), ("onglet.fermer", "Ne ferme pas cet onglet, baisse le son"),
            ("onglet.fermer", "ne ferme pas cet onglet"), ("onglet.fermer", "ferme pas l'onglet"), ("onglet.fermer", "faut pas fermer cet onglet"), ("onglet.fermer", "I don't want you to close this tab"),
            ("onglet.fermer", "you mustn't close this tab"), ("conversation.effacer", "never delete my history"), ("haut_parleur.couper", "Don't mute the speaker"), ("favoris.ajouter", "It is not worth adding this page to favourites"),
            ("apparence.sombre", "Pas de mode sombre, merci"), ("plein_ecran", "Ne te mets pas en plein écran"), ("site.aller", "n'ouvre pas lemonde.fr"), ("minuteur", "ne lance pas de minuteur de 10 minutes"), ("cookies.effacer", "touche pas à mes cookies"), ("cookies.effacer", "hands off my cookies"), ("onglet.nouveau", "nouvel onglet ? non merci"), ("page.recharger", "skip the refresh"),
            ("page.precedente", "oublie le retour en arrière"), ("haut_parleur.couper", "keep the speaker on, no muting"), ("lien.copier", "copier le lien ? sûrement pas"), ("apparence.claire", "reste en sombre, ne bascule pas en clair"),
        ] {
            assert!(commande_niee(a, t) && !executable(a, t), "{t}");
        }
        for (a, t) in [
            ("cookies.effacer", "efface les cookies"), ("cookies.effacer", "Je ne veux plus de ces cookies, efface les cookies"), ("cookies.effacer", "je n'en veux plus, efface-les"), ("onglet.fermer", "Ne garde pas cet onglet, ferme cet onglet"),
            ("onglet.fermer", "Tu ne peux pas fermer cet onglet ?"), ("onglet.fermer", "Can't you close this tab?"), ("favoris.ajouter", "N'oublie pas d'ajouter cette page aux favoris"), ("page.recharger", "La page ne s'affiche pas, recharge la page"),
            ("zoom.agrandir", "Je ne vois rien, agrandis la page"), ("volume.monter", "I can't hear well, turn up the volume"), ("plein_ecran", "Pas mal, maintenant passe en plein écran"), ("onglet.nouveau", "ouvre un nouvel onglet"),
            ("navigation.privee", "Why not switch to private browsing?"), ("volume.baisser", "N'hésite pas à baisser le volume"), ("navigation.privee", "je ne veux pas que ça se voie, fenêtre privée"), ("cookies.effacer", "Je ne veux plus de cookies, supprime-les tous."),
            ("lien.copier", "Garde le lien de la page dans le presse-papiers."), ("conversation.effacer", "Oublie notre discussion sur les vacances."), ("onglet.fermer", "don't leave this tab open"), ("favoris.ajouter", "keep this page in my bookmarks"), ("onglet.nouveau", "garde cet onglet et ouvre-en un nouveau"),
        ] {
            assert!(!commande_niee(a, t), "{t}");
        }
    }

    #[test]
    fn volume() {
        use Volume::*;
        for (t, v) in [
            ("t pe mettre le volume un peu + fort ", Monter), ("mets le son +fort", Monter), ("Tu peux mettre le volume un peu plus fort ?", Monter),
            ("Tu peux mettre le volume un peu plus genre, fort genre, ?", Monter), ("monte le son", Monter), ("Could you make the volume a bit louder?", Monter),
            ("turn the volume up", Monter), ("le son est trop bas", Monter), ("c'est pas assez fort", Monter), ("it's not loud enough", Monter),
            ("mets le volume un peu - fort", Baisser), ("un peu moins fort stp", Baisser), ("baisse le volume", Baisser), ("c'est trop fort", Baisser),
            ("make it a bit quieter", Baisser), ("turn it down", Baisser), ("it's too loud", Baisser), ("plus bas le son", Baisser),
            ("ne monte pas le son", Doute), ("don't turn it up", Doute), ("monte le son, non, baisse-le", Doute),
        ] {
            assert_eq!(volume_voulu(t), Some(v), "{t}");
            assert_eq!(executable("volume.monter", t), v == Monter, "{t}");
            assert_eq!(executable("volume.baisser", t), v == Baisser, "{t}");
        }
        assert_eq!(volume_voulu("règle le volume"), None);
        assert!(executable("volume.monter", "du son !"));
    }

    #[test]
    fn son() {
        for (t, couper) in [
            ("Arrête le haut-parleur.", true), ("arrete le haut parleur", true), ("Coupe le son", true), ("Mets en sourdine", true),
            ("Stop the speaker.", true), ("Turn off the speaker", true), ("Mute", true), ("Démarre les haut-parleurs.", false),
            ("Remets le son stp", false), ("Turn on the speaker", false), ("Unmute", false), ("Start the speakers.", false),
        ] {
            assert_eq!(son_voulu(t), Some(couper), "{t}");
        }
        assert_eq!(son_voulu("on coupe le son ?"), None, "deux côtés : la règle ne tranche pas");
        assert_eq!(son_voulu("Parle à voix haute"), None);
        assert!(!executable("haut_parleur.activer", "coupe le son"));
        assert!(executable("haut_parleur.activer", "Parle à voix haute"));
        assert!(executable("heure", "stop"), "les autres actions passent");
    }

    #[test]
    fn suite_executer_demander_ou_ia() {
        let c = |v: &[(&str, f32)]| v.iter().map(|(a, p)| (a.to_string(), *p)).collect::<Vec<_>>();
        let cmd = &["zoom.agrandir", "zoom.reduire", "heure", "minuteur"];
        assert_eq!(suite(&c(&[("heure", 0.95)]), "quelle heure est-il", cmd, 0.8), Suite::Executer("heure".into()));
        assert_eq!(suite(&c(&[("zoom.agrandir", 0.5), ("zoom.reduire", 0.45)]), "change la taille du texte", cmd, 0.8), Suite::Demander("zoom.agrandir".into(), "zoom.reduire".into()));
        assert_eq!(suite(&c(&[("zoom.agrandir", 0.5), ("ecrire.lettre", 0.45)]), "make the letters bigger", cmd, 0.8), Suite::Repondre, "la seconde n'est pas une commande");
        assert_eq!(suite(&c(&[("heure", 0.5), ("minuteur", 0.2)]), "dans 10 minutes", cmd, 0.8), Suite::Repondre, "trop incertain");
        assert_eq!(suite(&c(&[("minuteur", 0.9)]), "lance un minuteur", cmd, 0.8), Suite::Repondre, "minuteur sans durée : pas exécutable");
    }

    #[test]
    fn themes() {
        for (t, sombre) in [
            ("Turn off dark mode.", false),
            ("Enable night mode please", true),
            ("passe en mode sombre", true),
            ("passe en mode jour", false),
            ("Désactive le mode clair.", true),
            ("Enlève le mode sombre.", false),
            ("Repasse l'appli en clair merci", false),
            ("J'ai mal aux yeux, mets le fond noir.", true),
            ("Passe du mode sombre au mode clair", false),
            ("Switch off light mode.", true),
        ] {
            assert_eq!(theme_voulu(t), Some(sombre), "{t}");
        }
        assert_eq!(theme_voulu("Bascule le thème"), None);
        assert_eq!(corriger_theme("apparence.sombre", "turn off dark mode"), "apparence.claire");
        assert_eq!(corriger_theme("heure", "turn off dark mode"), "heure");
        assert!(!executable("apparence.sombre", "Mets Lucas Fontaine dans les prospects à suivre"));
        assert!(executable("apparence.sombre", "Mets le thème sombre"));
        assert!(!executable("site.aller", "I want gov.uk in French"));
        assert!(executable("site.aller", "Open gov.uk"));
        assert!(!executable("site.aller", "Summarize the website amazon.co.uk thanks"));
        assert!(!executable("pourcentage", "Make a €2,163 quote for Noah Evans"));
        assert!(executable("pourcentage", "Combien font 20 % de 350 € ?"));
    }
}

// Tests proposés par jojo (jojo/donnees/brouillons_tests/pioupiou-jepa-src-regles.rs--tests_regles.rs).
#[cfg(test)]
mod tests_citations {
    use super::*;

    #[test]
    fn citations_reperees() {
        let (sans, c) = sans_citations("you search my files for 'tax return 2025'").unwrap();
        assert_eq!((sans.as_str(), c), ("you search my files for 'X'", vec!["tax return 2025".to_string()]));
        let (sans, c) = sans_citations("Compare « le chat dort » et \"the dog runs\"").unwrap();
        assert_eq!((sans.as_str(), c.len()), ("Compare «X» et \"X\"", 2));
        assert_eq!(sans_citations("Write it in a note called 'don't forget'").unwrap().1, vec!["don't forget".to_string()]);
        // Des apostrophes, pas des citations.
        assert_eq!(sans_citations("Quelle est l'heure d'aujourd'hui ?"), None);
        assert_eq!(sans_citations("What's tomorrow's weather?"), None);
        assert_eq!(sans_citations("Rien à citer : «  »"), None);
    }
}

#[cfg(test)]
mod tests_jojo {
    use super::*;

    #[test]
    fn accents_et_ponctuation() {
        assert_eq!(theme_voulu("PASSE EN MODE FONCÉ !!!"), Some(true));
        assert_eq!(theme_voulu("Thème: clair."), Some(false));
        assert_eq!(theme_voulu("mode-nuit"), Some(true));
        assert_eq!(theme_voulu(""), None);
        assert_eq!(theme_voulu("change le thème de l'appli"), None);
    }

    #[test]
    fn negations_courantes() {
        for (t, sombre) in [
            ("désactiver le mode sombre", false),
            ("quitte le mode nuit", false),
            ("arrête le thème clair", true),
            ("sors du mode sombre", false),
            ("disable dark mode", false),
            ("remove the light theme", true),
            ("exit night mode", false),
        ] {
            assert_eq!(theme_voulu(t), Some(sombre), "{t}");
        }
    }

    #[test]
    fn deux_themes_le_dernier_gagne() {
        assert_eq!(theme_voulu("du clair au sombre"), Some(true));
        assert_eq!(theme_voulu("switch from dark to light"), Some(false));
        assert_eq!(theme_voulu("enlève le sombre, mets le clair"), Some(false), "négation ignorée quand deux thèmes sont nommés");
    }

    #[test]
    fn corriger_seulement_les_themes() {
        assert_eq!(corriger_theme("apparence.claire", "mode nuit"), "apparence.sombre");
        assert_eq!(corriger_theme("apparence.sombre", "bascule le thème"), "apparence.sombre", "rien de nommé : on garde l'aiguilleur");
        assert_eq!(corriger_theme("minuteur", "mode nuit"), "minuteur");
    }

    #[test]
    fn executable_calcul_pourcentage_minuteur() {
        assert!(executable("calcul", "12 + 30"));
        assert!(executable("calcul", "combien font 7 × 8"));
        assert!(executable("calcul", "combien font 12 fois 7"));
        assert!(!executable("calcul", "calcule ça"), "pas de nombres");
        assert!(!executable("calcul", "12 30"), "pas d'opération");
        assert!(executable("pourcentage", "15 percent of 80"));
        assert!(executable("minuteur", "minuteur 10 minutes"));
        assert!(executable("minuteur", "set a timer for half an hour"));
        assert!(executable("heure", "quelle heure est-il"), "les autres actions passent");
    }

    #[test]
    fn site_aller() {
        assert!(executable("site.aller", "va sur lemonde.fr"));
        assert!(!executable("site.aller", "traduis wikipedia.org en anglais"));
        assert!(!executable("site.aller", "explique-moi le site impots.gouv.fr"));
        assert!(!executable("site.aller", "check the links on bbc.co.uk"));
    }

    // ——— Bugs trouvés par jojo (22/11), corrigés ———

    /// « plus » et « sans » sont pris pour des négations : la règle fait l'inverse de la demande.
    #[test]
    fn mots_negatifs_hors_negation() {
        assert_eq!(theme_voulu("mets le mode sombre, c'est plus reposant"), Some(true));
        assert_eq!(theme_voulu("passe en mode sombre sans attendre"), Some(true));
        assert_eq!(theme_voulu("le thème clair, j'aime plus"), Some(false));
        assert_eq!(theme_voulu("Stop! Switch to dark mode"), Some(true));
    }

    /// « qui » est un préfixe : tout site qui commence par « qui… » n'est plus « aller sur ».
    #[test]
    fn prefixe_qui_trop_large() {
        assert!(executable("site.aller", "va sur quizlet.com"));
        assert!(executable("site.aller", "open quillbot.com"));
    }

    /// « min » est un préfixe : « mince » ou « Minecraft » suffisent pour un minuteur.
    #[test]
    fn prefixe_min_trop_large() {
        assert!(!executable("minuteur", "lance un minuteur pour Minecraft"));
        assert!(!executable("minuteur", "lance un minuteur"), "le mot « minuteur » lui-même passe pour une durée");
    }
}

/// La consigne seule (avant « : », « ? » suivi d'un texte, ou le premier retour à la ligne) :
/// ce que l'aiguilleur lit pour choisir la tâche ; le texte qui suit est laissé à l'outil.
/// Sans coupure, ou si la consigne a moins de 3 lettres, toute la demande.
pub fn consigne(demande: &str) -> &str {
    let coupe = [demande.find(':'), demande.find("? ").map(|i| i + 1), demande.find('\n')].into_iter().flatten().min();
    // On ne coupe que devant un vrai texte (15 mots ou plus) : « Quelle heure est-il ? Et
    // rappelle-moi… » reste une seule demande, à plusieurs actions.
    coupe
        .filter(|&i| demande[i..].split_whitespace().count() >= 15)
        .map(|i| &demande[..i])
        .filter(|c| c.chars().filter(|x| x.is_alphabetic()).count() >= 3)
        .unwrap_or(demande)
}
