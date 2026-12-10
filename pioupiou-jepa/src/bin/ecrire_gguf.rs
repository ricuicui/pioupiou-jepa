// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Écrit les poids de Pioupiou JEPA dans un fichier GGUF v3 (en clair, voir src/gguf.rs).
//!
//!   cargo run --release --bin ecrire_gguf -- --empreintes empreintes-poids.txt --sortie pioupiou-jepa-1.8.gguf
//!       les 60 fichiers livrés (liste et empreintes : empreintes-poids.txt) et les 12 poids
//!       intégrés au programme, lus dans ce dossier et déchiffrés.
//!   cargo run --release --bin ecrire_gguf -- --depuis ancien.gguf --sortie nouveau.gguf --licence Apache-2.0
//!       réécrit un GGUF avec une autre licence (mêmes tenseurs, rien à déchiffrer) ;
//!       `--morceaux 2` le coupe en deux fichiers (…-00001-of-00002.gguf), moins de 2 Go chacun pour GitHub.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[path = "../gguf.rs"]
mod gguf;
use gguf::{Gguf, Valeur};

/// Les poids intégrés au programme à la compilation (`include_bytes!` / `chiffre_octets!`).
pub const INTEGRES: [&str; 11] = [
    "poids/appris.bin",
    "poids/prudence.bin",
    "poids/prudence_familles.bin",
    "poids/prudence_deguisees.bin",
    "poids/jepa_action.bin",
    "poids/jepa_securite.bin",
    "poids/jepa_securite_clic.bin",
    "poids/jepa_securite_consignes.bin",
    "poids/jepa_securite_victimes.bin",
    "poids/ecrivain_scene.bin",
    "poids/jepa_document.bin",
];

fn arg(args: &[String], nom: &str) -> Option<String> {
    args.iter().position(|a| a == nom).and_then(|i| args.get(i + 1).cloned())
}

fn meta_de_base(licence: &str) -> BTreeMap<String, Valeur> {
    let t = |s: &str| Valeur::Texte(s.into());
    BTreeMap::from([
        ("general.name".into(), t("Pioupiou JEPA")),
        ("general.version".into(), t("1.8.0")),
        ("general.author".into(), t("Tony dev web")),
        ("general.license".into(), t(licence)),
        ("general.description".into(), t("Pioupiou JEPA 1.8 : modèle JEPA (prédit le sens, pas le mot suivant), sur processeur. Chaque tenseur est un fichier de poids, en octets ; le moteur Rust fourni les lit.")),
        ("general.file_type".into(), Valeur::U32(0)),
        (format!("{}.integres", gguf::ARCHITECTURE), Valeur::Textes(INTEGRES.iter().map(|s| s.to_string()).collect())),
    ])
}

fn depuis_coffre(racine: &Path, empreintes: &Path, sortie: &Path, licence: &str) -> Result<String, String> {
    let liste = std::fs::read_to_string(empreintes).map_err(|e| format!("{} : {e}", empreintes.display()))?;
    let mut livres: Vec<(String, String)> = liste
        .lines()
        .filter_map(|l| l.split_once("  ").map(|(h, c)| (c.trim().to_string(), h.trim().to_string())))
        .collect();
    if livres.len() != 60 {
        return Err(format!("{} fichiers dans {}, 60 attendus", livres.len(), empreintes.display()));
    }
    livres.sort();
    let mut noms: Vec<String> = livres.iter().map(|l| l.0.clone()).collect();
    for i in INTEGRES {
        if !noms.iter().any(|n| n == i) {
            noms.push(i.to_string());
        }
    }
    let clair = |nom: &str| -> Result<Vec<u8>, String> {
        let brut = std::fs::read(racine.join(nom)).map_err(|e| format!("{nom} : {e}"))?;
        if let Some((_, h)) = livres.iter().find(|l| l.0 == nom)
            && &gguf::sha256(&brut) != h
        {
            return Err(format!("{nom} : ce n'est pas le fichier livré en 1.8 (empreinte différente)"));
        }
        Ok(pioupiou_jepa::coffre::ouvrir(&brut).map_err(|e| format!("{nom} : {e}"))?.into_owned())
    };
    // Premier passage : tailles et empreintes en clair (rien n'est gardé en mémoire).
    let mut fichiers = Vec::new();
    let mut sha = Vec::new();
    for n in &noms {
        let o = clair(n)?;
        fichiers.push((n.clone(), o.len() as u64));
        sha.push(gguf::sha256(&o));
    }
    gguf::ecrire(sortie, meta_de_base(licence), &fichiers, &sha, |i| clair(&noms[i]))?;
    let total: u64 = fichiers.iter().map(|f| f.1).sum();
    Ok(format!("{} tenseurs ({} livrés + {} intégrés), {:.2} Go en clair", fichiers.len(), livres.len(), fichiers.len() - livres.len(), total as f64 / 1e9))
}

