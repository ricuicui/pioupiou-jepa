// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le juge du JEPA document (01/12) : ce morceau va-t-il dans le document, ou s'adresse-t-il à
//! l'assistant (« rappelle-moi d'acheter du pain ») ? Un classeur sur le sens JEPA et les mots,
//! appris sur le Mac (`banc_jepa_document apprendre`, 1 908 morceaux inventés). Trop faible pour décider
//! seul (sur 277 morceaux jamais appris : 84/98 apartés arrêtés, 10/179 informations bloquées) : il ne peut que faire taire, jamais faire écrire.

use crate::intentions::ClasseurIntentions;
use crate::modele::{empreinte_sens, sens_installe};
use crate::preentrainement::EncodeurSens;
use std::sync::OnceLock;

/// Sous cette note, le morceau arrête le document (même seuil que le premier juge).
pub const SEUIL: f32 = 0.5;

static POIDS: crate::coffre::Octets = crate::chiffre_octets!("poids/jepa_document.bin");

struct Juge {
    c: ClasseurIntentions,
    encodeur: u64,
}

fn charge() -> Option<&'static Juge> {
    static J: OnceLock<Option<Juge>> = OnceLock::new();
    J.get_or_init(|| {
        // L'empreinte de l'encodeur de l'apprentissage, puis les poids (chiffrés).
        let encodeur = u64::from_le_bytes(POIDS.get(..8)?.try_into().ok()?);
        Some(Juge { c: ClasseurIntentions::depuis_octets(&POIDS[8..]).ok()?, encodeur })
    })
    .as_ref()
}

/// Les poids sont là, et l'encodeur installé est celui de l'apprentissage.
pub fn pret() -> bool {
    static BON: OnceLock<bool> = OnceLock::new();
    let (Some(j), Some(e)) = (charge(), sens_installe()) else { return false };
    *BON.get_or_init(|| empreinte_sens(&e) == j.encodeur)
}

fn note(j: &Juge, t: &str, e: &EncodeurSens) -> f32 {
    let (p, q) = j.c.predire(t, Some(e));
    if p == "doc" { q } else { 1.0 - q }
}

/// Tous les morceaux libres vont dans le document. Sans juge prêt : non, il se tait.
pub fn tout_va(roles: &[(String, String)]) -> bool {
    const LIBRES: &[&str] = &["points", "decisions", "actions", "motif", "motif_car", "motif_de", "probleme", "demande", "fait", "fait_inf", "acte", "objet", "objet2", "experiences", "formations", "competences", "loisirs", "poste", "metier", "evenement"];
    if !pret() {
        return false;
    }
    let (Some(j), Some(e)) = (charge(), sens_installe()) else { return false };
    roles.iter().filter(|r| LIBRES.contains(&r.0.as_str())).all(|(_, v)| {
        note(j, v, &e) >= SEUIL && (!v.contains(", ") || v.split(", ").filter(|x| x.split_whitespace().count() > 1).all(|x| note(j, x, &e) >= SEUIL))
    })
}
