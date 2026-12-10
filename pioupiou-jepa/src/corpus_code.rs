// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le corpus de code de Pioupiou, fait seulement de code déjà présent sur le Mac (aucun
//! téléchargement) : sources Rust de ~/.cargo/registry, bibliothèque Python du système, PEAR
//! (PHP), tests du web (wpt : JavaScript, HTML, CSS), le site et le code de Ricuicui.
//! - Sans doublons : un fichier au contenu déjà vu n'est pris qu'une fois (plusieurs versions
//!   d'une même bibliothèque Rust ont beaucoup de fichiers identiques).
//! - Mesure honnête : les fichiers gardés de côté le sont par paquet entier (toutes les versions
//!   d'une bibliothèque, tout un dossier de wpt), jamais un fichier dont un jumeau est appris.
//! Partagé par `apprendre_code`, `lignes_code` et `banc_comprendre`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

const EXTENSIONS: &[&str] = &["rs", "py", "php", "sh", "js", "html", "css", "sql"];

/// Un fichier du corpus : chemin, langage (extension), paquet (pour séparer apprentissage et mesure).
pub struct Fichier {
    pub chemin: PathBuf,
    pub langage: String,
    pub paquet: String,
}

fn parcourir(d: &Path, sortie: &mut Vec<PathBuf>) {
    let Ok(l) = std::fs::read_dir(d) else { return };
    let mut entrees: Vec<PathBuf> = l.flatten().map(|e| e.path()).collect();
    entrees.sort();
    for p in entrees {
        if p.is_dir() {
            if !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "target" || n == "node_modules") {
                parcourir(&p, sortie);
            }
        } else if p.extension().is_some_and(|e| EXTENSIONS.contains(&e.to_string_lossy().as_ref())) && std::fs::metadata(&p).is_ok_and(|m| m.len() < 200_000) {
            sortie.push(p);
        }
    }
}

fn empreinte(o: &[u8]) -> u64 {
    o.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Le paquet d'un fichier : la bibliothèque Rust sans sa version, le module Python, les deux
/// premiers dossiers de wpt…
fn paquet(racine: &Path, nom: &str, p: &Path, profondeur: usize) -> String {
    let rel = p.strip_prefix(racine).unwrap_or(p);
    let parties: Vec<String> = rel.components().take(profondeur).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let mut s = parties.join("/");
    if nom == "cargo" {
        // « registre/serde-1.0.200/src/… » → « serde » : toutes les versions ensemble.
        s = rel.components().nth(1).map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(i) = s.rfind(|c: char| c == '-').filter(|&i| s[i + 1..].starts_with(|c: char| c.is_ascii_digit())) {
            s.truncate(i);
        }
    }
    format!("{nom}:{s}")
}

/// Les fichiers du corpus, sans doublons, dans un ordre fixe.
pub fn fichiers() -> Vec<Fichier> {
    let maison = std::env::var("HOME").unwrap_or_default();
    let m = Path::new(&maison);
    let sources: Vec<(PathBuf, &str, usize)> = vec![
        (m.join(".cargo/registry/src"), "cargo", 0),
        (PathBuf::from("/Library/Developer/CommandLineTools/Library/Frameworks/Python3.framework/Versions/3.9/lib/python3.9"), "python", 1),
        (PathBuf::from("/opt/homebrew/share/pear"), "pear", 1),
        (m.join("Developpement/wpt"), "wpt", 2),
        (m.join("Developpement/ricuicui-site/site"), "site", 1),
        (m.join("Developpement/ricuicui/src"), "ricuicui", 0),
    ];
    let mut vus: HashSet<u64> = HashSet::new();
    let mut tous: Vec<Fichier> = Vec::new();
    for (racine, nom, prof) in &sources {
        let mut f = Vec::new();
        parcourir(racine, &mut f);
        for p in f {
            let Ok(o) = std::fs::read(&p) else { continue };
            if !vus.insert(empreinte(&o)) {
                continue; // doublon exact
            }
            let langage = p.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
            tous.push(Fichier { paquet: paquet(racine, nom, &p, *prof), chemin: p, langage });
        }
    }
    // Équilibre entre langages : le Rust et le HTML sont pris un sur n (le reste en entier).
    let plafonds = [("rs", 4000usize), ("html", 3000)];
    let mut sortie = Vec::new();
    for l in EXTENSIONS {
        let du_langage: Vec<Fichier> = tous.iter().filter(|f| f.langage == *l).map(|f| Fichier { chemin: f.chemin.clone(), langage: f.langage.clone(), paquet: f.paquet.clone() }).collect();
        let plafond = plafonds.iter().find(|(x, _)| x == l).map_or(usize::MAX, |(_, n)| *n);
        let pas = du_langage.len().div_ceil(plafond).max(1);
        sortie.extend(du_langage.into_iter().step_by(pas));
    }
    sortie
}

/// Ce paquet est-il gardé de côté pour la mesure (environ un sur vingt) ?
pub fn garde(paquet: &str) -> bool {
    empreinte(paquet.as_bytes()) % 20 == 7
}

/// Les lignes utiles d'un code : sans les lignes vides ni celles faites seulement de signes, sans
/// les très longues.
pub fn lignes(texte: &str) -> Vec<String> {
    texte.lines().map(str::trim).filter(|l| l.len() >= 3 && l.len() <= 160 && l.chars().any(char::is_alphanumeric)).map(String::from).collect()
}

/// Le contexte d'une ligne : les deux lignes d'avant.
pub fn contexte(l: &[String], i: usize) -> String {
    l[i.saturating_sub(2)..i].join(" ⏎ ")
}