/// Réécrit le GGUF (un ou plusieurs morceaux) avec une autre licence, en `morceaux` fichiers de tailles
/// proches : `<sortie>` si 1, sinon `<sortie sans .gguf>-00001-of-0000N.gguf`… (GitHub refuse plus de 2 Go par fichier).
fn depuis_gguf(ancien: &Path, sortie: &Path, licence: &str, morceaux: usize, retirer: &[String]) -> Result<String, String> {
    let sources: Vec<Gguf> = gguf::trouver(ancien).iter().map(|p| Gguf::ouvrir(p)).collect::<Result<_, _>>()?;
    let premier = sources.first().ok_or_else(|| format!("aucun GGUF trouvé : {}", ancien.display()))?;
    let mut meta = premier.meta.clone();
    meta.insert("general.license".into(), Valeur::Texte(licence.into()));
    meta.remove("split.no");
    meta.remove("split.count");
    // Les poids retirés (`--retirer a,b`) sortent aussi de la liste des poids intégrés.
    let cle_integres = format!("{}.integres", gguf::ARCHITECTURE);
    if let Some(Valeur::Textes(l)) = meta.get_mut(&cle_integres) {
        l.retain(|n| !retirer.contains(n));
    }
    // (morceau source, nom, taille, empreinte) de chaque tenseur, dans l'ordre.
    let mut tous = Vec::new();
    for (s, g) in sources.iter().enumerate() {
        let noms = g.textes(&format!("{}.fichiers", gguf::ARCHITECTURE));
        let sha = g.textes(&format!("{}.sha256", gguf::ARCHITECTURE));
        for t in g.tenseurs.iter().filter(|t| !retirer.contains(&t.nom)) {
            let i = noms.iter().position(|n| *n == t.nom).ok_or_else(|| format!("{} : sans empreinte", t.nom))?;
            tous.push((s, t.nom.clone(), t.taille, sha[i].clone()));
        }
    }
    let total: u64 = tous.iter().map(|t| t.2).sum();
    let cible = total.div_ceil(morceaux.max(1) as u64);
    let mut groupes: Vec<Vec<usize>> = vec![Vec::new()];
    let mut dans = 0u64;
    for (i, t) in tous.iter().enumerate() {
        if dans > 0 && dans + t.2 > cible && groupes.len() < morceaux {
            groupes.push(Vec::new());
            dans = 0;
        }
        groupes.last_mut().unwrap().push(i);
        dans += t.2;
    }
    let n = groupes.len();
    let base = sortie.with_extension("");
    let mut ecrits = Vec::new();
    for (k, g) in groupes.iter().enumerate() {
        let chemin = if n == 1 { sortie.to_path_buf() } else { base.with_file_name(gguf::nom_morceau(&base.file_name().unwrap().to_string_lossy(), k + 1, n)) };
        let mut m = meta.clone();
        if n > 1 {
            m.insert("split.no".into(), Valeur::U32(k as u32));
            m.insert("split.count".into(), Valeur::U32(n as u32));
        }
        let fichiers: Vec<(String, u64)> = g.iter().map(|&i| (tous[i].1.clone(), tous[i].2)).collect();
        let sha: Vec<String> = g.iter().map(|&i| tous[i].3.clone()).collect();
        gguf::ecrire(&chemin, m, &fichiers, &sha, |j| sources[tous[g[j]].0].lire(&tous[g[j]].1))?;
        let taille = std::fs::metadata(&chemin).map(|x| x.len()).unwrap_or(0);
        ecrits.push(format!("{} ({} tenseurs, {:.2} Go)", chemin.display(), g.len(), taille as f64 / 1e9));
    }
    Ok(format!("licence « {licence} »\n  {}", ecrits.join("\n  ")))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(sortie) = arg(&args, "--sortie").map(PathBuf::from) else {
        eprintln!("usage : ecrire_gguf --empreintes <empreintes-poids.txt> --sortie <fichier.gguf> [--racine <dossier>] [--licence <nom>]\n        ecrire_gguf --depuis <ancien.gguf> --sortie <nouveau.gguf> --licence <nom> [--morceaux N] [--retirer chemin1,chemin2]");
        return ExitCode::from(2);
    };
    let licence = arg(&args, "--licence").unwrap_or_else(|| "à choisir".into());
    let r = if let Some(a) = arg(&args, "--depuis") {
        let morceaux = arg(&args, "--morceaux").and_then(|m| m.parse().ok()).unwrap_or(1);
        let retirer: Vec<String> = arg(&args, "--retirer").map(|r| r.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
        depuis_gguf(Path::new(&a), &sortie, &licence, morceaux, &retirer)
    } else {
        let racine = arg(&args, "--racine").map(PathBuf::from).unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
        match arg(&args, "--empreintes") {
            Some(e) => depuis_coffre(&racine, Path::new(&e), &sortie, &licence),
            None => Err("--empreintes manquant".into()),
        }
    };
    match r {
        Ok(m) => {
            println!("✔ {} : {m}", sortie.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("✖ {e}");
            ExitCode::FAILURE
        }
    }
}
