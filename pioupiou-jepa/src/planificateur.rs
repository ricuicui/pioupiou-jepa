// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le planificateur de Pioupiou JEPA (v1.6) : une demande qui contient plusieurs actions
//! (« résume cette page et traduis le résumé en anglais », « va sur lemonde.fr puis résume
//! la page ») est découpée en une suite d'étapes que Ricuicui sait exécuter, dans l'ordre,
//! chacune nourrie au besoin par la sortie de la précédente.
//!
//! Pioupiou ne donne jamais un plan faux comme sûr : chaque étape doit être reconnue par
//! l'aiguilleur au-dessus de `CONFIANCE`, être une action que Ricuicui exécute, et recevoir
//! ce qu'il lui faut (un texte, une page). Sinon il propose les plans possibles, ou il refuse
//! en disant pourquoi. Une demande à une seule action n'est pas touchée (`Plan::Une`).
//!
//! Les coupures se font aux liaisons (« puis », « ensuite », « then », « et », « and », la
//! virgule, la fin de phrase), seulement devant un verbe d'action (liste écrite à la main).

use crate::assistant::CONFIANCE;
use crate::modele::Classeur;
use crate::regles::{decider, executable};

/// Ce qu'une étape prend ou rend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    /// Rien (une commande de l'appli : thème, volume, minuteur…).
    Rien,
    /// Un texte (un résumé, une traduction, un résultat de calcul, une réponse du web).
    Texte,
    /// Une page web (celle qu'on vient d'ouvrir, ou la page ouverte).
    Page,
}

/// D'où une étape tient ce qu'elle travaille.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Elle n'a besoin de rien (ou seulement de ses propres mots).
    Aucune,
    /// La sortie de l'étape précédente.
    Precedente,
    /// Le texte cité dans la demande (après « : » ou entre guillemets).
    TexteCite,
    /// La page ouverte dans Ricuicui.
    PageOuverte,
}

/// Une étape du plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Etape {
    /// L'action reconnue, sous son nom d'exécution (`page.resumer`, `ecrire.traduire`…).
    pub action: String,
    /// Le morceau de la demande qui la dit (« traduis le résumé en anglais »).
    pub morceau: String,
    pub source: Source,
    pub confiance: f32,
}

/// Pourquoi Pioupiou refuse un plan.
#[derive(Clone, Debug, PartialEq)]
pub enum Refus {
    /// Une étape est reconnue, mais Ricuicui ne sait pas encore la faire (appeler, la météo…).
    Indisponible { morceau: String, action: String },
    /// Une étape n'est pas reconnue sûrement.
    PasSur { morceau: String },
    /// Une étape a besoin d'un texte ou d'une page que rien ne lui donne (« mets le mode sombre
    /// puis traduis-le »).
    RienAPasser { morceau: String },
    /// Traduire vers une autre langue que le français ou l'anglais.
    Langue { morceau: String },
}

/// Ce que le planificateur décide.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Une seule action : la demande suit le chemin habituel (`Assistant::repondre`, commandes).
    Une,
    /// Plusieurs étapes, toutes sûres : à exécuter dans l'ordre.
    Suite(Vec<Etape>),
    /// Pioupiou hésite sur une étape : les plans possibles, à faire choisir.
    Choisir(Vec<Vec<Etape>>),
    /// Plusieurs actions, mais Pioupiou ne sait pas les faire toutes : il le dit.
    Refus(Refus),
}

/// Ce qu'une action exécutée par Ricuicui ou par Pioupiou prend et rend. `None` : pas encore
/// exécutée (appeler, la météo, les mails, la maison…), le plan est refusé.
pub fn capacite(action: &str) -> Option<(Genre, Genre)> {
    use Genre::*;
    Some(match action {
        // Les commandes de l'appli (ricuicui/src/commandes.rs).
        "apparence.sombre" | "apparence.claire" | "plein_ecran" | "haut_parleur.activer" | "haut_parleur.couper" | "minuteur" | "conversation.nouvelle"
        | "onglet.nouveau" | "onglet.fermer" | "page.precedente" | "page.suivante" | "navigation.privee" | "zoom.agrandir" | "zoom.reduire"
        | "volume.monter" | "volume.baisser" | "cookies.effacer" | "historique.chercher"
        // Lot 1 (03/12) : commandes qui passent par le JEPA action.
        | "ecran.capturer" | "telechargements.ouvrir" => (Rien, Rien),
        "page.recharger" | "lien.copier" | "favoris.ajouter" | "page.imprimer" | "page.chercher" | "page.lire"
        | "page.traduire" => (Page, Rien),
        // Lot 2 (03/12).
        "onglet.rouvrir" | "onglet.suivant" | "onglet.precedent" | "favoris.ouvrir" | "historique.effacer" | "fenetre.nouvelle" | "fenetre.reduire"
        | "plein_ecran.quitter" | "zoom.normal" | "parametres.ouvrir" | "ecran.verrouiller" | "conversation.effacer" | "reponse.copier" | "reponse.relire"
        | "conversation.exporter" | "modele.changer" | "alarme" | "chronometre" | "minuteur.arreter" | "rappel" | "luminosite.monter" | "luminosite.baisser"
        | "wifi.activer" | "wifi.couper" | "bluetooth.activer" | "bluetooth.couper" | "ne_pas_deranger" | "application.ouvrir" => (Rien, Rien),
        "page.haut" | "page.bas" | "page.lecture" | "page.pdf" => (Page, Rien),
        "batterie" | "disque.espace" | "conversion.monnaies" | "conversion.fuseaux" => (Rien, Texte),
        "site.aller" => (Rien, Page),
        // Les réponses calculées sur place.
        "heure" | "date" | "calcul" | "pourcentage" | "conversion.unites" => (Rien, Texte),
        // La recherche sur le web, résumée par Pioupiou (chercher_et_resumer).
        "recherche.web" => (Rien, Texte),
        // Les outils sur la page (page_outils.rs).
        "page.resumer" | "page.liens" | "page.vie_privee" | "site.qui" | "page.verifier" | "page.analyser" | "page.expliquer" | "entreprise.decrire" => (Page, Texte),
        // Le travail sur un texte (assistant.rs, sur_texte.rs, outils.rs).
        "ecrire.resumer" | "ecrire.traduire" | "ecrire.corriger" | "ecrire.compter_mots" | "extraire.dates" | "extraire.montants" | "extraire.numeros" => (Texte, Texte),
        // Un e-mail écrit par Pioupiou : un brouillon, que l'utilisateur envoie lui-même.
        "ecrire.email" => (Texte, Texte),
        _ => return None,
    })
}

/// Ce que le planificateur peut enchaîner : `capacite`, sans les commandes lues par le JEPA action
/// (lot 1, 03/12). Celles-là ne viennent jamais d'un plan de l'aiguilleur : seule la lecture du JEPA
/// action les donne (la famille `page.traduire` de l'aiguilleur traduisait un texte en allemand).
fn capacite_plan(action: &str) -> Option<(Genre, Genre)> {
    if crate::jepa_action::COMMANDES_LUES.contains(&action) { None } else { capacite(action) }
}

/// Les liaisons de plusieurs mots d'abord (« et puis » avant « et »).
const LIAISONS_FORTES: &[&[&str]] = &[
    &["et", "puis"], &["et", "ensuite"], &["et", "après"], &["et", "apres"], &["et", "enfin"], &["après", "ça"], &["après", "cela"], &["apres", "ca"],
    &["puis"], &["ensuite"], &["enfin"], &["and", "then"], &["and", "after", "that"], &["after", "that"], &["and", "finally"], &["then"], &["afterwards"],
    &["finally"],
];
/// Les liaisons d'un mot.
const LIAISONS_FAIBLES: &[&[&str]] = &[&["et"], &["and"]];

/// Débuts de verbes d'action : on ne coupe que devant l'un d'eux.
const VERBES: &[&str] = &[
    "tradui", "résum", "resum", "envoi", "écri", "ecri", "rédig", "redig", "cherch", "trouv", "ouvr", "va", "vas", "mets", "met", "passe", "agrandi",
    "rédui", "redui", "zoom", "monte", "baisse", "lance", "démarre", "demarre", "coupe", "active", "désactive", "desactive", "ferme", "recharge",
    "ajoute", "copie", "efface", "calcul", "convert", "compte", "relève", "releve", "analyse", "dis-moi", "dis", "vérifie", "verifie", "explique",
    "appelle", "téléphone", "telephone", "imprime", "partage", "prends", "réserve", "reserve", "commande", "éteins", "eteins", "allume", "publie",
    "poste", "signe", "fusionne", "compresse", "lis", "corrige", "améliore", "ameliore", "reformule", "retourne", "reviens", "affiche", "montre",
    "donne", "fais", "transfère", "transfere", "réponds", "reponds", "rappelle", "note", "enregistre", "achète", "achete", "bloque", "mail",
    "translate", "summar", "send", "email", "e-mail", "write", "draft", "search", "find", "look", "open", "go", "switch", "turn", "make", "start",
    "set", "mute", "unmute", "close", "reload", "refresh", "add", "bookmark", "copy", "clear", "calculate", "convert", "count", "extract",
    "analy", "tell", "check", "explain", "call", "print", "share", "take", "book", "order", "lock", "post", "sign", "merge", "read", "text",
    "reply", "fix", "improve", "show", "give", "zoom", "lower", "raise",
    // Garder, ranger, dézoomer, rappeler (« garde le résumé dans mes notes », « remind me… »).
    "garde", "range", "dézoom", "dezoom", "keep", "save", "remind",
];

/// Mots d'ouverture d'un morceau, retirés avant l'aiguilleur.
const OUVERTURES: &[&str] = &["tout d'abord", "d'abord", "first,", "first", "ensuite", "puis", "enfin", "then", "and", "et", "please", "stp", "svp"];

/// Un mot de la consigne : sa place (octets) et sa forme en minuscules, sans ponctuation.
#[derive(Debug)]
struct Mot {
    debut: usize,
    fin: usize,
    bas: String,
    /// Suivi d'une virgule, d'un point-virgule ou d'un point de fin de phrase.
    virgule: bool,
    point: bool,
}

fn mots(texte: &str) -> Vec<Mot> {
    let mut v = Vec::new();
    let mut debut = None;
    for (i, c) in texte.char_indices().chain(std::iter::once((texte.len(), ' '))) {
        if c.is_whitespace() {
            if let Some(d) = debut.take() {
                let brut = &texte[d..i];
                let virgule = brut.ends_with(',') || brut.ends_with(';');
                // Un point de fin de phrase, pas celui d'une adresse (« lemonde.fr »).
                let bas = brut.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-').to_lowercase();
                // Pas l'abréviation « M. », « Mme. », « Dr. », « etc. ».
                let abrev = bas.chars().count() <= 2 && brut.ends_with('.') || ["mme", "mlle", "dr", "st", "etc", "ex"].contains(&bas.as_str());
                let point = (brut.ends_with('.') && !abrev) || brut.ends_with('!') || brut.ends_with('?');
                if !bas.is_empty() {
                    v.push(Mot { debut: d, fin: i, bas, virgule, point });
                } else if let Some(p) = v.last_mut() {
                    // « , » ou « ; » isolé ; « € » ou « % » restent dans le morceau.
                    p.virgule |= brut.contains([',', ';']);
                    p.point |= brut.contains(['!', '?']);
                    p.fin = i;
                }
            }
        } else if debut.is_none() {
            debut = Some(i);
        }
    }
    v
}

