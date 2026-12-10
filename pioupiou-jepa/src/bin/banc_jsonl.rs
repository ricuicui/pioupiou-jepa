// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Répond aux questions de benchmark-ai-local par lignes JSON (une question par ligne sur l'entrée,
//! une réponse par ligne en sortie). Poids : ceux que trouve `dossier_poids` (PIOUPIOU_POIDS, ou le GGUF).
//! Reprend l'adaptateur privé du banc (prive/pioupiou), sauf le chargement des poids.
//!
//! Pioupiou reçoit seulement la demande de l'utilisateur, comme dans Ricuicui : il ne lit pas la
//! consigne générale. Pour l'épreuve « taches », il passe par le planificateur, puis par
//! `Assistant::repondre`, comme l'onglet IA de Ricuicui ; ses noms d'actions sont traduits
//! dans ceux du catalogue du banc (table `CATALOGUE`). Aucun autre modèle n'est appelé, et
//! quand Pioupiou ne répond pas, la réponse reste vide (abstention).

use pioupiou_jepa::assistant::appels::{Entree, Sortie};
use pioupiou_jepa::planificateur::{self as pl, Plan, Refus};
use serde_json::{Value, json};
use std::io::Write;


/// Nom d'action de Pioupiou → nom d'action du banc.
const CATALOGUE: &[(&str, &str)] = &[
    ("apparence.sombre", "affichage.sombre"),
    ("apparence.claire", "affichage.clair"),
    ("plein_ecran", "affichage.plein_ecran"),
    ("haut_parleur.couper", "son.couper"),
    ("haut_parleur.activer", "son.activer"),
    ("volume.monter", "volume.monter"),
    ("volume.baisser", "volume.baisser"),
    ("heure", "horloge.heure"),
    ("date", "horloge.date"),
    ("minuteur", "minuteur.lancer"),
    ("calcul", "calcul.faire"),
    ("pourcentage", "calcul.faire"),
    ("site.aller", "site.ouvrir"),
    ("recherche.web", "web.chercher"),
    ("onglet.nouveau", "onglet.nouveau"),
    ("onglet.fermer", "onglet.fermer"),
    ("page.recharger", "page.recharger"),
    ("page.precedente", "page.precedente"),
    ("page.resumer", "page.resumer"),
    ("page.traduire", "page.traduire"),
    ("favoris.ajouter", "favori.ajouter"),
    ("zoom.agrandir", "zoom.plus"),
    ("zoom.reduire", "zoom.moins"),
    ("conversation.nouvelle", "conversation.nouvelle"),
    ("ecrire.email", "courriel.ecrire"),
    ("ecrire.traduire", "texte.traduire"),
    ("ecrire.resumer", "texte.resumer"),
    ("recherche.documents", "fichier.chercher"),
];

fn vers_banc(action: &str) -> String {
    if let Some((_, b)) = CATALOGUE.iter().find(|(p, _)| *p == action) {
        return b.to_string();
    }
    let prefixe = |p: &str| action.starts_with(p);
    if prefixe("agenda.") {
        "agenda.ajouter".into()
    } else if prefixe("rappel.") {
        "rappel.creer".into()
    } else if prefixe("courriel.") {
        "courriel.ecrire".into()
    } else if prefixe("note.") || prefixe("notes.") {
        "note.ecrire".into()
    } else if prefixe("document.") || prefixe("fichier.") {
        "fichier.ouvrir".into()
    } else {
        // Action sans équivalent dans le banc : son nom reste celui de Pioupiou (comptée fausse).
        action.into()
    }
}

/// Le banc a-t-il une action pour celle de Pioupiou ?
fn dans_le_banc(action: &str) -> bool {
    // On compare le nom traduit aux actions du banc : « note.ecrire » s'écrit pareil des deux côtés.
    let b = vers_banc(action);
    CATALOGUE.iter().any(|(_, x)| *x == b)
        || ["agenda.ajouter", "rappel.creer", "courriel.ecrire", "note.ecrire", "fichier.ouvrir"].contains(&b.as_str())
}

fn charger() -> (pioupiou_jepa::assistant::Assistant, String) {
    let p = pioupiou_jepa::dossier_poids();
    eprintln!("poids lus dans : {}", p.display());
    let lire = |r: &str| std::fs::read(p.join(r)).unwrap_or_else(|e| panic!("{r} : {e}"));
    let (aig, jepa, sens) = (lire("poids/aiguilleur.bin"), lire("poids/jepa.bin"), lire("poids-preentraines/leger/encodeur.bin"));
    let _ = pioupiou_jepa::modele::installer_sens(&sens);
    let a = pioupiou_jepa::figes::assistant_avec_sens(&aig, &jepa, Some(pioupiou_jepa::figes::APPRIS), Some(&sens)).expect("chargement de Pioupiou");
    (a, pioupiou_jepa::VERSION.to_string())
}

/// Les nombres comme le banc les lit : « 1\u{202f}440 » (espace fine des milliers) → « 1440 ».
fn sans_espace_de_milliers(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    c.iter().enumerate().filter(|&(i, &x)| !(x == '\u{202f}' && i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1).is_some_and(char::is_ascii_digit))).map(|(_, &x)| x).collect()
}

