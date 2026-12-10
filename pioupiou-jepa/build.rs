// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Compilation de Pioupiou JEPA 1.8 (version open source) :
//! 1. lit les tâches de l'aiguilleur (`taches/*.txt`, une famille par fichier, dans l'ordre des
//!    noms) et en fait le tableau `ACTIONS` inclus par `src/jeu.rs` ;
//! 2. sort du GGUF les poids intégrés au programme (`pioupiou-jepa.integres` : appris.bin,
//!    prudence, JEPA action, sécurité, graine, document…) dans `$OUT_DIR/integres/` ;
//! 3. copie dans `$OUT_DIR/inclus/` les textes et tables cités par `chiffre_texte!` /
//!    `chiffre_octets!`, en clair (la version open source n'a ni clé ni secret).
//!
//! Le GGUF (un ou plusieurs morceaux) est cherché dans `PIOUPIOU_GGUF`, sinon à côté de ce dossier
//! (`../pioupiou-jepa-1.8*.gguf`).

#[path = "src/gguf.rs"]
#[allow(dead_code)]
mod gguf;

/// Les morceaux du GGUF : `PIOUPIOU_GGUF` (fichier ou dossier), sinon ceux à côté de ce dossier.
fn morceaux_gguf() -> Vec<std::path::PathBuf> {
    let depart: std::path::PathBuf = std::env::var_os("PIOUPIOU_GGUF").map(Into::into).unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".."));
    gguf::trouver(&depart)
}

/// Sort les poids intégrés du GGUF dans `$OUT_DIR/integres/`.
fn sortir_integres() -> std::path::PathBuf {
    println!("cargo:rerun-if-env-changed=PIOUPIOU_GGUF");
    let morceaux = morceaux_gguf();
    assert!(!morceaux.is_empty(), "Le GGUF de Pioupiou est nécessaire pour compiler : mettez les fichiers pioupiou-jepa-1.8*.gguf à côté de ce dossier, ou donnez leur chemin dans PIOUPIOU_GGUF.");
    let sortie = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("integres");
    let mut trouves = 0;
    let mut attendus = Vec::new();
    for m in &morceaux {
        println!("cargo:rerun-if-changed={}", m.display());
        let g = gguf::Gguf::ouvrir(m).unwrap_or_else(|e| panic!("{e}"));
        attendus = g.textes("pioupiou-jepa.integres").to_vec();
        trouves += g.deballer(&sortie, |n| attendus.iter().any(|i| i == n)).unwrap_or_else(|e| panic!("{e}"));
    }
    assert!(!attendus.is_empty() && trouves == attendus.len(), "GGUF incomplet : {trouves} poids intégrés sur {}", attendus.len());
    sortie
}

// ——— Tâches de l'aiguilleur ———

/// Une tâche lue dans `taches/*.txt`.
struct Tache {
    id: String,
    groupe: String,
    famille: String,
    fr: Vec<String>,
    en: Vec<String>,
    test_fr: Option<String>,
    test_en: Option<String>,
    /// `disponible: non` : Pioupiou reconnaît la tâche mais Ricuicui ne sait pas encore la faire.
    disponible: bool,
    /// `prevu: court|long` (seulement si non disponible) : pour quand c'est envisagé.
    prevu: String,
}