/// La consigne et le texte cité (après « : », ou entre « » / " ").
pub fn separer_cite(demande: &str) -> (&str, Option<&str>) {
    if let Some((avant, apres)) = demande.split_once(':')
        && avant.split_whitespace().count() <= 25
        && apres.split_whitespace().count() >= 2
        // « 10:30 », « https:// » ne sont pas une citation.
        && !apres.starts_with("//")
        && !avant.ends_with(|c: char| c.is_ascii_digit())
    {
        return (avant, Some(apres.trim()));
    }
    for (o, f) in [('«', '»'), ('"', '"'), ('“', '”')] {
        if let Some(d) = demande.find(o)
            && let Some(fin) = demande[d + o.len_utf8()..].find(f)
        {
            let cite = &demande[d + o.len_utf8()..d + o.len_utf8() + fin];
            if cite.split_whitespace().count() >= 2 {
                return (&demande[..d], Some(cite.trim()));
            }
        }
    }
    (demande, None)
}

/// Une coupure possible entre deux morceaux : le dernier mot du morceau de gauche, le premier
/// mot de celui de droite (après la liaison).
#[derive(Clone, Copy, Debug)]
struct Coupure {
    gauche: usize,
    droite: usize,
}

fn coupures(m: &[Mot]) -> Vec<Coupure> {
    let mut v = Vec::new();
    let mut i = 1;
    while i < m.len() {
        let liaison = |liste: &[&[&str]]| liste.iter().find(|l| m[i..].len() > l.len() && l.iter().zip(&m[i..]).all(|(a, b)| *a == b.bas)).map(|l| l.len());
        if let Some(n) = liaison(LIAISONS_FORTES) {
            v.push(Coupure { gauche: i - 1, droite: i + n });
            i += n;
            continue;
        }
        if m[i - 1].point {
            v.push(Coupure { gauche: i - 1, droite: i });
        } else if let Some(n) = liaison(LIAISONS_FAIBLES) {
            v.push(Coupure { gauche: i - 1, droite: i + n });
            i += n;
            continue;
        } else if m[i - 1].virgule {
            v.push(Coupure { gauche: i - 1, droite: i });
        }
        i += 1;
    }
    v
}

fn est_verbe(mot: &str) -> bool {
    let premier = mot.split(['-', '\'']).next().unwrap_or(mot);
    let verbe = |m: &str, p: &str| VERBES.iter().any(|v| if v.len() <= 3 { p == *v } else { m.starts_with(v) });
    // « …, zooming in and going back one page » : le gérondif d'un verbe d'action.
    let gerondif = premier.len() > 5 && premier.ends_with("ing") && {
        let base = &premier[..premier.len() - 3];
        verbe(base, base) || verbe(&format!("{base}e"), &format!("{base}e"))
    };
    verbe(mot, premier) || gerondif
}

/// Le morceau, sans ses mots d'ouverture (« puis », « d'abord », « please »).
fn nettoyer(morceau: &str) -> String {
    let mut s = morceau.trim().trim_matches(|c: char| ",;.".contains(c)).trim().to_string();
    loop {
        let bas = s.to_lowercase();
        let Some(o) = OUVERTURES.iter().find(|o| bas.starts_with(*o) && bas[o.len()..].starts_with([' ', ','])) else { break };
        s = s[o.len()..].trim_start_matches([' ', ',']).to_string();
    }
    s
}

/// Les mots qui disent « ceci d'abord » au milieu de la demande (« …, mais avant tout passe en
/// mode clair », « and before all that, turn the sound back on ») : ce qui suit se fait avant
/// ce qui précède.
const D_ABORD: &[&str] = &[
    "mais avant tout ", "avant tout ça ", "avant tout ca ", "avant tout ", "mais d'abord ", "mais commence par ", "commence par ", "but first of all ",
    "first of all ", "but first ", "and before all that ", "before all that ", "but start by ", "start by ",
];

/// « après avoir X, Y », « Y après avoir X », « avant de X, Y », « Y avant de X » (et en
/// anglais « after / before / once you have… ») : (marqueur, la partie qu'il introduit vient-elle d'abord ?).
const MARQUEURS: &[(&str, bool)] = &[
    ("après avoir ", true), ("apres avoir ", true), ("après l'avoir ", true), ("une fois que tu as ", true), ("une fois que vous avez ", true),
    ("avant de ", false), ("avant d'", false), ("once you have ", true), ("once you've ", true), ("after ", true), ("before ", false),
];

/// Les liaisons qui ouvrent l'étape suivante (« puis », « then », « afterwards »).
const SUITES: &[&str] = &["puis", "ensuite", "enfin", "then", "afterwards", "finally"];

/// La place du marqueur `mq` dans `bas`, en début de mot ; pas « after that » (une liaison).
/// Un marqueur qui finit par une espace est aussi trouvé suivi d'une virgule (« and before all
/// that, turn… ») : sans cela, le mot d'ordre passait inaperçu et le plan gardait l'ordre de la
/// phrase (plan faux, signalé par la session aiguilleur le 27/11). La virgule et l'espace font
/// un octet chacune : `p + mq.len()` reste le début de ce qui suit.
fn trouver_marqueur(bas: &str, mq: &str) -> Option<usize> {
    let cherche = if mq.ends_with(' ') { mq.trim_end() } else { mq };
    let mut depuis = 0;
    while let Some(i) = bas[depuis..].find(cherche) {
        let p = depuis + i;
        let fin = p + cherche.len();
        let bien_fini = cherche.len() == mq.len() || bas[fin..].starts_with([' ', ',']);
        let debut_de_mot = p == 0 || bas[..p].ends_with([' ', ',', ';', '(']);
        let liaison = bien_fini && ["that", "ça", "ca", "cela", "all that"].iter().any(|l| bas[p + mq.len()..].trim_start().starts_with(l));
        if bien_fini && debut_de_mot && !liaison {
            return Some(p);
        }
        depuis = fin;
    }
    None
}

/// La première liaison de suite (« , puis », « ; afterwards ») après `depuis` : sa place (la virgule
/// ou le point-virgule qui la précède).
fn suite_apres(bas: &str, depuis: usize) -> Option<usize> {
    let mut i = depuis;
    while let Some(k) = bas[i..].find([',', ';']) {
        let p = i + k;
        let apres = bas[p + 1..].trim_start();
        if SUITES.iter().any(|s| apres.starts_with(s) && apres[s.len()..].starts_with([' ', ','])) {
            return Some(p);
        }
        i = p + 1;
    }
    None
}

/// Les morceaux de la consigne dans l'ordre où les faire : d'abord les mots qui disent l'ordre
/// (« mais d'abord », « après avoir », « avant de », « before »), puis les coupures ordinaires de
/// chaque partie. `None` s'il n'y a aucun mot d'ordre (le découpage habituel s'applique).
fn ordre_explicite(consigne: &str) -> Option<Vec<String>> {
    let bas = consigne.to_lowercase();
    let a_un_ordre = D_ABORD.iter().any(|m| trouver_marqueur(&bas, m).is_some()) || MARQUEURS.iter().any(|(m, _)| trouver_marqueur(&bas, m).is_some());
    a_un_ordre.then(|| ordonner(consigne, 0))
}

fn ordonner(consigne: &str, profondeur: u8) -> Vec<String> {
    let bas = consigne.to_lowercase();
    // Le texte en minuscules garde ses places en octets (sinon on ne coupe pas).
    if profondeur < 4 && bas.len() == consigne.len() {
        for mq in D_ABORD {
            let Some(p) = trouver_marqueur(&bas, mq) else { continue };
            let mut v: Vec<String> = ordonner(&consigne[p + mq.len()..], profondeur + 1).iter().map(|m| imperatif(m)).collect();
            v.extend(ordonner(&consigne[..p], profondeur + 1));
            return v.into_iter().filter(|m| !m.is_empty()).collect();
        }
        for &(mq, introduit_d_abord) in MARQUEURS {
            let Some(p) = trouver_marqueur(&bas, mq) else { continue };
            let debut = p + mq.len();
            // En tête, la virgule ferme la partie introduite ; au milieu, seulement une virgule
            // suivie d'une liaison de suite (« Y après avoir dézoomé, puis Z »).
            let fin = if p == 0 { bas[debut..].find(',').map(|f| f + debut) } else { suite_apres(&bas, debut) };
            if p == 0 && fin.is_none() {
                continue;
            }
            let (intro, reste) = match fin {
                Some(f) => (&consigne[debut..f], &consigne[f + 1..]),
                None => (&consigne[debut..], ""),
            };
            let intro: Vec<String> = ordonner(intro, profondeur + 1).iter().map(|m| imperatif(m)).collect();
            let mut v: Vec<String>;
            if p == 0 {
                if introduit_d_abord {
                    // « Après avoir X, Y » : X puis Y.
                    v = intro;
                    v.extend(ordonner(reste, profondeur + 1));
                } else {
                    // « Avant de X, Y ; ensuite Z » : Y, X, puis Z.
                    let s = suite_apres(&reste.to_lowercase(), 0).filter(|_| reste.to_lowercase().len() == reste.len());
                    let (r1, r2) = s.map_or((reste, ""), |s| (&reste[..s], &reste[s + 1..]));
                    v = ordonner(r1, profondeur + 1);
                    v.extend(intro);
                    v.extend(ordonner(r2, profondeur + 1));
                }
            } else {
                let avant = ordonner(&consigne[..p], profondeur + 1);
                if introduit_d_abord {
                    // « Y après avoir X, puis Z » : X, Y, Z.
                    v = intro;
                    v.extend(avant);
                } else {
                    // « Y avant de X, puis Z » : Y, X, Z.
                    v = avant;
                    v.extend(intro);
                }
                v.extend(ordonner(reste, profondeur + 1));
            }
            return v.into_iter().filter(|m| !m.is_empty()).collect();
        }
    }
    let m = mots(consigne);
    let choisies: Vec<Coupure> = coupures(&m).into_iter().filter(|c| m.get(c.droite).is_some_and(|w| est_verbe(&w.bas))).collect();
    decouper(consigne, &m, &choisies).into_iter().map(|s| sans_queue(&s)).filter(|s| !s.is_empty()).collect()
}

