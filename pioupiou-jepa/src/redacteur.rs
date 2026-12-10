// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Rédacteur guidé par le JEPA : écrit une lettre phrase par phrase.
//!
//! 1. L'extracteur relève les champs de la demande (montant, facture, nom…).
//! 2. À chaque pas, le prédicteur JEPA prévoit le **sens** de la phrase suivante à partir
//!    de la demande et de la dernière phrase écrite.
//! 3. Le rédacteur choisit, dans sa banque de phrases (apprises sur les lettres
//!    d'entraînement, champs remplacés par `{champ}`), celle dont le sens est le plus
//!    proche, et la remplit avec les champs **recopiés tels quels** depuis la demande.
//! 4. Il s'arrête sur une phrase de fin (formule de politesse).

use std::collections::{BTreeMap, HashSet};

use serde_json::Value;

use crate::extracteur::Extracteur;
use crate::jeu::champs_du_gabarit;
use crate::modele::{Modele, Paire, cosinus, paires};

#[derive(Clone, Debug)]
pub struct Phrase {
    pub langue: String,
    pub gabarit: String,
    pub champs: Vec<String>,
    /// Dernière phrase d'une lettre (formule de politesse).
    pub finale: bool,
    pub modele: String,
    /// Des phrases réelles de l'entraînement : c'est leur sens moyen qu'on compare à la
    /// prédiction (un nom jamais vu ne fausse pas la comparaison).
    pub exemples: Vec<String>,
}

/// Remplace les valeurs des champs par `{champ}` (les plus longues d'abord).
pub fn en_gabarit(phrase: &str, champs: &BTreeMap<String, String>) -> String {
    let mut ordre: Vec<(&String, &String)> = champs.iter().collect();
    ordre.sort_by_key(|(_, v)| std::cmp::Reverse(v.chars().count()));
    let mut s = phrase.to_string();
    for (k, v) in ordre {
        if !v.is_empty() {
            s = s.replace(v.as_str(), &format!("{{{k}}}"));
        }
    }
    s
}

/// Ce que lit le JEPA : les champs remplacés par leur nom, et tous les noms de personne
/// ou de société par `{nom}`. Il apprend la structure d'une lettre, pas les valeurs.
pub fn masquer(texte: &str, champs: &BTreeMap<String, String>) -> String {
    let mut g = en_gabarit(texte, champs);
    for role in ["personne", "client", "destinataire"] {
        g = g.replace(&format!("{{{role}}}"), "{nom}");
    }
    g
}

