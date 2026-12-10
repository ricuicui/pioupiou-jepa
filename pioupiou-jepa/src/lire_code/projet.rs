// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Un projet logiciel entier demandé (« Développe une application de facturation avec connexion et base de
//! données », « Déploie le site sur un serveur avec HTTPS », « Corrige tous les bugs du logiciel ») : le plan,
//! Pioupiou pose une question pour préciser (une fois), sans se taire ni rendre un plan modèle (10/12, Tony par
//! pioupiou jepa, choix « b » : jamais « je ne sais pas » d'emblée). C'est le JEPA code qui décide : s'il sait écrire
//! la demande comme une fonction, c'est lui qui répond ; sinon il demande par quelle partie commencer, en proposant
//! ses propres assemblages quand l'un d'eux est nommé dans la demande.

use super::extrait::{langage_cible, LANGAGES};
use crate::jepa_code::fonctions::{self as f, combiner as jb};

/// La question du JEPA code pour un projet entier, dans la langue de la demande.
fn question(demande: &str, en: bool, bas: &str) -> Option<(String, String)> {
    // Le JEPA des fonctions sait écrire la demande : à lui de répondre.
    if f::repondre(demande).is_some() {
        return None;
    }
    let langage = langage_cible(bas).and_then(|l| LANGAGES.iter().find(|x| x.0 == l)).map(|x| x.1);
    // Ses propres propositions de première fonction, seulement celles que la demande nomme.
    let idees: Vec<String> = jb::charge_livre()
        .map(|j| (1..=2).flat_map(|n| jb::propositions(j, demande, n, 20)).filter(|(c, _)| jb::nomme(c, demande)).take(3).map(|(c, _)| format!("`{}`", c.recette(None, en).nom)).collect())
        .unwrap_or_default();
    let dans = langage.map_or(String::new(), |l| if en { format!(" in {l}") } else { format!(" en {l}") });
    let exemple = if idees.is_empty() { String::new() } else if en { format!(" For example: {}.", idees.join(", ")) } else { format!(" Par exemple : {}.", idees.join(", ")) };
    let texte = if en {
        format!("A whole project doesn't fit in a single answer. Which part should I start with? Describe the first function to write{dans}: what it receives and what it returns.{exemple}")
    } else {
        format!("Un projet entier ne tient pas en une seule réponse. Par quelle partie commencer ? Décrivez la première fonction à écrire{dans} : ce qu'elle reçoit et ce qu'elle rend.{exemple}")
    };
    Some(("question.preciser".into(), texte))
}

/// La réponse à une demande de projet entier, sinon `None`.
pub fn repondre(demande: &str) -> Option<(String, String)> {
    let b = demande.to_lowercase();
    // Une demande courte, sur une ligne, qui commence par la tâche : jamais une question sur un document joint
    // (banc public documents-086… : un texte qui parle d'appli recevait un plan de projet).
    if demande.contains('\n') || demande.chars().count() > 220 {
        return None;
    }
    let tete: String = b.chars().take(40).collect();
    if !["développe", "developpe", "crée", "cree", "build", "develop", "create", "code", "fais", "réalise", "déploie", "deploie", "deploy", "mets en ligne", "put", "corrige", "fix", "répare", "écris", "ecris", "write"].iter().any(|m| tete.contains(m)) {
        return None;
    }
    let en = crate::jepa_code::fonctions::en_anglais(demande);
    let app = ["application", "app ", "app,", "logiciel complet", "site complet", "complete app", "full app", "web app"].iter().any(|m| b.contains(m)) && ["développe", "developpe", "crée", "build", "develop", "create", "code", "fais", "réalise"].iter().any(|m| b.contains(m));
    let deploie = ["déploie", "deploie", "déployer", "deploy", "mettre en ligne", "mets en ligne", "https", "put online"].iter().any(|m| b.contains(m)) && ["site", "serveur", "server", "website", "app"].iter().any(|m| b.contains(m));
    let bugs = (b.contains("tous les bugs") || b.contains("all the bugs") || b.contains("all bugs") || b.contains("every bug")) && ["corrige", "fix", "répare"].iter().any(|m| b.contains(m));
    if !(deploie || bugs || app) {
        return None;
    }
    question(demande, en, &b)
}

#[cfg(test)]
mod essais {
    #[test]
    fn un_projet_recoit_une_question() {
        let (a, t) = super::repondre("Développe une application complète de facturation en PHP avec connexion et base de données pour SARL Dupont.").unwrap();
        assert_eq!(a, "question.preciser");
        assert!(t.contains("PHP") && t.contains('?'), "{t}");
        let (a, t) = super::repondre("Deploy Garage Leroy's website to a server and set up HTTPS.").unwrap();
        assert_eq!(a, "question.preciser");
        assert!(t.starts_with("A whole project"), "{t}");
        assert!(super::repondre("Corrige tous les bugs du logiciel de Pharmacie Roux.").is_some());
        assert!(super::repondre("Quelle heure est-il ?").is_none());
        assert!(super::repondre("How many people can the app hold according to this document?\n\nThe new app was created in 2024 for 23 people.").is_none());
    }
}