/// « …puis, une fois le total connu, écris-le… », « then, once that is done, … » : au milieu de la
/// demande, la parenthèse redit seulement que l'étape d'avant est faite. Elle est retirée (≤ 7 mots,
/// fermée par une virgule) pour que « puis » ouvre bien l'étape suivante.
fn sans_rappel_d_ordre(consigne: &str) -> String {
    let bas = consigne.to_lowercase();
    if bas.len() != consigne.len() {
        return consigne.to_string();
    }
    for mq in ["une fois ", "once "] {
        let Some(p) = trouver_marqueur(&bas, mq) else { continue };
        if p == 0 || !bas[..p].trim_end().ends_with(',') {
            continue;
        }
        let Some(f) = bas[p..].find(',').map(|f| f + p) else { continue };
        if bas[p..f].split_whitespace().count() <= 7 {
            return format!("{} {}", consigne[..p].trim_end(), consigne[f + 1..].trim_start());
        }
    }
    consigne.to_string()
}

/// « me répondre », « answer me », « reply to me » : répondre à l'utilisateur lui-même.
fn me_repondre(morceau: &str) -> bool {
    let m = mots_bas(morceau);
    let repondre = |w: &str| w.starts_with("répond") || w.starts_with("repond") || w.starts_with("answer") || w.starts_with("reply") || w.starts_with("respond");
    m.windows(2).any(|p| (["me", "m'", "nous"].contains(&p[0].as_str()) && repondre(&p[1])) || (repondre(&p[0]) && ["me", "moi", "us"].contains(&p[1].as_str())))
        || m.windows(3).any(|p| repondre(&p[0]) && p[1] == "to" && ["me", "us"].contains(&p[2].as_str()))
        || m.iter().any(|w| w.starts_with("m'") && repondre(&w[2..]))
}

/// « Close the tab, but only » (avant « after… ») : la queue « mais seulement », « but only » retirée.
fn sans_queue(morceau: &str) -> String {
    let mut s = morceau.trim().to_string();
    for q in [", but only", " but only", ", mais seulement", " mais seulement", ", mais", ", but", " mais", " but"] {
        if s.to_lowercase().ends_with(q) && s.len() > q.len() {
            s.truncate(s.len() - q.len());
            break;
        }
    }
    nettoyer(&s)
}

/// « résumé cette page » (après « après avoir »), « lancer un minuteur » (après « avant de »),
/// « reloading it », « summarized it », « you search my files » : le premier mot redevient
/// l'impératif que l'aiguilleur a appris.
fn imperatif(morceau: &str) -> String {
    let morceau = morceau.trim();
    let en = crate::outils::anglais(morceau);
    // « you search… », « tu cherches… » : le sujet retiré.
    let morceau = ["you ", "You ", "tu ", "Tu ", "vous ", "Vous "].iter().find_map(|p| morceau.strip_prefix(p)).unwrap_or(morceau);
    let (premier, reste) = morceau.split_once(' ').unwrap_or((morceau, ""));
    let bas = premier.to_lowercase();
    let fixe = match bas.as_str() {
        "mis" | "mettre" => Some("mets"), "fait" | "faire" => Some("fais"), "lu" | "lire" => Some("lis"), "ouvert" | "ouvrir" => Some("ouvre"),
        "pris" | "prendre" => Some("prends"), "envoyé" | "envoyer" => Some("envoie"), "dit" | "dire" => Some("dis"), "éteint" | "éteindre" => Some("éteins"),
        "écrire" => Some("écris"), "going" | "gone" => Some("go"), "written" | "writing" => Some("write"), "done" | "doing" => Some("do"),
        _ => None,
    };
    let anglais_e = |base: &str| -> String {
        let b = base.to_string();
        let c: Vec<char> = b.chars().collect();
        let n = c.len();
        if n >= 2 && c[n - 1] == c[n - 2] && !"lsz".contains(c[n - 1]) {
            c[..n - 1].iter().collect()
        } else if b.ends_with("iz") || b.ends_with("is") || b.ends_with("at") || b.ends_with('v') || b.ends_with('c') || b.ends_with("ur") {
            format!("{b}e")
        } else {
            b
        }
    };
    let v = match fixe {
        Some(f) => f.to_string(),
        None if bas.ends_with('é') => format!("{}e", &premier[..premier.len() - 'é'.len_utf8()]),
        None if en && bas.len() > 5 && bas.ends_with("ing") => anglais_e(&premier[..premier.len() - 3]),
        None if en && bas.len() > 4 && bas.ends_with("ed") => anglais_e(&premier[..premier.len() - 2]),
        None if !en && bas.len() > 3 && bas.ends_with("er") => premier[..premier.len() - 1].to_string(),
        None if !en && bas.len() > 3 && bas.ends_with("ir") => format!("{}s", &premier[..premier.len() - 1]),
        None if bas.ends_with("it") && !en => format!("{}is", &premier[..premier.len() - 2]),
        None => premier.to_string(),
    };
    if reste.is_empty() { v } else { format!("{v} {reste}") }
}

/// Le morceau renvoie-t-il à quelque chose de déjà dit (« traduis-le », « envoie le résumé »,
/// « email it ») ?
fn renvoie(morceau: &str) -> bool {
    let bas = morceau.to_lowercase();
    const NOMS: &[&str] = &[
        "résultat", "resultat", "résumé", "resume", "réponse", "reponse", "analyse", "traduction", "texte", "ça", "cela", "result", "summary", "answer",
        "analysis", "translation",
    ];
    let m: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'').filter(|w| !w.is_empty()).collect();
    m.iter().any(|w| {
        w.ends_with("-la") || w.ends_with("-le") || w.ends_with("-les") || w.ends_with("-y") || ["it", "them", "l'analyse", "l'"].contains(w) || NOMS.iter().any(|n| w == n || w.trim_start_matches("l'") == *n)
    }) || m.windows(2).any(|p| ["les", "la", "le"].contains(&p[0]) && est_verbe(p[1]))
}

/// « Envoie-le à Paul par mail », « send the summary to Anna by email », « email it to Tom » :
/// un verbe d'envoi en tête, un mot de messagerie, et un renvoi à ce qui précède.
fn envoi_par_mail(morceau: &str) -> bool {
    let bas = morceau.to_lowercase();
    let premier = bas.split_whitespace().next().unwrap_or("");
    let verbe = ["envoie", "envoyer", "envoi", "transfère", "transfere", "send", "forward"].iter().any(|v| premier.starts_with(v));
    let mail_verbe = ["email", "e-mail", "mail"].contains(&premier.trim_end_matches(|c: char| !c.is_alphanumeric()));
    (mail_verbe || verbe && MOTS_MAIL.iter().any(|m| bas.contains(m))) && renvoie(morceau)
}

/// Les mots d'un morceau, en minuscules (l'apostrophe et le trait d'union gardés).
fn mots_bas(morceau: &str) -> Vec<String> {
    morceau.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-').filter(|w| !w.is_empty()).map(String::from).collect()
}

/// « Cherche qui a écrit X », « search who wrote X », « look up when X » : un verbe de recherche
/// en tête, suivi d'un mot de question. Pas quand la question parle de l'utilisateur (« cherche
/// qui m'a appelé », « search what I wrote », « search my emails ») : c'est son téléphone, ses
/// mails, pas le web.
fn recherche_dite(morceau: &str) -> bool {
    let m = mots_bas(morceau);
    let apres = match m.first().map(String::as_str) {
        Some("cherche" | "recherche" | "search") => 1,
        Some("look") if m.get(1).is_some_and(|w| w == "up") => 2,
        _ => return false,
    };
    const QUESTIONS: &[&str] = &[
        "qui", "quoi", "quand", "où", "comment", "combien", "pourquoi", "quel", "quelle", "quels", "quelles", "who", "what", "when", "where", "how",
        "which", "why",
    ];
    const SOI: &[&str] = &["me", "moi", "mon", "ma", "mes", "je", "nous", "notre", "nos", "my", "i", "mine", "us", "our", "we"];
    let soi = m.iter().any(|w| SOI.contains(&w.as_str()) || w.starts_with("m'") || w.starts_with("j'") || w.ends_with("-moi") || w.ends_with("-nous"));
    m.get(apres).is_some_and(|w| QUESTIONS.contains(&w.as_str())) && !soi
}

/// « Traduis ce résumé en français », « translate the answer into English » : le premier mot
/// est le verbe traduire. Pas pour un appel (« traduis l'appel », « translate my call ») : ce
/// serait une traduction au téléphone, que Ricuicui ne fait pas ici.
fn traduction_dite(morceau: &str) -> bool {
    let m = mots_bas(morceau);
    let verbe = m.first().is_some_and(|w| w.starts_with("tradui") || w.starts_with("translate"));
    let appel = m.iter().any(|w| ["appel", "l'appel", "téléphone", "telephone", "call", "phone"].contains(&w.as_str()));
    verbe && !appel
}

/// « Tell me who runs this site », « dis-moi qui la publie » (après une étape sur une page) :
/// « qui » / « who », un mot qui dit tenir ou publier, et le site nommé, ou repris (« la »,
/// « le », « it ») quand la page a été nommée plus tôt dans la demande.
fn qui_tient_le_site(morceau: &str, c: &Contexte) -> bool {
    let m = mots_bas(morceau);
    let bas = format!(" {} ", m.join(" "));
    const TENIR: &[&str] = &[
        "tient", "publie", "possède", "possede", "gère", "gere", "édite", "edite", "dirige", "derrière", "derriere", "appartient", "propriétaire",
        "proprietaire", "runs", "run", "owns", "own", "owner", "publishes", "publish", "operates", "manages", "behind",
    ];
    let qui = m.iter().any(|w| w == "qui" || w == "who");
    let tenir = m.iter().any(|w| TENIR.contains(&w.as_str()));
    const NOMME: &[&str] = &[" ce site", " cette page", " le site", " this site", " this website", " this page", " the site", " the website"];
    let nomme = NOMME.iter().any(|n| bas.contains(n));
    let repris = c.page_nommee && m.iter().any(|w| ["la", "le", "l'", "it"].contains(&w.as_str()) || w.starts_with("l'"));
    qui && tenir && (nomme || repris)
}

/// La demande parle-t-elle de la page ou du site ?
fn parle_de_page(morceau: &str) -> bool {
    let bas = format!(" {} ", morceau.to_lowercase());
    [" page", " site", " onglet", "this page", " it ", "website"].iter().any(|m| bas.contains(m))
}

/// Langue demandée pour une traduction : `Some(true)` français ou anglais (ou rien de dit),
/// `Some(false)` une autre langue.
fn langue_permise(morceau: &str) -> bool {
    let bas = morceau.to_lowercase();
    const AUTRES: &[&str] = &[
        "allemand", "espagnol", "italien", "portugais", "chinois", "japonais", "arabe", "russe", "néerlandais", "german", "spanish", "italian", "portuguese",
        "chinese", "japanese", "arabic", "russian", "dutch",
    ];
    !AUTRES.iter().any(|l| bas.contains(l))
}

/// Ce que sait le planificateur en lisant un morceau.
struct Contexte {
    /// Ce que rend l'étape précédente.
    avant: Option<Genre>,
    /// Un texte cité pas encore pris.
    cite: bool,
    /// La page ouverte a été nommée plus tôt dans la demande (« résume cette page puis
    /// ajoute-la aux favoris »).
    page_nommee: bool,
}

const MOTS_MAIL: &[&str] = &["mail", "e-mail", "email", "courriel"];