/// Lit `taches/*.txt` et écrit `$OUT_DIR/taches.rs`. Format (voir taches/LISEZMOI.txt) :
/// `groupe: …`, puis par tâche `tache: id`, des lignes `fr: …` / `en: …` et exactement une
/// `test fr: …` et une `test en: …` (réservées au test : placées en dernier dans le tableau).
/// Facultatif : `disponible: non` + `prevu: court|long` pour une tâche pas encore faisable.
fn generer_taches() {
    println!("cargo:rerun-if-changed=taches");
    let mut fichiers: Vec<_> = std::fs::read_dir("taches")
        .expect("dossier taches/ introuvable")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "txt") && p.file_name().is_some_and(|n| n != "LISEZMOI.txt"))
        .collect();
    fichiers.sort();
    let mut taches: Vec<Tache> = Vec::new();
    let mut familles: Vec<String> = Vec::new();
    for chemin in &fichiers {
        println!("cargo:rerun-if-changed={}", chemin.display());
        let nom = chemin.file_stem().unwrap().to_string_lossy().to_string();
        // « 10-ecrire » → famille « ecrire » : le nombre ne sert qu'à l'ordre.
        let famille = nom.split_once('-').filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit())).map_or(nom.as_str(), |(_, f)| f).to_string();
        assert!(!familles.contains(&famille), "famille « {famille} » en double ({})", chemin.display());
        familles.push(famille.clone());
        let texte = std::fs::read_to_string(chemin).unwrap();
        let mut groupe = String::new();
        for (n, ligne) in texte.lines().enumerate() {
            let ligne = ligne.trim();
            if ligne.is_empty() || ligne.starts_with('#') {
                continue;
            }
            let ou = || format!("{}:{}", chemin.display(), n + 1);
            let (cle, valeur) = ligne.split_once(':').unwrap_or_else(|| panic!("{} : « clé: valeur » attendu", ou()));
            let valeur = valeur.trim().to_string();
            assert!(!valeur.is_empty(), "{} : valeur vide", ou());
            if cle == "groupe" {
                groupe = valeur;
                continue;
            }
            if cle == "tache" {
                assert!(!groupe.is_empty(), "{} : « groupe: » attendu avant la première tâche", ou());
                assert!(!taches.iter().any(|t| t.id == valeur), "{} : tâche « {valeur} » en double", ou());
                taches.push(Tache { id: valeur, groupe: groupe.clone(), famille: famille.clone(), fr: vec![], en: vec![], test_fr: None, test_en: None, disponible: true, prevu: String::new() });
                continue;
            }
            let t = taches.last_mut().filter(|t| t.famille == famille).unwrap_or_else(|| panic!("{} : « tache: » attendu avant les phrases", ou()));
            if cle == "disponible" || cle == "prevu" {
                match (cle, valeur.as_str()) {
                    ("disponible", "oui") => t.disponible = true,
                    ("disponible", "non") => t.disponible = false,
                    ("prevu", "court" | "long") => t.prevu = valeur,
                    _ => panic!("{} : « {cle}: oui|non » ou « prevu: court|long » attendu", ou()),
                }
                continue;
            }
            let (liste, test) = match cle {
                "fr" => (&mut t.fr, None),
                "en" => (&mut t.en, None),
                "test fr" => (&mut t.fr, Some(&mut t.test_fr)),
                "test en" => (&mut t.en, Some(&mut t.test_en)),
                autre => panic!("{} : clé inconnue « {autre} »", ou()),
            };
            match test {
                Some(place) => {
                    assert!(place.is_none(), "{} : une seule phrase « {cle} » par tâche", ou());
                    *place = Some(valeur);
                }
                None => liste.push(valeur),
            }
        }
    }
    let mut code = String::from("// Écrit par build.rs depuis taches/*.txt : ne pas modifier à la main.\n\n");
    code.push_str(&format!("pub const FAMILLES: &[&str] = &{familles:?};\n\npub const ACTIONS: &[Action] = &[\n"));
    for t in &taches {
        let (Some(tf), Some(te)) = (&t.test_fr, &t.test_en) else { panic!("tâche {} : il faut une phrase « test fr: » et une « test en: »", t.id) };
        assert!(!t.fr.is_empty() && !t.en.is_empty(), "tâche {} : il faut au moins une phrase fr et une en en plus du test", t.id);
        let fr: Vec<&String> = t.fr.iter().chain([tf]).collect();
        let en: Vec<&String> = t.en.iter().chain([te]).collect();
        assert!(t.disponible || !t.prevu.is_empty(), "tâche {} : « disponible: non » demande « prevu: court » ou « prevu: long »", t.id);
        code.push_str(&format!(
            "    Action {{ id: {:?}, groupe: {:?}, famille: {:?}, disponible: {}, prevu: {:?}, fr: &{fr:?}, en: &{en:?} }},\n",
            t.id, t.groupe, t.famille, t.disponible, t.prevu
        ));
    }
    code.push_str("];\n");
    let sortie = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("taches.rs");
    std::fs::write(sortie, code).unwrap();
}

fn main() {
    generer_taches();
    println!("cargo:rerun-if-changed=build.rs");
    let integres = sortir_integres();
    copier_inclus(&integres);
}

/// Les chemins cités par `chiffre_texte!("…")` et `chiffre_octets!("…")` dans src/ (relatifs à la racine du paquet).
fn chemins_cites(dossier: &std::path::Path, sortie: &mut Vec<String>) {
    for e in std::fs::read_dir(dossier).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            chemins_cites(&p, sortie);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let t = std::fs::read_to_string(&p).unwrap_or_default();
            for marque in ["chiffre_texte!(\"", "chiffre_octets!(\""] {
                for morceau in t.split(marque).skip(1) {
                    if let Some((chemin, _)) = morceau.split_once('"') {
                        if !sortie.iter().any(|c| c == chemin) {
                            sortie.push(chemin.to_string());
                        }
                    }
                }
            }
        }
    }
}

/// Copie chaque fichier cité dans `$OUT_DIR/inclus/<chemin>`, en clair ; les poids (`poids/…`) viennent du GGUF.
fn copier_inclus(integres: &std::path::Path) {
    println!("cargo:rerun-if-changed=src");
    let mut chemins = Vec::new();
    chemins_cites(std::path::Path::new("src"), &mut chemins);
    let sortie = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("inclus");
    for c in chemins {
        let source = if c.starts_with("poids/") { integres.join(&c) } else { println!("cargo:rerun-if-changed={c}"); c.clone().into() };
        let octets = std::fs::read(&source).unwrap_or_else(|e| panic!("{} : {e}", source.display()));
        let f = sortie.join(&c);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, octets).unwrap();
    }
}
