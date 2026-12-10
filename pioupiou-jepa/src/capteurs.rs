// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les capteurs (04/12, session « Pioupiou JEPA : architecture ») : pour chaque demande, quelle méthode a répondu,
//! si c'est un JEPA, une règle, la prudence ou un contrôle, et le temps pris. Lus par la page « Capteurs » de jojo.
//!
//! - Éteints par défaut : rien n'est noté, rien n'est écrit, aucun coût.
//! - `PIOUPIOU_CAPTEURS=<nom>` (ex. `public`) : une ligne JSON par demande dans
//!   `~/Library/Application Support/ricuicui/capteurs/<nom>.jsonl` (`1` → `pioupiou.jsonl`).
//! - Le texte de la demande n'est jamais écrit (le banc secret n'est jamais lu) : seulement la méthode, sa sorte,
//!   l'action rendue, les contrôles qui ont changé la réponse, la durée, et l'empreinte de la demande (FNV-1a 64 bits
//!   de son texte, en hexadécimal, 06/12) : on retrouve ainsi une demande d'un banc public, sans rien révéler des autres.
//! - Optimisés (06/12) : une marque garde l'empreinte du texte rendu, pas une copie ; le fichier reste ouvert.
//!
//! Comment la méthode est trouvée : chaque méthode qui produit une réponse la note (`noter`). À la sortie de la demande
//! la plus extérieure (`repondre` ou `traiter`), la gagnante est la dernière notée dont le texte est celui rendu avant
//! les contrôles ; sinon la dernière de même action ; sinon « inconnue ».

use crate::assistant::Reponse;
use std::cell::RefCell;
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Qui a décidé de répondre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    /// L'aiguilleur ou un JEPA spécialisé a choisi.
    Jepa,
    /// Une règle (mots, forme, seuil écrits à la main), sans décision d'un JEPA.
    Regle,
    /// La prudence (refus, conseils) : l'exception voulue par Tony.
    Prudence,
    /// Un contrôle de sortie (`controle.rs`).
    Controle,
}

impl Sorte {
    pub fn nom(self) -> &'static str {
        match self {
            Sorte::Jepa => "jepa",
            Sorte::Regle => "regle",
            Sorte::Prudence => "prudence",
            Sorte::Controle => "controle",
        }
    }
}

struct Marque {
    methode: String,
    sorte: Sorte,
    action: String,
    /// L'empreinte du texte rendu (pas de copie du texte).
    texte: u64,
    /// Une marque de secours : gagne seulement si aucune autre méthode n'a rendu ce texte.
    faible: bool,
}

#[derive(Default)]
struct Etat {
    profondeur: usize,
    debut: Option<Instant>,
    marques: Vec<Marque>,
    controles: Vec<String>,
    /// L'empreinte de la demande la plus extérieure.
    demande: u64,
}

/// FNV-1a sur 64 bits : stable d'une version à l'autre (pas le hachage de la bibliothèque standard).
pub fn empreinte(t: &str) -> u64 {
    t.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

thread_local! {
    static ETAT: RefCell<Etat> = RefCell::new(Etat::default());
}

/// Le fichier où écrire, si les capteurs sont allumés.
fn fichier() -> Option<&'static std::path::PathBuf> {
    static F: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    F.get_or_init(|| {
        let nom = std::env::var("PIOUPIOU_CAPTEURS").ok()?.trim().to_string();
        if nom.is_empty() || nom == "0" {
            return None;
        }
        let nom = if nom == "1" { "pioupiou".to_string() } else { nom.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect() };
        Some(dossier()?.join(format!("{nom}.jsonl")))
    })
    .as_ref()
}

/// `~/Library/Application Support/ricuicui/capteurs` (le dossier partagé du dev et de la 0.9).
pub fn dossier() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/ricuicui/capteurs"))
}

/// Les capteurs sont-ils allumés ?
pub fn actifs() -> bool {
    fichier().is_some()
}

/// Une méthode a produit cette réponse.
pub fn noter(methode: &str, sorte: Sorte, r: &Reponse) {
    if !actifs() {
        return;
    }
    ETAT.with_borrow_mut(|e| e.marques.push(Marque { methode: methode.to_string(), sorte, action: r.action.clone(), texte: empreinte(&r.texte), faible: false }));
}

/// Une marque de secours, pour un chemin qui n'a pas de capteur plus précis.
pub fn noter_faible(methode: &str, sorte: Sorte, r: &Reponse) {
    if !actifs() {
        return;
    }
    ETAT.with_borrow_mut(|e| e.marques.push(Marque { methode: methode.to_string(), sorte, action: r.action.clone(), texte: empreinte(&r.texte), faible: true }));
}

/// `noter` sur une réponse possible ; la rend telle quelle (pour les chaînes `or_else`).
pub fn note(methode: &str, sorte: Sorte, r: Option<Reponse>) -> Option<Reponse> {
    if let Some(x) = &r {
        noter(methode, sorte, x);
    }
    r
}