/// L'action d'un morceau, ramenée à son nom d'exécution d'après ce qui précède, avec sa
/// confiance (celle de la famille quand le choix dans la famille dépend du contexte), suivie
/// des autres actions possibles.
fn lire_morceau(aig: &impl Classeur, morceau: &str, c: &Contexte) -> Vec<(String, f32)> {
    let classement = aig.classement(morceau, 4);
    let (premier, confiance) = decider(aig, morceau);
    let famille = |f: &dyn Fn(&str) -> bool| classement.iter().filter(|(a, _)| f(a)).map(|(_, p)| p).sum::<f32>();
    let bas = morceau.to_lowercase();
    let avant_texte = c.avant == Some(Genre::Texte);
    let normal = |a: &str, p: f32| -> (String, f32) {
        if a.ends_with(".traduire") {
            let p = famille(&|x| x.ends_with(".traduire"));
            // Le texte d'avant, ou le texte cité ; sinon la page (que Ricuicui ne traduit pas).
            let quoi = if avant_texte || c.cite { "ecrire.traduire" } else { "page.traduire" };
            return (quoi.into(), p);
        }
        if matches!(a, "page.resumer" | "ecrire.resumer" | "recherche.resumer") {
            let p = famille(&|x| matches!(x, "page.resumer" | "ecrire.resumer" | "recherche.resumer"));
            let page = parle_de_page(morceau) && !(avant_texte && renvoie(morceau) && !bas.contains("page"));
            let quoi = if !page && (avant_texte || c.cite) { "ecrire.resumer" } else { "page.resumer" };
            return (quoi.into(), p);
        }
        if matches!(a, "calcul" | "pourcentage") {
            let quoi = if morceau.contains('%') || bas.contains("pourcent") || bas.contains("percent") { "pourcentage" } else { "calcul" };
            return (quoi.into(), famille(&|x| matches!(x, "calcul" | "pourcentage")));
        }
        // « Envoie-le à Paul par mail » : un e-mail écrit par Pioupiou (brouillon).
        let mail = |x: &str| matches!(x, "ecrire.email" | "ecrire.lettre" | "courriel.transferer" | "courriel.nouveau" | "courriel.repondre_tous" | "recherche.emails");
        if mail(a) && MOTS_MAIL.iter().any(|m| bas.contains(m)) {
            return ("ecrire.email".into(), famille(&mail));
        }
        if matches!(a, "ecrire.corriger" | "ecrire.reformuler") {
            return ("ecrire.corriger".into(), famille(&|x| matches!(x, "ecrire.corriger" | "ecrire.reformuler")));
        }
        (a.to_string(), p)
    };
    // « Envoie le résumé à Paul par mail », « email it to Tom » : les mots le disent (verbe
    // d'envoi, « mail », renvoi à ce qui précède) alors que l'aiguilleur, appris sur des
    // demandes entières, s'éparpille entre les tâches de messagerie. Seulement après un texte.
    if avant_texte && envoi_par_mail(morceau) {
        return vec![("ecrire.email".into(), CONFIANCE)];
    }
    // « Cherche qui a écrit Les Misérables », « search who wrote Hamlet » : le verbe dit une
    // recherche sur le web, la question dit quoi chercher (l'aiguilleur hésitait à 0,51 et 0,30).
    if recherche_dite(morceau) {
        return vec![("recherche.web".into(), CONFIANCE)];
    }
    // « Traduis ce résumé en français », « translate it » : le verbe en tête dit une traduction
    // (l'aiguilleur s'éparpillait entre traduire un texte, une page, un appel : 0,69 en tout).
    // Le contexte choisit ensuite texte ou page, comme pour les autres traductions.
    if traduction_dite(morceau) {
        let (quoi, _) = normal("ecrire.traduire", 0.0);
        return vec![(quoi, CONFIANCE)];
    }
    // « Tell me who runs this site » : l'aiguilleur le lit déjà ainsi (0,71), les mots le confirment.
    if premier == "site.qui" && qui_tient_le_site(morceau, c) {
        return vec![("site.qui".into(), CONFIANCE)];
    }
    let mut v = vec![normal(&premier, confiance)];
    for (a, p) in classement.iter().skip(1) {
        let n = normal(a, *p);
        if !v.iter().any(|x| x.0 == n.0) {
            v.push(n);
        }
    }
    v
}

/// D'où l'étape `action` tient ce qu'elle travaille ; `Err` si rien ne le lui donne.
fn source(action: &str, morceau: &str, c: &Contexte) -> Result<Source, ()> {
    let Some((entree, _)) = capacite_plan(action) else { return Ok(Source::Aucune) };
    let r = renvoie(morceau);
    match entree {
        Genre::Rien => Ok(Source::Aucune),
        Genre::Texte => {
            if c.avant == Some(Genre::Texte) && (r || action != "ecrire.email") {
                Ok(Source::Precedente)
            } else if c.cite {
                Ok(Source::TexteCite)
            } else if action == "ecrire.email" && !r {
                // Un e-mail sans rien à y mettre : ses propres mots (« écris un mail à Paul »).
                Ok(Source::Aucune)
            } else {
                Err(())
            }
        }
        Genre::Page => {
            if c.avant == Some(Genre::Page) {
                Ok(Source::Precedente)
            } else if r && !c.page_nommee && !parle_de_page(morceau) {
                // « Cherche X et ajoute-le aux favoris » : « le » n'est pas une page.
                Err(())
            } else {
                Ok(Source::PageOuverte)
            }
        }
    }
}

/// Le plan d'une suite de morceaux (dans l'ordre où les faire), en choisissant pour chacun
/// l'action la plus probable ; `alternative` : (indice du morceau, rang de l'action) pour
/// essayer la seconde action d'un morceau dont Pioupiou n'est pas sûr.
fn construire(aig: &impl Classeur, morceaux: &[String], cite: bool, alternative: Option<(usize, usize)>, seuil: f32) -> Result<Vec<Etape>, Refus> {
    let mut c = Contexte { avant: None, cite, page_nommee: false };
    let mut etapes = Vec::new();
    for (i, morceau) in morceaux.iter().enumerate() {
        let lu = lire_morceau(aig, morceau, &c);
        let rang = alternative.filter(|a| a.0 == i).map_or(0, |a| a.1);
        let Some((action, confiance)) = lu.get(rang).cloned() else { return Err(Refus::PasSur { morceau: morceau.clone() }) };
        if rang == 0 && confiance < seuil {
            return Err(Refus::PasSur { morceau: morceau.clone() });
        }
        // « Avant de me répondre, … » : répondre à l'utilisateur n'est pas une étape, c'est la
        // demande elle-même ; Pioupiou ne sait pas où la mettre, il s'abstient.
        if me_repondre(morceau) {
            return Err(Refus::PasSur { morceau: morceau.clone() });
        }
        if capacite_plan(&action).is_none() {
            return Err(Refus::Indisponible { morceau: morceau.clone(), action });
        }
        if action == "ecrire.traduire" && !langue_permise(morceau) {
            return Err(Refus::Langue { morceau: morceau.clone() });
        }
        if !executable(&action, morceau) {
            return Err(Refus::PasSur { morceau: morceau.clone() });
        }
        let s = source(&action, morceau, &c).map_err(|_| Refus::RienAPasser { morceau: morceau.clone() })?;
        if s == Source::TexteCite {
            c.cite = false;
        }
        c.page_nommee |= parle_de_page(morceau) || action == "site.aller";
        c.avant = capacite_plan(&action).map(|x| x.1);
        etapes.push(Etape { action, morceau: morceau.clone(), source: s, confiance });
    }
    Ok(etapes)
}

/// Le morceau commence-t-il par un verbe que Ricuicui ne sait pas faire (publier, partager,
/// appeler, imprimer, acheter, réserver…) ?
fn verbe_indisponible(morceau: &str) -> bool {
    const VERBES_INDISPONIBLES: &[&str] = &[
        "publie", "poste", "partage", "appelle", "téléphone", "telephone", "imprime", "achète", "achete", "réserve", "reserve", "commande", "signe",
        "tweete", "post", "share", "call", "phone", "print", "buy", "book", "order", "sign", "tweet",
    ];
    let premier = morceau.trim().split_whitespace().next().unwrap_or("").to_lowercase();
    let premier = premier.split(['-', '\'']).next().unwrap_or("");
    VERBES_INDISPONIBLES.iter().any(|v| premier == *v || (v.len() > 4 && premier.starts_with(v)))
}

/// Sous `CONFIANCE`, mais au-dessus de ce seuil : Pioupiou n'exécute pas le plan, il le
/// propose (« Voulez-vous : … ? ») et attend que l'utilisateur le choisisse. Rien n'est fait
/// sans son accord, donc pas de réponse fausse donnée comme sûre (demande de Tony, 27/11 :
/// « baisser le seuil en faisant des propositions »).
pub const PROPOSITION: f32 = 0.5;

/// Le plan, ou les plans à proposer quand une étape n'est pas sûre : le plan le plus probable
/// s'il passe le seuil de proposition, et les deux lectures d'un morceau qui hésite entre deux
/// actions.
fn planifier_morceaux(aig: &impl Classeur, morceaux: &[String], cite: bool) -> Plan {
    match construire(aig, morceaux, cite, None, CONFIANCE) {
        Ok(e) => Plan::Suite(e),
        Err(Refus::PasSur { morceau }) => {
            // Une étape pas sûre dont le verbe dit ce que Ricuicui ne fait pas (« publie le résumé
            // sur Facebook ») : la proposer sous un autre nom serait une réponse déguisée.
            let mut plans: Vec<Vec<Etape>> = construire(aig, morceaux, cite, None, PROPOSITION)
                .ok()
                .filter(|p| p.iter().all(|e| e.confiance >= CONFIANCE || !verbe_indisponible(&e.morceau)))
                .into_iter()
                .collect();
            // Le morceau qui hésite : ses deux premières actions, si elles font ensemble assez.
            let i = morceaux.iter().position(|m| *m == morceau).unwrap_or(0);
            let c = Contexte { avant: None, cite, page_nommee: false };
            let lu = lire_morceau(aig, &morceau, &c);
            let deux: f32 = lu.iter().take(2).map(|x| x.1).sum();
            if lu.len() >= 2 && lu[1].1 >= 0.2 && deux >= CONFIANCE {
                let deux_plans: Vec<Vec<Etape>> = (0..2).filter_map(|r| construire(aig, morceaux, cite, Some((i, r)), CONFIANCE).ok()).collect();
                // Deux plans faisables, ou l'un d'eux déjà proposé : une seule lecture de second
                // rang serait une réponse déguisée (« publie le résumé sur Facebook » lu comme « résume »).
                if deux_plans.len() >= 2 || !plans.is_empty() {
                    for p in deux_plans {
                        if !plans.iter().any(|q| actions(q) == actions(&p)) {
                            plans.push(p);
                        }
                    }
                }
            }
            if plans.is_empty() { Plan::Refus(Refus::PasSur { morceau }) } else { Plan::Choisir(plans) }
        }
        Err(r) => Plan::Refus(r),
    }
}