fn champs_de(l: &Value) -> BTreeMap<String, String> {
    l["champs"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()
}

/// Les paires JEPA « suivante », champs masqués avec ceux de leur lettre.
pub fn paires_masquees(jepa: &[Value], lettres: &[Value]) -> Vec<Paire> {
    let par_id: std::collections::HashMap<&str, BTreeMap<String, String>> =
        lettres.iter().filter_map(|l| Some((l["id"].as_str()?, champs_de(l)))).collect();
    paires(jepa)
        .into_iter()
        .filter_map(|p| {
            let c = par_id.get(p.lettre.as_str())?;
            Some(Paire { demande: masquer(&p.demande, c), derniere: masquer(&p.derniere, c), cible: masquer(&p.cible, c), lettre: p.lettre })
        })
        .collect()
}

fn remplir(gabarit: &str, champs: &BTreeMap<String, String>) -> String {
    let mut s = gabarit.to_string();
    for (k, v) in champs {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

/// Français ou anglais, d'après quelques mots courants.
pub fn langue(texte: &str) -> &'static str {
    const FR: &[&str] = &["le", "la", "les", "de", "du", "des", "pour", "à", "une", "un", "et", "sa", "sur", "fais", "écris"];
    const EN: &[&str] = &["the", "of", "for", "to", "a", "an", "and", "on", "at", "write", "dated", "issued"];
    let mots: Vec<String> = texte.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(String::from).collect();
    let compte = |l: &[&str]| mots.iter().filter(|m| l.contains(&m.as_str())).count();
    if compte(EN) > compte(FR) { "en" } else { "fr" }
}

/// Écart de sens (cosinus) en dessous duquel deux phrases sont des variantes.
const ECART_SENS: f32 = 0.15;

/// Le sens d'une phrase de la banque : son gabarit, noms ramenés à `{nom}`.
fn sens_masque(m: &Modele, p: &Phrase) -> Vec<f32> {
    let mut g = p.gabarit.clone();
    for role in ["personne", "client", "destinataire"] {
        g = g.replace(&format!("{{{role}}}"), "{nom}");
    }
    m.cible.encoder(&g)
}

pub struct Redacteur {
    pub banque: Vec<Phrase>,
}

impl Redacteur {
    /// Construit la banque de phrases depuis les lettres d'entraînement (`redacteur/*.jsonl`).
    pub fn depuis(lettres: &[Value]) -> Self {
        let mut vues = HashSet::new();
        let mut banque = Vec::new();
        for l in lettres {
            let champs: BTreeMap<String, String> = l["champs"].as_object().into_iter().flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
            let phrases = l["phrases"].as_array().cloned().unwrap_or_default();
            for (i, p) in phrases.iter().enumerate() {
                let Some(p) = p.as_str() else { continue };
                let gabarit = en_gabarit(p, &champs);
                let langue = l["langue"].as_str().unwrap_or("fr").to_string();
                let finale = i + 1 == phrases.len();
                if let Some(b) = banque.iter_mut().find(|b: &&mut Phrase| b.langue == langue && b.gabarit == gabarit && b.finale == finale) {
                    if b.exemples.len() < 20 {
                        b.exemples.push(p.to_string());
                    }
                } else if vues.insert((langue.clone(), gabarit.clone(), finale)) {
                    banque.push(Phrase {
                        champs: champs_du_gabarit(&gabarit).into_iter().map(String::from).collect(),
                        langue, gabarit, finale,
                        modele: l["modele"].as_str().unwrap_or("").to_string(),
                        exemples: vec![p.to_string()],
                    });
                }
            }
        }
        Redacteur { banque }
    }

    /// Écrit la lettre demandée ; renvoie ses phrases et les champs utilisés.
    pub fn ecrire(&self, m: &Modele, x: &Extracteur, demande: &str) -> (Vec<String>, BTreeMap<String, String>) {
        let champs = x.extraire(demande);
        // Seuls les champs trouvés sous leur propre rôle comptent pour la préférence.
        let trouves = x.extraire_brut(demande);
        let l = langue(demande);
        let mut phrases: Vec<String> = Vec::new();
        let mut utilisees: HashSet<usize> = HashSet::new();
        let mut ecrits: HashSet<String> = HashSet::new();
        for _ in 0..8 {
            let derniere = phrases.last().map(String::as_str).unwrap_or(demande);
            let sens = m.predire(&masquer(demande, &champs), &masquer(derniere, &champs));
            let candidats: Vec<(f32, usize, usize)> = self.banque.iter().enumerate()
                .filter(|(i, p)| p.langue == l && !utilisees.contains(i) && p.champs.iter().all(|c| champs.contains_key(c)))
                .map(|(i, p)| {
                    let nouveaux = p.champs.iter().filter(|c| trouves.contains_key(*c) && !ecrits.contains(c.as_str())).count();
                    (cosinus(&sens, &sens_masque(m, p)), nouveaux, i)
                })
                .collect();
            // Le JEPA choisit le sens ; parmi les phrases de sens presque aussi proche, on
            // prend celle qui recopie le plus de champs pas encore écrits.
            let meilleur = candidats.iter().map(|c| c.0).fold(f32::MIN, f32::max);
            let choix = candidats.into_iter()
                .filter(|c| c.0 >= meilleur - ECART_SENS)
                .max_by(|a, b| a.1.cmp(&b.1).then(a.0.total_cmp(&b.0)))
                .map(|(s, _, i)| (s, i, remplir(&self.banque[i].gabarit, &champs)));
            let Some((_, i, texte)) = choix else { break };
            ecrits.extend(self.banque[i].champs.iter().cloned());
            // Une formule d'appel déjà écrite ne revient pas, même sous une autre variante.
            utilisees.extend(self.banque.iter().enumerate().filter(|(_, p)| p.gabarit == self.banque[i].gabarit).map(|(j, _)| j));
            utilisees.insert(i);
            phrases.push(texte);
            if self.banque[i].finale {
                break;
            }
        }
        (phrases, champs)
    }
}

/// Annuler, reporter, refuser, être absent : le contraire de confirmer ou de proposer.
pub fn annule_ou_reporte(demande: &str) -> bool {
    const DEBUTS: &[&str] = &["annul", "décal", "decal", "repouss", "déplac", "deplac", "refus", "déclin", "declin", "cancel", "postpon", "reschedul", "empêch", "empech"];
    const MOTS: &[&str] = &["reporter", "reporte", "reportez", "report", "reporté", "reportée", "absence", "absent", "absente"];
    demande.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|m| DEBUTS.iter().any(|d| m.starts_with(d)) || MOTS.contains(&m))
}

/// La demande veut-elle une lettre de cette sorte ? Le rédacteur appris ne connaît que quatre
/// sortes de lettres, et prenait la plus proche même quand la demande disait le contraire
/// (« annuler le rendez-vous » → « je vous propose un rendez-vous », « la réunion du 14 mars » →
/// « votre commande vous sera livrée », 30/11). Il faut un mot de la sorte, et aucun mot contraire.
pub fn sorte_voulue(demande: &str, sorte: &str) -> bool {
    let bas = demande.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let debut = |d: &[&str]| mots.iter().any(|m| d.iter().any(|x| m.starts_with(x)));
    let mot = |d: &[&str]| mots.iter().any(|m| d.contains(m));
    let contraire = annule_ou_reporte(demande);
    match sorte {
        "commande" => !contraire && (mot(&["commande", "commandes", "order", "orders"]) || debut(&["confirm"]) && debut(&["livr", "deliver"])),
        "rendez_vous" => {
            !contraire
                && !debut(&["confirm"])
                && (bas.contains("rendez-vous") || bas.contains("rendez vous") || mot(&["rdv", "appointment", "meeting", "meet", "rencontre", "rencontrer", "disponible", "créneau", "available"]))
        }
        "relance" => debut(&["relanc", "rappel", "impay", "factur", "remind", "chas", "unpaid", "overdue", "invoice"]),
        "remerciement" => debut(&["remerci", "merci", "thank", "gratitude"]),
        _ => true,
    }
}

impl Redacteur {
    /// Chaque phrase écrite qui porte autre chose qu'un nom vient d'une sorte de lettre voulue.
    pub fn convient(&self, demande: &str, phrases: &[String], champs: &BTreeMap<String, String>) -> bool {
        phrases.iter().all(|t| {
            let mut sortes = self.banque.iter().filter(|p| {
                p.champs.iter().any(|c| !matches!(c.as_str(), "client" | "personne" | "destinataire")) && p.champs.iter().all(|c| champs.contains_key(c)) && remplir(&p.gabarit, champs) == *t
            }).peekable();
            sortes.peek().is_none() || sortes.any(|p| sorte_voulue(demande, &p.modele))
        })
    }
}

/// Mesures sur des lettres de référence : (lettres fidèles, bon type de lettre,
/// lettres complètes : autant de phrases que la référence, de l'appel à la politesse).
pub fn mesurer(r: &Redacteur, m: &Modele, x: &Extracteur, lettres: &[Value]) -> (f64, f64, f64) {
    let (mut fideles, mut bon_type, mut identiques) = (0, 0, 0);
    for l in lettres {
        let demande = l["demande"].as_str().unwrap_or("");
        let attendus: BTreeMap<String, String> = l["champs"].as_object().into_iter().flatten()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
        let reference: Vec<String> = l["phrases"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect();
        let (phrases, _) = r.ecrire(m, x, demande);
        let texte = phrases.join("\n");
        if attendus.values().all(|v| texte.contains(v.as_str())) {
            fideles += 1;
        }
        let modele = l["modele"].as_str().unwrap_or("");
        let types: HashSet<&str> = phrases.iter().filter_map(|p| {
            let g = en_gabarit(p, &attendus);
            r.banque.iter().find(|b| b.gabarit == g && b.champs.len() > 1).map(|b| b.modele.as_str())
        }).collect();
        if types.len() == 1 && types.contains(modele) {
            bon_type += 1;
        }
        if phrases.len() == reference.len() {
            identiques += 1;
        }
    }
    let n = lettres.len().max(1) as f64;
    (fideles as f64 / n, bon_type as f64 / n, identiques as f64 / n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extracteur::{self, Extracteur};
    use crate::jeu::{Options, generer};

    #[test]
    fn gabarit_et_langue() {
        let c = BTreeMap::from([("facture".to_string(), "F-118".to_string()), ("montant".to_string(), "1 240 €".to_string())]);
        assert_eq!(en_gabarit("La facture F-118 de 1 240 € reste impayée.", &c), "La facture {facture} de {montant} reste impayée.");
        assert_eq!(langue("Relance M. Martin pour la facture F-118"), "fr");
        assert_eq!(langue("Chase Mr Smith for invoice F-118 dated 3 May"), "en");
    }

    #[test]
    fn le_redacteur_ecrit_une_lettre_fidele() {
        let jeu = generer(&Options { par_action: 15, par_modele: 60, par_prudence: 2, ..Options::default() });
        let mut m = Modele::new(1);
        m.apprendre(&paires_masquees(&jeu.jepa[0], &jeu.redacteur[0]), 4, 3e-3);
        let x = Extracteur::apprendre(&extracteur::exemples(&jeu.extracteur[0]), 6);
        let r = Redacteur::depuis(&jeu.redacteur[0]);
        assert_eq!(masquer("Relance M. Martin pour F-118.", &BTreeMap::from([("client".into(), "M. Martin".into()), ("facture".into(), "F-118".into())])), "Relance {nom} pour {facture}.");
        let (phrases, _) = r.ecrire(&m, &x, "Relance M. Martin pour la facture F-118 de 1 240 € du 3 octobre.");
        let texte = phrases.join("\n");
        for v in ["M. Martin", "F-118", "1 240 €", "3 octobre"] {
            assert!(texte.contains(v), "{v} absent de :\n{texte}");
        }
        let (fideles, _, _) = mesurer(&r, &m, &x, &jeu.redacteur[2]);
        assert!(fideles > 0.5, "lettres fidèles : {fideles}");
    }
}

#[cfg(test)]
mod diagnostic {
    use super::*;
    use crate::extracteur::{self, Extracteur};
    use crate::jeu::{Options, generer};

    #[test]
    #[ignore]
    fn lettres_infideles() {
        let jeu = generer(&Options { par_action: 15, par_modele: 60, par_prudence: 2, ..Options::default() });
        let mut m = Modele::new(1);
        m.apprendre(&paires_masquees(&jeu.jepa[0], &jeu.redacteur[0]), 4, 3e-3);
        let x = Extracteur::apprendre(&extracteur::exemples(&jeu.extracteur[0]), 6);
        let r = Redacteur::depuis(&jeu.redacteur[0]);
        let mut n = 0;
        for l in &jeu.redacteur[2] {
            let d = l["demande"].as_str().unwrap();
            let (phrases, champs) = r.ecrire(&m, &x, d);
            let texte = phrases.join(" / ");
            let manquants: Vec<String> = l["champs"].as_object().unwrap().iter()
                .filter(|(_, v)| !texte.contains(v.as_str().unwrap())).map(|(k, v)| format!("{k}={v}")).collect();
            if !manquants.is_empty() && n < 12 {
                n += 1;
                println!("DEMANDE {d}\n  extrait {champs:?}\n  manque {manquants:?}\n  LETTRE {texte}\n");
            }
        }
    }
}

#[cfg(test)]
mod tests_sorte {
    use super::*;

    #[test]
    fn la_lettre_est_de_la_sorte_demandee() {
        assert!(!sorte_voulue("écris un mail à Paul pour annuler le rendez-vous de lundi à 14 h", "rendez_vous"));
        assert!(!sorte_voulue("écris un mail à Paul pour la réunion du 14 mars", "commande"));
        assert!(!sorte_voulue("write an email to cancel my order", "commande"));
        assert!(sorte_voulue("Propose à Paul un rendez-vous mardi à 10 h, au café", "rendez_vous"));
        assert!(sorte_voulue("Mail de confirmation à Durand : 12 chaises pour 240 €, livrés le 3 mars.", "commande"));
        assert!(sorte_voulue("Chase Durand for invoice F-12", "relance"));
        // Toutes les demandes connues restent acceptées.
        for m in crate::jeu::MODELES {
            for (d, _) in m.demandes_fr.iter().chain(m.demandes_en) {
                assert!(sorte_voulue(d, m.id), "{} : {d}", m.id);
            }
        }
    }

    #[test]
    fn jour_et_heure_se_lisent_a_part() {
        use crate::extracteur::heure_apres_jour as h;
        assert_eq!(h("rendez-vous de lundi 14 h."), "rendez-vous de lundi à 14 h.");
        assert_eq!(h("mardi 9h30"), "mardi à 9h30");
        assert_eq!(h("lundi 14 mars à 10 h"), "lundi 14 mars à 10 h");
        assert_eq!(h("lundi 14"), "lundi 14");
        assert_eq!(h("lundi à 14 h"), "lundi à 14 h");
    }
}