/// Un outil de la table (`appels.rs`) : noté « outil.<nom> » (le nom n'est composé que si les capteurs sont allumés).
pub fn noter_outil(nom: &str, sorte: Sorte, r: &Reponse) {
    if actifs() {
        noter(&format!("outil.{nom}"), sorte, r);
    }
}

/// `noter_outil` sur une réponse possible.
pub fn note_outil(nom: &str, sorte: Sorte, r: Option<Reponse>) -> Option<Reponse> {
    if let Some(x) = &r {
        noter_outil(nom, sorte, x);
    }
    r
}

/// Un contrôle de sortie a changé la réponse.
pub fn controle(nom: &str, avant: &Reponse, apres: &Reponse) {
    if !actifs() || (avant.texte == apres.texte && avant.action == apres.action) {
        return;
    }
    ETAT.with_borrow_mut(|e| e.controles.push(nom.to_string()));
}

/// Entrée dans `repondre` ou `traiter` pour `demande`. `true` : la demande la plus extérieure (à fermer par `fermer`).
pub fn ouvrir(demande: &str) -> bool {
    if !actifs() {
        return false;
    }
    ETAT.with_borrow_mut(|e| {
        e.profondeur += 1;
        if e.profondeur == 1 {
            e.debut = Some(Instant::now());
            e.marques.clear();
            e.controles.clear();
            e.demande = empreinte(demande);
            true
        } else {
            false
        }
    })
}

/// Sortie de `repondre` ou `traiter`. `avant` : la réponse avant les contrôles ; `rendue` : celle qui part.
pub fn fermer(exterieure: bool, entree: &str, avant: Option<&Reponse>, rendue: Option<&Reponse>) {
    if !actifs() {
        return;
    }
    let ligne = ETAT.with_borrow_mut(|e| {
        e.profondeur = e.profondeur.saturating_sub(1);
        if !exterieure {
            return None;
        }
        let ms = e.debut.take().map_or(0.0, |d| d.elapsed().as_secs_f64() * 1000.0);
        let cible = avant.or(rendue);
        let gagnante = cible.and_then(|c| {
            let h = empreinte(&c.texte);
            let par = |faible: bool| e.marques.iter().rev().find(move |m| m.faible == faible && m.texte == h);
            par(false).or_else(|| par(true)).or_else(|| e.marques.iter().rev().find(|m| !m.faible && m.action == c.action)).or_else(|| e.marques.iter().rev().find(|m| m.action == c.action))
        });
        let (methode, sorte) = match (cible, gagnante) {
            (None, _) => ("silence".to_string(), "silence"),
            (Some(_), Some(m)) => (m.methode.clone(), m.sorte.nom()),
            (Some(_), None) => ("inconnue".to_string(), "inconnue"),
        };
        let action = rendue.map_or(String::new(), |r| r.action.clone());
        let controles = e.controles.iter().map(|c| format!("\"{}\"", echapper(c))).collect::<Vec<_>>().join(",");
        let quand = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        Some(format!(
            "{{\"quand\":{quand},\"entree\":\"{entree}\",\"demande\":\"{:016x}\",\"methode\":\"{}\",\"sorte\":\"{sorte}\",\"action\":\"{}\",\"controles\":[{controles}],\"ms\":{ms:.1}}}\n",
            e.demande,
            echapper(&methode),
            echapper(&action)
        ))
    });
    if let (Some(l), Some(o)) = (ligne, sortie()) {
        if let Ok(mut o) = o.lock() {
            let _ = o.write_all(l.as_bytes());
        }
    }
}

/// Le fichier des capteurs, ouvert une fois (ajout en fin) ; `None` s'il ne s'ouvre pas.
fn sortie() -> Option<&'static Mutex<std::fs::File>> {
    static O: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();
    O.get_or_init(|| {
        let f = fichier()?;
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        std::fs::OpenOptions::new().create(true).append(true).open(f).ok().map(Mutex::new)
    })
    .as_ref()
}

fn echapper(t: &str) -> String {
    t.chars().flat_map(|c| match c {
        '"' => vec!['\\', '"'],
        '\\' => vec!['\\', '\\'],
        c if (c as u32) < 0x20 => vec![' '],
        c => vec![c],
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eteints_par_defaut_rien_n_est_note() {
        if actifs() {
            return;
        }
        assert!(!ouvrir("demande"));
        noter("x", Sorte::Regle, &Reponse { action: "a".into(), texte: "t".into() });
        ETAT.with_borrow(|e| assert!(e.marques.is_empty()));
    }

    #[test]
    fn empreinte_stable() {
        assert_eq!(empreinte(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(empreinte("a"), 0xaf63_dc4c_8601_ec8c);
        assert_ne!(empreinte("bonjour"), empreinte("Bonjour"));
    }

    #[test]
    fn echappement_json() {
        assert_eq!(echapper("a\"b\\c\nd"), "a\\\"b\\\\c d");
    }
}