/// Les morceaux de la consigne entre les coupures choisies.
fn decouper(consigne: &str, m: &[Mot], choisies: &[Coupure]) -> Vec<String> {
    let mut v = Vec::new();
    let mut debut = 0;
    for c in choisies {
        // Une coupure qui chevauche la précédente (deux liaisons collées) : déjà prise.
        if m[c.gauche].fin < debut {
            continue;
        }
        v.push(nettoyer(&consigne[debut..m[c.gauche].fin]));
        debut = m[c.droite].debut;
    }
    v.push(nettoyer(&consigne[debut..]));
    v.into_iter().filter(|s| !s.is_empty()).collect()
}

/// « Donne-moi la date d'aujourd'hui et l'heure » : un « et » sans verbe derrière, mais deux
/// demandes. Le morceau est coupé en deux quand ses deux moitiés, la seconde précédée du même
/// verbe (« donne-moi l'heure »), sont deux actions différentes, sûres, que Ricuicui sait faire.
/// Si la seconde moitié ressemble à une autre action sans que la coupure soit sûre, `Err` :
/// Pioupiou s'abstient plutôt que d'oublier une étape (plan faux pour sûr signalé le 28/11 par
/// la session aiguilleur : l'heure disparaissait). « Une lettre à Paul et Marie », « la facture
/// du 3 octobre et du 3 novembre » ne sont pas coupées : leur seconde moitié n'est pas une action.
fn couper_sans_verbe(aig: &impl Classeur, morceau: &str) -> Result<Vec<String>, String> {
    let m = mots(morceau);
    let Some(verbe) = m.first().filter(|w| est_verbe(&w.bas)) else { return Ok(vec![morceau.to_string()]) };
    for k in 1..m.len().saturating_sub(1) {
        if !["et", "and"].contains(&m[k].bas.as_str()) || est_verbe(&m[k + 1].bas) {
            continue;
        }
        let gauche = morceau[..m[k - 1].fin].trim_end_matches([',', ';']).trim().to_string();
        let droite = format!("{} {}", &morceau[..verbe.fin], morceau[m[k + 1].debut..].trim());
        let (ag, pg) = decider(aig, &gauche);
        let (ad, pd) = decider(aig, &droite);
        if ad == ag || pd < PROPOSITION {
            continue;
        }
        if pg >= CONFIANCE && pd >= CONFIANCE && capacite_plan(&ag).is_some() && capacite_plan(&ad).is_some() {
            let mut v = vec![gauche];
            v.extend(couper_sans_verbe(aig, &droite)?);
            return Ok(v);
        }
        return Err(morceau.to_string());
    }
    Ok(vec![morceau.to_string()])
}

/// Chaque morceau passé à [`couper_sans_verbe`] ; `Err` : le morceau dont la coupure n'est pas sûre.
fn couper_tous(aig: &impl Classeur, morceaux: &[String]) -> Result<Vec<String>, String> {
    let mut v = Vec::new();
    for m in morceaux {
        v.extend(couper_sans_verbe(aig, m)?);
    }
    Ok(v)
}

/// Le plan d'une demande. La consigne est coupée aux liaisons (« puis », « et », « then »,
/// la virgule, la fin de phrase), mais seulement devant un verbe d'action : « … du 3 octobre
/// puis du 3 novembre » reste une seule relance, « une lettre à Paul et Marie » une seule lettre.
/// Mesuré le 24/11 (banc_planificateur) : mieux qu'essayer toutes les coupures avec l'aiguilleur
/// seul (banc gardé : 34/36 contre 31/36, aucun plan faux donné sûr dans les deux cas).
pub fn planifier(aig: &impl Classeur, demande: &str) -> Plan {
    // Le JEPA action relit chaque suite avant qu'elle soit exécutée (jepa_action::garder).
    crate::jepa_action::garder(planifier_sans_garde(aig, demande))
}


/// La meilleure hypothèse du planificateur (03/12, Tony : « 0 abstention partout ») : jamais vide.
/// Le plan sûr s'il y en a un ; sinon le premier plan proposé ; sinon, pour chaque morceau de la demande,
/// l'action en tête de l'aiguilleur (dans l'ordre dit), avec son morceau et sa confiance.
pub fn hypothese(aig: &impl Classeur, demande: &str) -> Vec<(String, String, f32)> {
    match planifier(aig, demande) {
        Plan::Suite(e) => return e.into_iter().map(|x| (x.action, x.morceau, x.confiance)).collect(),
        Plan::Choisir(v) if !v.is_empty() => return v[0].iter().map(|x| (x.action.clone(), x.morceau.clone(), x.confiance)).collect(),
        _ => {}
    }
    let (consigne, _) = separer_cite(demande);
    let sans_rappel = sans_rappel_d_ordre(consigne);
    let consigne = sans_rappel.as_str();
    let morceaux: Vec<String> = match ordre_explicite(consigne) {
        Some(m) if m.len() >= 2 => m.iter().map(|s| nettoyer(s)).filter(|s| !s.is_empty()).collect(),
        _ => {
            let m = mots(consigne);
            let choisies: Vec<Coupure> = coupures(&m).into_iter().filter(|c| m.get(c.droite).is_some_and(|w| est_verbe(&w.bas))).collect();
            if choisies.is_empty() { vec![nettoyer(consigne)] } else { decouper(consigne, &m, &choisies) }
        }
    };
    let mut v: Vec<(String, String, f32)> = vec![];
    for morceau in morceaux.iter().filter(|m| !m.trim().is_empty()) {
        let (a, p) = decider(aig, morceau);
        let a = corriger(&a, morceau, p);
        if v.last().is_none_or(|x| x.0 != a) {
            v.push((a, morceau.clone(), p));
        }
    }
    if v.is_empty() {
        let (a, p) = decider(aig, demande);
        let a = corriger(&a, demande, p);
        v.push((a, demande.to_string(), p));
    }
    v
}

/// Le plan d'une demande, avant la garde du JEPA action.
fn planifier_sans_garde(aig: &impl Classeur, demande: &str) -> Plan {
    let (consigne, cite) = separer_cite(demande);
    let sans_rappel = sans_rappel_d_ordre(consigne);
    let consigne = sans_rappel.as_str();
    let cite = cite.is_some();
    // « Après avoir… », « avant de… » : l'ordre est dit, les deux morceaux sont donnés.
    if let Some(morceaux) = ordre_explicite(consigne) {
        let morceaux: Vec<String> = morceaux.iter().map(|s| nettoyer(s)).filter(|s| !s.is_empty()).collect();
        if morceaux.len() >= 2 {
            return match couper_tous(aig, &morceaux) {
                Ok(morceaux) => planifier_morceaux(aig, &morceaux, cite),
                Err(morceau) => refus_sans_coupure(aig, &morceaux, cite, morceau),
            };
        }
    }
    let m = mots(consigne);
    let choisies: Vec<Coupure> = coupures(&m).into_iter().filter(|c| m.get(c.droite).is_some_and(|w| est_verbe(&w.bas))).collect();
    let morceaux = if choisies.is_empty() { vec![nettoyer(consigne)] } else { decouper(consigne, &m, &choisies) };
    // « Je veux résilier mon abonnement, écris le courrier » : une intention, puis l'ordre d'écrire ce qui la dit.
    // C'est une seule tâche (écrire le courrier), pas deux étapes.
    if une_seule_tache(&morceaux) {
        return Plan::Une;
    }
    match couper_tous(aig, &morceaux) {
        Ok(morceaux) if morceaux.len() >= 2 => planifier_morceaux(aig, &morceaux, cite),
        // Une seule action (ou une seule demande dont la coupure n'est pas sûre) : le chemin habituel.
        _ if morceaux.len() < 2 => Plan::Une,
        Ok(_) => Plan::Une,
        Err(morceau) => refus_sans_coupure(aig, &morceaux, cite, morceau),
    }
}

/// Une coupure pas sûre : Pioupiou s'abstient. Mais si le plan sans cette coupure est déjà
/// refusé pour une raison plus précise (« verrouille la porte » : Ricuicui ne le fait pas),
/// c'est ce refus-là qui est dit.
fn refus_sans_coupure(aig: &impl Classeur, morceaux: &[String], cite: bool, morceau: String) -> Plan {
    match construire(aig, morceaux, cite, None, CONFIANCE) {
        Err(r @ (Refus::Indisponible { .. } | Refus::RienAPasser { .. } | Refus::Langue { .. })) => Plan::Refus(r),
        _ => Plan::Refus(Refus::PasSur { morceau }),
    }
}

/// Les actions d'un plan et d'où chacune tient son entrée, en une ligne (« page.resumer >
/// *ecrire.traduire » : `*` quand l'étape prend la sortie de la précédente).
pub fn actions(etapes: &[Etape]) -> String {
    etapes.iter().map(|e| format!("{}{}", if e.source == Source::Precedente { "*" } else { "" }, e.action)).collect::<Vec<_>>().join(" > ")
}

// ——— Exécuter un plan ———

/// Les étapes que Pioupiou fait lui-même : le travail sur un texte et les réponses calculées.
/// Les autres (commandes, pages, recherche sur le web) sont faites par Ricuicui.
pub fn faite_par_pioupiou(action: &str) -> bool {
    matches!(capacite_plan(action), Some((Genre::Texte, _))) || matches!(action, "heure" | "date" | "calcul" | "pourcentage" | "conversion.unites")
}

/// Le contenu d'un texte rendu par une étape, ligne par ligne : sans la ligne de titre
/// (« Boulangerie Durand : »), sans les puces, les renvois « [1] » ni les sources du web.
/// Le second élément dit si le texte était en puces.
fn contenu(texte: &str) -> (Vec<String>, bool) {
    let mut lignes: Vec<&str> = texte.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if let Some(i) = lignes.iter().position(|l| l.starts_with("Sources")) {
        lignes.truncate(i);
    }
    let puces = lignes.iter().any(|l| l.starts_with("• "));
    if puces && lignes.len() >= 2 && lignes[0].ends_with(':') && !lignes[0].starts_with("• ") {
        lignes.remove(0);
    }
    let sans_renvois = |l: &str| -> String {
        let mut s = l.trim_start_matches("• ").to_string();
        while let Some(d) = s.rfind(" [") {
            if s[d + 2..].trim_end_matches(['.', ' ']).strip_suffix(']').is_some_and(|n| n.chars().all(|c| c.is_ascii_digit())) {
                let fin = s[d..].find(']').map_or(s.len(), |f| d + f + 1);
                s.replace_range(d..fin, "");
            } else {
                break;
            }
        }
        s
    };
    (lignes.into_iter().map(sans_renvois).filter(|l| !l.is_empty()).collect(), puces)
}

/// La langue vers laquelle traduire : celle que le morceau nomme, sinon l'autre langue que
/// celle du texte.
fn langue_cible(morceau: &str, texte: &str) -> crate::jeu::Langue {
    use crate::jeu::Langue;
    let bas = morceau.to_lowercase();
    if bas.contains("français") || bas.contains("francais") || bas.contains("french") {
        Langue::Fr
    } else if bas.contains("anglais") || bas.contains("english") {
        Langue::En
    } else if crate::outils::anglais(texte) {
        Langue::Fr
    } else {
        Langue::En
    }
}