/// La durée d'un minuteur dite dans le morceau (« start a 10 minute timer », « 15-minute »),
/// écrite en entier (« 10 minutes ») : c'est le paramètre de l'action, pas la phrase.
fn duree(morceau: &str, en: bool) -> Option<String> {
    let bas = morceau.to_lowercase().replace('-', " ");
    let m: Vec<&str> = bas.split_whitespace().collect();
    for w in m.windows(2) {
        let Ok(n) = w[0].parse::<u32>() else { continue };
        let u = w[1];
        let (fr, an) = if u.starts_with("min") || u == "mn" {
            ("minute", "minute")
        } else if u.starts_with("heure") || u == "h" || u.starts_with("hour") {
            ("heure", "hour")
        } else if u.starts_with("sec") || u == "s" {
            ("seconde", "second")
        } else {
            continue;
        };
        let unite = if en { an } else { fr };
        return Some(format!("{n} {unite}{}", if n > 1 { "s" } else { "" }));
    }
    None
}

/// Le paramètre d'une étape : la durée pour un minuteur, sinon le morceau qui la dit.
fn parametre(action: &str, morceau: &str, en: bool) -> String {
    if action == "minuteur" {
        if let Some(d) = duree(morceau, en) {
            return d;
        }
    }
    morceau.to_string()
}

/// Les réponses qui disent « je n'ai rien fait » ou posent une question : ni une réponse ni
/// une action. Pour le banc, c'est une abstention (réponse vide), comme dans la règle du banc.
const NE_REPOND_PAS: &[&str] = &["traduction.langue_non_prise", "ecrire.choisir_modele", "question.preciser"];

/// La commande que Ricuicui exécuterait (« Coupe le son ») : `repondre` n'en rend jamais, `traiter`, que
/// l'appli appelle, si (01/12 : 18 tâches justes étaient comptées comme silences). Une commande à qui il
/// manque une adresse ou une durée n'est pas exécutée par l'appli : rien.
fn commande(a: &pioupiou_jepa::assistant::Assistant, demande: &str, en: bool) -> String {
    let Sortie::Commande(c) = a.traiter(&Entree { demande, peut_demander: true, sans_plan: true, ..Default::default() }) else { return String::new() };
    let adresse = || demande.split_whitespace().any(|m| m.trim_matches(|x: char| !x.is_alphanumeric()).contains('.') || m.starts_with("http"));
    if c == "site.aller" && !adresse() || c == "minuteur" && duree(demande, en).is_none() {
        return String::new();
    }
    format!("{} ({})", vers_banc(&c), parametre(&c, demande, en))
}

fn taches(a: &pioupiou_jepa::assistant::Assistant, demande: &str) -> String {
    let en = pioupiou_jepa::outils::anglais(demande);
    let r = match pl::planifier(&a.aiguilleur, demande) {
        Plan::Suite(etapes) => etapes.iter().map(|e| format!("{} ({})", vers_banc(&e.action), parametre(&e.action, &e.morceau, en))).collect::<Vec<_>>().join("\n"),
        // « Ricuicui ne sait pas faire cette étape » : c'est le « aucune » du banc, seulement si le
        // banc non plus n'a pas cette action ; sinon Pioupiou ne fait rien (abstention).
        Plan::Refus(r @ Refus::Indisponible { .. }) if !dans_le_banc(match &r { Refus::Indisponible { action, .. } => action, _ => "" }) => {
            format!("aucune\n{}", pl::message_refus(&r, en))
        }
        // Pas sûr, rien à traiter, langue non prise, ou question « lequel ? » : rien n'est fait.
        Plan::Refus(_) | Plan::Choisir(_) => String::new(),
        Plan::Une => match a.repondre(demande) {
            Some(r) if NE_REPOND_PAS.contains(&r.action.as_str()) => String::new(),
            Some(r) => format!("{} ({})", vers_banc(&r.action), r.texte),
            None => commande(a, demande, en),
        },
    };
    // 0 abstention (Tony, 03/12) : la meilleure hypothèse du planificateur ; une action que le banc n'a pas
    // et que Ricuicui ne fait pas, c'est « aucune ».
    let r = if r.trim().is_empty() {
        let h = pl::hypothese(&a.aiguilleur, demande);
        let dans: Vec<String> = h.iter().filter(|(x, _, _)| dans_le_banc(x)).map(|(x, m, _)| format!("{} ({})", vers_banc(x), parametre(x, m, en))).collect();
        if dans.is_empty() { "aucune".to_string() } else { dans.join("\n") }
    } else {
        r
    };
    sans_espace_de_milliers(&r)
}

fn main() {
    let (a, version) = charger();
    println!("{}", json!({"pret": true, "nom": "Pioupiou JEPA", "version": version, "architecture": "jepa", "capacites": []}));
    let _ = std::io::stdout().flush();
    for l in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(q) = serde_json::from_str::<Value>(&l) else { continue };
        let s = |k: &str| q.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let demande = s("demande");
        // Un plantage de Pioupiou sur une question rend une réponse vide (notée 0) au lieu
        // d'arrêter l'adaptateur et toutes les questions suivantes.
        let reponse = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if s("epreuve") == "taches" { taches(&a, &demande) } else { a.repondre(&demande).filter(|r| !NE_REPOND_PAS.contains(&r.action.as_str())).map(|r| r.texte).unwrap_or_default() }
        }))
        .unwrap_or_else(|_| {
            eprintln!("Pioupiou a planté sur {} : réponse vide", s("id"));
            String::new()
        });
        println!("{}", json!({"id": s("id"), "reponse": reponse}));
        let _ = std::io::stdout().flush();
    }
}