/// Le destinataire nommé dans le morceau (« envoie le résumé à Paul par mail » → Paul).
fn destinataire(morceau: &str) -> Option<String> {
    let m: Vec<&str> = morceau.split_whitespace().collect();
    let i = m.iter().position(|w| matches!(w.to_lowercase().as_str(), "à" | "a" | "to" | "pour" | "for"))?;
    let nom: Vec<&str> = m[i + 1..]
        .iter()
        .take_while(|w| w.chars().next().is_some_and(char::is_uppercase))
        .map(|w| w.trim_end_matches([',', '.', ';']))
        .collect();
    (!nom.is_empty()).then(|| nom.join(" "))
}

/// Un brouillon d'e-mail qui reprend le texte de l'étape d'avant, tel quel.
fn brouillon(morceau: &str, texte: &str, en: bool) -> String {
    let bas = morceau.to_lowercase();
    let qui = destinataire(morceau);
    let quoi = [
        ("résumé", "le résumé", "the summary"), ("summary", "le résumé", "the summary"), ("traduction", "la traduction", "the translation"),
        ("translation", "la traduction", "the translation"), ("analyse", "l'analyse", "the analysis"), ("analysis", "l'analyse", "the analysis"),
        ("réponse", "la réponse", "the answer"), ("answer", "la réponse", "the answer"), ("résultat", "le résultat", "the result"),
        ("result", "le résultat", "the result"),
    ]
    .iter()
    .find(|(m, _, _)| bas.contains(m))
    .map_or(if en { "the information" } else { "les informations" }, |&(_, fr, an)| if en { an } else { fr });
    if en {
        let bonjour = qui.map_or("Hello,".to_string(), |q| format!("Hi {q},"));
        format!("Email draft (send it yourself):\n\n{bonjour}\n\nHere is {quoi}:\n\n{}\n\nBest regards,", texte.trim())
    } else {
        let bonjour = qui.map_or("Bonjour,".to_string(), |q| format!("Bonjour {q},"));
        format!("Brouillon d'e-mail (à envoyer vous-même) :\n\n{bonjour}\n\nVoici {quoi} :\n\n{}\n\nBonne journée,", texte.trim())
    }
}

/// Fait une étape que Pioupiou sait faire seul (`faite_par_pioupiou`) sur `entree` (le texte
/// d'avant ou le texte cité). `None` s'il ne sait pas la faire sans se tromper : le plan s'arrête.
pub fn faire(a: &crate::assistant::Assistant, e: &Etape, entree: Option<&str>) -> Option<String> {
    use crate::outils;
    let en_morceau = outils::anglais(&e.morceau);
    let joint = || entree.map(|t| contenu(t).0.join("\n")).filter(|t| !t.trim().is_empty());
    match e.action.as_str() {
        "ecrire.traduire" => {
            let (lignes, puces) = contenu(entree?);
            if lignes.is_empty() {
                return None;
            }
            let vers = langue_cible(&e.morceau, &lignes.join(" "));
            let mut sortie = Vec::new();
            for l in &lignes {
                let t = crate::traduction::traduire(l, vers);
                // Une phrase non traduite : rien plutôt qu'une traduction fausse.
                if t.is_empty() || !t.iter().all(|x| x.connue || x.approchee) {
                    return None;
                }
                let l = t.into_iter().map(|x| x.sortie).collect::<Vec<_>>().join(" ");
                sortie.push(if puces { format!("• {l}") } else { l });
            }
            Some(sortie.join("\n"))
        }
        "ecrire.resumer" => {
            let phrases = crate::resumeur::phrases_du_texte(&joint()?);
            if phrases.len() < 2 {
                return None;
            }
            let r = a.resumeur.resumer(&a.jepa.cible, &phrases, "", (phrases.len() - 1).clamp(1, 3));
            (!r.is_empty()).then(|| r.iter().map(|p| format!("• {p}")).collect::<Vec<_>>().join("\n"))
        }
        "ecrire.compter_mots" => outils::compter_mots(&joint()?, en_morceau),
        "extraire.dates" => outils::dates(&joint()?),
        "extraire.montants" => outils::montants(&joint()?),
        "extraire.numeros" => outils::references(&joint()?),
        "ecrire.corriger" => crate::sur_texte::ameliorer(&joint()?, outils::anglais(entree?)),
        "ecrire.email" => match entree {
            Some(t) => Some(brouillon(&e.morceau, t, en_morceau)),
            // « Écris un mail à Paul » sans rien à y mettre : l'assistant, comme d'habitude.
            None => a.repondre(&e.morceau).filter(|r| matches!(r.action.as_str(), "ecrire.email" | "ecrire.lettre")).map(|r| r.texte),
        },
        "heure" | "date" | "calcul" | "pourcentage" | "conversion.unites" => {
            let r = a.repondre(&e.morceau)?;
            fn famille(x: &str) -> &str {
                if matches!(x, "calcul" | "pourcentage") { "calcul" } else { x }
            }
            (famille(&r.action) == famille(&e.action)).then_some(r.texte)
        }
        _ => None,
    }
}

/// Une étape faite et ce qu'elle a rendu (`None` : une commande, rien à montrer).
#[derive(Clone, Debug)]
pub struct Faite {
    pub etape: Etape,
    pub sortie: Option<String>,
}

/// Le déroulé d'un plan : les étapes faites, et l'étape où il s'est arrêté avec la raison.
#[derive(Clone, Debug, Default)]
pub struct Deroule {
    pub faites: Vec<Faite>,
    pub arret: Option<(Etape, String)>,
}

/// L'exécution d'un plan, pas à pas, pour l'appli qui ne doit jamais attendre : `suivante`
/// donne l'étape à faire et ce qui la nourrit, l'appli la fait (tout de suite, dans un fil, ou
/// quand la page est chargée), puis `rendre` le résultat. Au premier échec, tout s'arrête.
#[derive(Clone, Debug)]
pub struct Execution {
    etapes: Vec<Etape>,
    i: usize,
    cite: Option<String>,
    precedente: Option<String>,
    en: bool,
    deroule: Deroule,
    /// L'étape donnée par `suivante`, en attente de `rendre`.
    en_cours: Option<Etape>,
}

impl Execution {
    pub fn new(etapes: Vec<Etape>, demande: &str) -> Self {
        let cite = separer_cite(demande).1.map(str::to_string);
        Execution { etapes, i: 0, cite, precedente: None, en: crate::outils::anglais(demande), deroule: Deroule::default(), en_cours: None }
    }

    /// La demande est-elle en anglais ? (pour les messages)
    pub fn en_anglais(&self) -> bool {
        self.en
    }

    /// L'étape suivante et son entrée (le texte d'avant ou le texte cité) ; `None` quand le plan
    /// est fini ou arrêté.
    pub fn suivante(&mut self) -> Option<(Etape, Option<String>)> {
        if self.deroule.arret.is_some() || self.en_cours.is_some() {
            return None;
        }
        let e = self.etapes.get(self.i)?.clone();
        let entree = match e.source {
            Source::Precedente => self.precedente.clone(),
            Source::TexteCite => self.cite.clone(),
            Source::Aucune | Source::PageOuverte => None,
        };
        if matches!(e.source, Source::Precedente | Source::TexteCite) && entree.is_none() && capacite_plan(&e.action).is_some_and(|c| c.0 == Genre::Texte) {
            self.deroule.arret = Some((e, if self.en { "nothing to work on".into() } else { "rien sur quoi travailler".into() }));
            return None;
        }
        self.en_cours = Some(e.clone());
        Some((e, entree))
    }

    /// Le résultat de l'étape donnée par `suivante` : le texte produit (`Ok(None)` pour une
    /// commande), ou la raison de l'échec.
    pub fn rendre(&mut self, r: Result<Option<String>, String>) {
        let Some(e) = self.en_cours.take() else { return };
        match r {
            // Une étape qui doit rendre un texte et n'en rend pas : arrêt.
            Ok(None) if capacite_plan(&e.action).is_some_and(|c| c.1 == Genre::Texte) => {
                self.deroule.arret = Some((e, if self.en { "no result".into() } else { "aucun résultat".into() }));
            }
            Ok(sortie) => {
                self.precedente = sortie.clone();
                self.deroule.faites.push(Faite { etape: e, sortie });
                self.i += 1;
            }
            Err(raison) => self.deroule.arret = Some((e, raison)),
        }
    }

    /// Remet à plus tard l'étape donnée par `suivante`, sans la faire (l'appli n'a pas encore ce
    /// qu'il lui faut, la page par exemple) : `suivante` la redonnera.
    pub fn reporter(&mut self) {
        self.en_cours = None;
    }

    pub fn deroule(&self) -> &Deroule {
        &self.deroule
    }

    /// La réponse à montrer à la fin (`compte_rendu`).
    pub fn compte_rendu(&self) -> String {
        compte_rendu(&self.deroule, self.en)
    }
}

/// Fait une étape de Pioupiou (`faite_par_pioupiou`) ; l'échec dit pourquoi.
pub fn faire_ou_dire(a: &crate::assistant::Assistant, e: &Etape, entree: Option<&str>, en: bool) -> Result<Option<String>, String> {
    faire(a, e, entree)
        .map(Some)
        .ok_or_else(|| if en { "Pioupiou cannot do it without risking a mistake".to_string() } else { "Pioupiou ne sait pas le faire sans risque d'erreur".to_string() })
}

/// Exécute le plan d'un coup. Pioupiou fait lui-même les étapes sur un texte et les
/// réponses calculées ; `ricuicui` fait les autres (commandes, ouvrir un site, outils de la
/// page, recherche sur le web) et rend le texte produit (`Ok(None)` pour une commande), ou
/// `Err(raison)`. Il reçoit l'étape et le texte qui la nourrit, s'il y en a un.
pub fn executer(
    a: &crate::assistant::Assistant, etapes: &[Etape], demande: &str, mut ricuicui: impl FnMut(&Etape, Option<&str>) -> Result<Option<String>, String>,
) -> Deroule {
    let mut x = Execution::new(etapes.to_vec(), demande);
    while let Some((e, entree)) = x.suivante() {
        let r = if faite_par_pioupiou(&e.action) { faire_ou_dire(a, &e, entree.as_deref(), x.en) } else { ricuicui(&e, entree.as_deref()) };
        x.rendre(r);
    }
    x.deroule
}

/// La réponse à montrer après le déroulé : les commandes faites (✓), les textes qu'aucune
/// étape suivante n'a repris, et l'étape où le plan s'est arrêté.
pub fn compte_rendu(d: &Deroule, en: bool) -> String {
    let mut parties = Vec::new();
    for (i, f) in d.faites.iter().enumerate() {
        // Un texte repris par l'étape suivante n'est montré que dans ce qu'elle rend.
        let reprise = d.faites.get(i + 1).is_some_and(|s| s.etape.source == Source::Precedente);
        match &f.sortie {
            None => parties.push(format!("✓ {}", majuscule(&f.etape.morceau))),
            Some(t) if !reprise => parties.push(t.clone()),
            Some(_) => {}
        }
    }
    if let Some((e, raison)) = &d.arret {
        let fait = if d.faites.is_empty() {
            if en { " Nothing was done." } else { " Rien n'a été fait." }
        } else if en {
            " The steps above were done."
        } else {
            " Les étapes ci-dessus ont été faites."
        };
        parties.push(if en { format!("I stopped at « {} »: {raison}.{fait}", e.morceau) } else { format!("Je me suis arrêté à « {} » : {raison}.{fait}", e.morceau) });
    }
    parties.join("\n\n")
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Ce que Pioupiou va faire, à montrer avant (« Je fais, dans l'ordre : 1. … 2. … »).
pub fn annonce(etapes: &[Etape], en: bool) -> String {
    let liste = etapes.iter().enumerate().map(|(i, e)| format!("{}. {}", i + 1, majuscule(&e.morceau))).collect::<Vec<_>>().join("\n");
    if en { format!("In order:\n{liste}") } else { format!("Dans l'ordre :\n{liste}") }
}

/// La question quand Pioupiou hésite entre plusieurs plans.
pub fn question(plans: &[Vec<Etape>], en: bool) -> String {
    let liste = plans.iter().enumerate().map(|(i, p)| format!("{}. {}", i + 1, p.iter().map(|e| libelle(&e.action, en)).collect::<Vec<_>>().join(" → "))).collect::<Vec<_>>().join("\n");
    if en { format!("I'm not sure what you want. Do you mean:\n{liste}") } else { format!("Je ne suis pas sûr de ce que vous voulez. Voulez-vous :\n{liste}") }
}

/// Le message quand Pioupiou refuse un plan : il dit quel morceau et pourquoi, et que rien
/// n'a été fait.
pub fn message_refus(r: &Refus, en: bool) -> String {
    match (r, en) {
        // Jamais « je ne sais pas » ni « je ne peux pas » (Tony, 03/12) : ce qui viendra, et ce que la personne peut faire.
        (Refus::Indisponible { morceau, .. }, false) => format!("« {morceau} » arrive dans une prochaine version de Ricuicui. Demandez les autres étapes une par une et je les fais."),
        (Refus::Indisponible { morceau, .. }, true) => format!("« {morceau} » is coming in a later version of Ricuicui. Ask for the other steps one at a time and I'll do them."),
        (Refus::PasSur { morceau }, false) => format!("Redites « {morceau} » avec d'autres mots, ou une étape à la fois, et je m'en occupe."),
        (Refus::PasSur { morceau }, true) => format!("Say « {morceau} » in other words, or one step at a time, and I'll take care of it."),
        (Refus::RienAPasser { morceau }, false) => format!("« {morceau} » a besoin d'un texte ou d'une page : collez le texte ou ouvrez la page, et je m'en occupe."),
        (Refus::RienAPasser { morceau }, true) => format!("« {morceau} » needs a text or a page: paste the text or open the page, and I'll take care of it."),
        (Refus::Langue { morceau }, false) => format!("Je traduis en français et en anglais : dites laquelle des deux pour « {morceau} »."),
        (Refus::Langue { morceau }, true) => format!("I translate into French and English: say which one for « {morceau} »."),
    }
}

/// Le nom d'une action pour l'utilisateur.
pub fn libelle(action: &str, en: bool) -> String {
    let (fr, an) = match action {
        "page.resumer" => ("résumer la page", "summarize the page"),
        "ecrire.resumer" => ("résumer le texte", "summarize the text"),
        "ecrire.traduire" => ("traduire", "translate"),
        "ecrire.email" => ("écrire un e-mail", "write an email"),
        "ecrire.compter_mots" => ("compter les mots", "count the words"),
        "ecrire.corriger" => ("corriger le texte", "fix the text"),
        "recherche.web" => ("chercher sur le web", "search the web"),
        "site.aller" => ("ouvrir le site", "open the site"),
        "calcul" | "pourcentage" => ("calculer", "calculate"),
        "conversion.unites" => ("convertir", "convert"),
        "page.liens" => ("lister les liens", "list the links"),
        "page.analyser" => ("analyser la page", "analyze the page"),
        "site.qui" => ("dire qui édite le site", "say who runs the site"),
        "page.verifier" => ("vérifier la fiabilité", "check if it is trustworthy"),
        "favoris.ajouter" => ("ajouter aux favoris", "bookmark"),
        _ => return action.to_string(),
    };
    (if en { an } else { fr }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un classeur écrit à la main : chaque morceau connu → son action, sûre.
    struct Fixe(Vec<(&'static str, &'static str, f32)>);
    impl Classeur for Fixe {
        fn classement(&self, demande: &str, _n: usize) -> Vec<(String, f32)> {
            let bas = demande.to_lowercase();
            let mut v: Vec<(String, f32)> = self.0.iter().filter(|(m, _, _)| bas.contains(m)).map(|(_, a, p)| (a.to_string(), *p)).collect();
            if v.is_empty() {
                v.push(("inconnu".into(), 0.3));
            }
            v.truncate(1);
            let reste = 1.0 - v[0].1;
            v.push(("autre".into(), reste));
            v
        }
    }

    fn fixe() -> Fixe {
        Fixe(vec![
            ("résume", "page.resumer", 0.97), ("tradui", "page.traduire", 0.9), ("mode sombre", "apparence.sombre", 0.99), ("agrandis", "zoom.agrandir", 0.99),
            ("va sur", "site.aller", 0.99), ("appelle", "telephone.appeler", 0.98), ("trouve le numéro", "contact.chercher", 0.98),
            ("par mail", "courriel.transferer", 0.9),
        ])
    }

    #[test]
    fn coupe_aux_liaisons() {
        let a = fixe();
        {
            let p = planifier(&a, "Résume cette page et traduis le résumé en anglais");
            assert!(matches!(&p, Plan::Suite(e) if actions(e) == "page.resumer > *ecrire.traduire"), "{p:?}");
            let p = planifier(&a, "Mets le mode sombre puis agrandis le texte");
            assert!(matches!(&p, Plan::Suite(e) if actions(e) == "apparence.sombre > zoom.agrandir"), "{p:?}");
            let p = planifier(&a, "Va sur lemonde.fr, puis résume la page");
            assert!(matches!(&p, Plan::Suite(e) if actions(e) == "site.aller > *page.resumer"), "{p:?}");
            let p = planifier(&a, "Résume cette page, traduis le résumé en anglais et envoie-le à Paul par mail");
            assert!(matches!(&p, Plan::Suite(e) if actions(e) == "page.resumer > *ecrire.traduire > *ecrire.email"), "{p:?}");
        }
    }

    #[test]
    fn et_sans_verbe_entre_deux_actions() {
        let mut a = fixe();
        a.0.extend([("la date", "date", 0.99), ("l'heure", "heure", 0.99)]);
        let p = planifier(&a, "Mets le mode sombre, puis donne-moi la date d'aujourd'hui et l'heure");
        assert!(matches!(&p, Plan::Suite(e) if actions(e) == "apparence.sombre > date > heure"), "{p:?}");
        let p = planifier(&a, "Donne-moi la date et l'heure");
        assert!(matches!(&p, Plan::Suite(e) if actions(e) == "date > heure"), "{p:?}");
        // La seconde moitié n'est pas une action : rien n'est coupé.
        assert_eq!(planifier(&a, "Résume la facture du 3 octobre et du 3 novembre"), Plan::Une);
        // La seconde moitié ressemble à une autre action, sans être sûre : abstention.
        let mut b = fixe();
        b.0.extend([("la date", "date", 0.99), ("l'heure", "heure", 0.6)]);
        let p = planifier(&b, "Mets le mode sombre, puis donne-moi la date et l'heure");
        assert!(matches!(p, Plan::Refus(Refus::PasSur { .. })), "{p:?}");
        assert!(verbe_indisponible("publie le résumé sur Facebook") && verbe_indisponible("share it on X") && !verbe_indisponible("résume la page"));
    }

    #[test]
    fn ordre_dit_par_les_mots() {
        let a = fixe();
        for d in ["Après avoir résumé cette page, traduis le résumé en anglais", "Traduis le résumé en anglais après avoir résumé cette page"] {
            let p = planifier(&a, d);
            assert!(matches!(&p, Plan::Suite(e) if actions(e) == "page.resumer > *ecrire.traduire"), "{d} {p:?}");
        }
        // Le mot d'ordre suivi d'une virgule (signalé le 27/11) : ce qui suit passe en premier.
        for d in ["Agrandis le texte, mais d'abord, mets le mode sombre", "Agrandis le texte, mais d'abord mets le mode sombre"] {
            let p = planifier(&a, d);
            assert!(matches!(&p, Plan::Suite(e) if actions(e) == "apparence.sombre > zoom.agrandir"), "{d} {p:?}");
        }
        let o = ordre_explicite("Start a new chat, tell me today's date, and before all that, turn the sound back on.").expect("mot d'ordre vu");
        assert!(o.first().is_some_and(|m| m.to_lowercase().contains("sound")), "{o:?}");
        assert_eq!(trouver_marqueur("mets le son et before", "before "), None, "marqueur en fin de phrase");
    }

    /// Des liaisons collées après une parenthèse retirée (« … puis, une fois le total connu, écris-le…,
    /// et rappelle-moi… ») ne doivent jamais faire planter le découpage.
    #[test]
    fn liaisons_collees_sans_plantage() {
        let a = fixe();
        for d in [
            "Calcule le prix de 3 places à 12,50 € puis, une fois le total connu, écris-le dans une note intitulée cinéma, et rappelle-moi vendredi à 19 h de prendre les billets.",
            "Ouvre la page, et, puis, et ferme l'onglet",
            "Passe en mode sombre après avoir dézoomé, puis ouvre une nouvelle conversation.",
        ] {
            let _ = planifier(&a, d);
        }
    }

    #[test]
    fn refuse_proprement() {
        let a = fixe();
        {
            let p = planifier(&a, "Trouve le numéro de la mairie et appelle-la");
            assert!(matches!(p, Plan::Refus(Refus::Indisponible { .. })), "{p:?}");
            let p = planifier(&a, "Résume cette page puis traduis le résumé en allemand");
            assert!(matches!(p, Plan::Refus(Refus::Langue { .. })), "{p:?}");
            let p = planifier(&a, "Mets le mode sombre puis traduis-le en anglais");
            assert!(matches!(p, Plan::Refus(Refus::Indisponible { .. } | Refus::RienAPasser { .. })), "{p:?}");
        }
    }

    #[test]
    fn une_seule_action_n_est_pas_touchee() {
        let a = fixe();
        assert_eq!(planifier(&a, "Résume cette page"), Plan::Une);
        assert_eq!(planifier(&a, "Traduis en anglais : je prends le métro puis le bus."), Plan::Une);
        assert_eq!(planifier(&a, "Résume la facture du 3 octobre puis du 3 novembre"), Plan::Une, "pas de verbe après « puis »");
    }

    #[test]
    fn citation_et_mots() {
        assert_eq!(separer_cite("Résume ce texte puis traduis-le : Il pleut. Il fait froid."), ("Résume ce texte puis traduis-le ", Some("Il pleut. Il fait froid.")));
        assert_eq!(separer_cite("Va sur https://lemonde.fr et résume").1, None);
        assert!(renvoie("traduis-le en anglais") && renvoie("envoie le résumé à Paul") && renvoie("email it to Tom") && !renvoie("écris un mail à Paul"));
        assert!(est_verbe("traduis-le") && est_verbe("va") && !est_verbe("marie"));
    }

    #[test]
    fn recherche_et_site_dits_par_les_mots() {
        assert!(recherche_dite("Cherche qui a écrit Les Misérables") && recherche_dite("Search who wrote Hamlet") && recherche_dite("look up when the Louvre opens"));
        assert!(!recherche_dite("Cherche qui m'a appelé hier") && !recherche_dite("search what I wrote to Anna") && !recherche_dite("Cherche les horaires"));
        assert!(!recherche_dite("Dis-moi qui a écrit Hamlet"), "pas de verbe de recherche");
        let rien = Contexte { avant: None, cite: false, page_nommee: false };
        let page = Contexte { avant: Some(Genre::Texte), cite: false, page_nommee: true };
        assert!(qui_tient_le_site("Tell me who runs this site", &rien) && qui_tient_le_site("dis-moi qui la publie", &page));
        assert!(!qui_tient_le_site("dis-moi qui la publie", &rien), "« la » sans page nommée avant");
        assert!(!qui_tient_le_site("Tell me who visited this site", &rien) && !qui_tient_le_site("dis-moi qui tient la boulangerie", &rien));
        assert!(traduction_dite("traduis ce résumé en français") && traduction_dite("translate the answer into French") && traduction_dite("traduis-le"));
        assert!(!traduction_dite("traduis l'appel en anglais") && !traduction_dite("résume la traduction"));
    }

    /// Avec les vrais poids (s'ils sont là) : l'aiguilleur installé, l'assistant, et un faux
    /// Ricuicui qui note ce qu'on lui demande.
    fn vrai() -> Option<&'static crate::assistant::Assistant> {
        static A: std::sync::OnceLock<Option<crate::assistant::Assistant>> = std::sync::OnceLock::new();
        A.get_or_init(|| {
            let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("poids");
            let (Ok(a), Ok(j)) = (std::fs::read(racine.join("aiguilleur.bin")), std::fs::read(racine.join("jepa.bin"))) else { return None };
            crate::assistant::Assistant::depuis_poids(&a, &j).ok()
        })
        .as_ref()
    }

    fn plan(a: &crate::assistant::Assistant, d: &str) -> Vec<Etape> {
        match planifier(&a.aiguilleur, d) {
            Plan::Suite(e) => e,
            p => panic!("{d} : {p:?}"),
        }
    }

    #[test]
    fn execute_un_plan_de_texte() {
        let Some(a) = vrai() else { return eprintln!("poids absents : test sauté") };
        let d = "Traduis ce texte en anglais puis compte les mots : La facture F-212 de 860 € est à régler avant le 12 décembre.";
        let e = plan(a, d);
        assert_eq!(actions(&e), "ecrire.traduire > *ecrire.compter_mots");
        let r = executer(a, &e, d, |e, _| panic!("Ricuicui n'a rien à faire : {e:?}"));
        assert!(r.arret.is_none(), "{r:?}");
        assert_eq!(r.faites[0].sortie.as_deref(), Some("Invoice F-212 for €860 is due by 12 December."));
        assert_eq!(compte_rendu(&r, false), "Ce texte compte 9 mots.", "la traduction, reprise, n'est pas montrée deux fois");
    }

    #[test]
    fn passe_la_sortie_de_ricuicui_a_l_etape_suivante() {
        let Some(a) = vrai() else { return eprintln!("poids absents : test sauté") };
        let d = "Résume cette page et envoie le résumé à Paul par mail";
        let e = plan(a, d);
        assert_eq!(actions(&e), "page.resumer > *ecrire.email");
        let mut vus = Vec::new();
        let r = executer(a, &e, d, |e, entree| {
            vus.push((e.action.clone(), entree.map(String::from)));
            Ok(Some("Boulangerie Durand :\n• La boulangerie sera fermée le 3 mars pour travaux.".into()))
        });
        assert_eq!(vus, vec![("page.resumer".to_string(), None)]);
        let t = compte_rendu(&r, false);
        assert!(t.starts_with("Brouillon d'e-mail") && t.contains("Bonjour Paul,") && t.contains("Voici le résumé") && t.contains("fermée le 3 mars"), "{t}");
    }

    #[test]
    fn commandes_dans_l_ordre_et_arret_au_premier_echec() {
        let Some(a) = vrai() else { return eprintln!("poids absents : test sauté") };
        let d = "Mets le mode sombre, agrandis le texte puis monte le volume";
        let e = plan(a, d);
        assert_eq!(actions(&e), "apparence.sombre > zoom.agrandir > volume.monter");
        let mut faites = Vec::new();
        let r = executer(a, &e, d, |e, _| {
            faites.push(e.action.clone());
            if e.action == "zoom.agrandir" { Err("aucune fenêtre".into()) } else { Ok(None) }
        });
        assert_eq!(faites, ["apparence.sombre", "zoom.agrandir"], "rien après l'échec");
        let t = compte_rendu(&r, false);
        assert!(t.starts_with("✓ Mets le mode sombre") && t.contains("Je me suis arrêté à « agrandis le texte » : aucune fenêtre."), "{t}");
    }

    #[test]
    fn vrais_refus_et_demandes_simples() {
        let Some(a) = vrai() else { return eprintln!("poids absents : test sauté") };
        for d in ["Trouve le numéro de la mairie et appelle-la", "Résume cette page puis traduis le résumé en allemand", "Monte le volume puis résume-le"] {
            let p = planifier(&a.aiguilleur, d);
            let Plan::Refus(r) = &p else { panic!("{d} : {p:?}") };
            let m = message_refus(r, false);
            assert!(!m.is_empty() && !m.contains("ne sais pas") && !m.contains("ne peux pas"), "{d} : {m}");
        }
        for d in ["Écris une lettre à Paul et Marie au sujet de la fête des voisins", "Résume cette page", "Relance M. Martin pour la facture F-118 du 3 octobre puis du 3 novembre"] {
            assert_eq!(planifier(&a.aiguilleur, d), Plan::Une, "{d}");
        }
    }

    #[test]
    fn contenu_sans_titre_ni_puces_ni_sources() {
        let (l, puces) = contenu("Qui a écrit Hamlet ? — d'après 2 source(s) :\n• Hamlet a été écrit par Shakespeare [1].\n• Vers 1600 [2].\n\nSources :\n[1] https://a.fr");
        assert!(puces);
        assert_eq!(l, ["Hamlet a été écrit par Shakespeare.", "Vers 1600."]);
        assert_eq!(destinataire("envoie le résumé à Paul par mail").as_deref(), Some("Paul"));
        assert_eq!(destinataire("email it to Anna Smith").as_deref(), Some("Anna Smith"));
    }

}

/// Deux morceaux : une intention (« je veux résilier… », « I want to cancel… ») puis l'ordre d'écrire le
/// courrier, la lettre ou le mail qui la porte. Une seule tâche (03/12, signalé par jojo).
fn une_seule_tache(morceaux: &[String]) -> bool {
    let [a, b] = morceaux else { return false };
    let (a, b) = (a.to_lowercase().replace('’', "'"), b.to_lowercase());
    let intention = ["je veux ", "je voudrais ", "j'aimerais ", "je souhaite ", "je dois ", "il faut ", "i want to ", "i'd like to ", "i would like to ", "i need to ", "we want to "]
        .iter()
        .any(|p| a.trim_start().starts_with(p));
    let ecrire = ["écri", "ecri", "rédig", "redig", "prépar", "prepar", "fais", "write", "draft", "prepare"].iter().any(|v| b.trim_start().starts_with(v));
    let support = ["courrier", "lettre", "mail", "message", "letter", "email", "e-mail", "note"].iter().any(|s| b.contains(s));
    intention && ecrire && support
}

#[cfg(test)]
mod tests_une_seule_tache {
    #[test]
    fn intention_puis_courrier() {
        let m = |a: &str, b: &str| vec![a.to_string(), b.to_string()];
        assert!(super::une_seule_tache(&m("Je veux résilier le contrat de leasing", "écris le courrier")));
        assert!(super::une_seule_tache(&m("I want to cancel my gym membership", "write the letter")));
        assert!(!super::une_seule_tache(&m("Coupe le son", "écris le courrier")));
    }
}

/// Le nom d'action le plus juste pour un morceau de l'hypothèse (03/12) : ce que dit le morceau l'emporte
/// sur un aiguilleur peu sûr (« traduis ce texte » n'est pas la page, « écris un courriel » est un e-mail,
/// « rappelle-moi » est un rappel). « aucune » : une action que Ricuicui ne fait pas (réserver, payer…).
fn corriger(action: &str, morceau: &str, p: f32) -> String {
    let b = morceau.to_lowercase().replace('’', "'");
    let dit = |l: &[&str]| l.iter().any(|m| b.contains(m));
    if verbe_indisponible(morceau) || dit(&["réserve", "reserve ", "book a", "commande-moi", "order a", "webcam", "photo with", "prends une photo", "achète", "buy me", "vends", "sell my", "paie ", "pay the", "virement", "transfer the money", "appelle ", "call my", "joue ", "play my", "éteins l'ordinateur", "shut down"]) {
        return "aucune".into();
    }
    if action.ends_with(".traduire") || dit(&["tradui", "translat"]) {
        let page = dit(&["page", "site"]) && !dit(&["résumé", "summary", "texte", "text"]);
        return if page { "page.traduire".into() } else { "ecrire.traduire".into() };
    }
    if dit(&["courriel", "e-mail", "email", " mail ", "mail à", "écris à", "write to "]) && !dit(&["note"]) {
        return "ecrire.email".into();
    }
    if dit(&["rappelle-moi", "rappelle moi", "remind me", "rappel ", "un rappel", "reminder"]) {
        return "rappel.creer".into();
    }
    if dit(&["agenda", "calendrier", "calendar", "rendez-vous", "appointment"]) {
        return "agenda.ajouter".into();
    }
    if dit(&["ouvre le fichier", "open the file", "ouvre-le", "ouvre le document"]) || (dit(&["ouvre", "open"]) && dit(&[".pdf", ".xlsx", ".docx", ".txt", ".csv"])) {
        return "fichier.ouvrir".into();
    }
    if dit(&["dans une note", "in a note", "save a note", "note :", "note:", "dans mes notes", "in my notes", "note le résultat", "note the result"]) {
        return "note.ecrire".into();
    }
    let _ = p;
    action.to_string()
}
