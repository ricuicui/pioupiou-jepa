// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Client de l'API de Pioupiou JEPA v1.8.
//!
//! Parle le format décrit dans « API d'un modèle hébergé pour Ricuicui »
//! (https://ricuicui.com/documentation/api-modeles) : `POST {adresse}/chat/completions`
//! en flux (Server-Sent Events), clé dans `Authorization: Bearer`, erreurs
//! `{"error":{"message":…}}`, liste des modèles par `GET {adresse}/models`.
//!
//! Crate indépendant de Ricuicui : rien ici ne touche à `src/`.

pub mod assistant;
pub mod bibliotheque;
pub mod choix;
pub mod calcul;
pub mod calendrier;
pub mod code;
pub mod controle;
pub mod jepa_code;
pub mod lire_code;
pub mod jepa_action;
pub mod avis;
pub mod courrier;
pub mod ecrit;
pub mod ecrire_au_mieux;
pub mod discussion;
pub mod frappe;
pub mod oral;
pub mod jepa_document;
pub mod briques;
pub mod jepa_securite;
pub mod causes;
pub mod coffre;
/// Le format GGUF des poids (open source) : écriture et relecture.
pub mod gguf;
pub mod corpus_code;
pub mod extracteur;
pub mod faits;
pub mod figes;
pub mod intentions;
pub mod jeu;
pub mod modele;
pub mod monde;
pub mod mot_cache;
pub mod noms;
pub mod outils;
pub mod page_outils;
pub mod paires;
pub mod pages;
pub mod parallele;
pub mod planificateur;
pub mod preentrainement;
pub mod probleme;
pub mod prudence;
pub mod redacteur;
pub mod recompense;
pub mod redaction;
pub mod regles;
pub mod resumeur;
pub mod shell;
pub mod intuition;
pub mod suite;
pub mod strategie;
pub mod sur_texte;
pub mod traducteur;
/// Le JEPA traducteur français ↔ anglais (02/12, en préparation : pas encore branché).
pub mod jepa_traducteur;
pub mod traduction;

use std::io::{BufRead, BufReader, Read};
use std::time::Duration;

use serde_json::{Value, json};

/// Le dossier qui contient `poids/` et `poids-preentraines/`, cherché dans cet ordre :
/// 1. la variable `PIOUPIOU_POIDS` (un dossier de poids déjà prêt) ;
/// 2. le GGUF (`PIOUPIOU_GGUF`, un fichier ou un dossier ; sinon les `pioupiou-jepa-1.8*.gguf` à côté
///    des sources, en un ou plusieurs morceaux) : ses poids sont déballés une fois, vérifiés (SHA-256),
///    dans `<dossier du GGUF>/pioupiou-jepa-1.8.poids/` ;
/// 3. le dossier des sources (`CARGO_MANIFEST_DIR`).
pub fn dossier_poids() -> &'static std::path::Path {
    static D: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        if let Some(d) = std::env::var_os("PIOUPIOU_POIDS") {
            return d.into();
        }
        let depart: std::path::PathBuf = std::env::var_os("PIOUPIOU_GGUF").map(Into::into).unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".."));
        let morceaux = gguf::trouver(&depart);
        if !morceaux.is_empty() {
            match deballer_gguf(&morceaux) {
                Ok(d) => return d,
                Err(e) => eprintln!("Pioupiou : GGUF illisible ({e})"),
            }
        }
        env!("CARGO_MANIFEST_DIR").into()
    })
}

/// Déballe les poids du GGUF (tous ses morceaux) à côté de lui, sauf s'ils y sont déjà (mêmes empreintes).
pub fn deballer_gguf(morceaux: &[std::path::PathBuf]) -> Result<std::path::PathBuf, String> {
    let ggufs: Vec<gguf::Gguf> = morceaux.iter().map(|p| gguf::Gguf::ouvrir(p)).collect::<Result<_, _>>()?;
    let d = morceaux[0].parent().unwrap_or(std::path::Path::new(".")).join("pioupiou-jepa-1.8.poids");
    let empreintes = ggufs.iter().map(|g| g.textes("pioupiou-jepa.sha256").join("\n")).collect::<Vec<_>>().join("\n");
    let temoin = d.join("deballe.txt");
    if std::fs::read_to_string(&temoin).is_ok_and(|t| t == empreintes) {
        return Ok(d);
    }
    eprintln!("Pioupiou : déballage des poids du GGUF dans {} (une seule fois)…", d.display());
    let _ = std::fs::remove_file(&temoin);
    for g in &ggufs {
        g.deballer(&d, |_| true)?;
    }
    std::fs::write(&temoin, empreintes).map_err(|e| e.to_string())?;
    Ok(d)
}

/// Vérifie les poids que l'appli lit sur le disque (pour l'appli livrée : `ricuicui
/// --verifier-pioupiou`) : le dossier trouvé par `dossier_poids`, puis chaque fichier, s'il est
/// chiffré et s'il se charge. Ne modifie rien. `Err` (avec le même compte rendu) si un fichier
/// manque ou est refusé (clé différente, fichier abîmé).
pub fn verifier_poids() -> Result<String, String> {
    let d = dossier_poids();
    let mut r = format!("dossier des poids : {}\n", d.display());
    let mut tout_bon = true;
    let mut ligne = |chemin: &std::path::Path, charge: &dyn Fn(&[u8]) -> Result<(), String>| match std::fs::read(chemin) {
        Ok(o) => {
            let etat = charge(&o);
            tout_bon &= etat.is_ok();
            r += &format!(
                "{} : {} octets, {}, {}\n",
                chemin.display(),
                o.len(),
                if coffre::est_chiffre(&o) { "chiffré" } else { "en clair" },
                etat.map_or_else(|e| format!("REFUSÉ ({e})"), |_| "chargé".into())
            );
        }
        Err(e) => {
            tout_bon = false;
            r += &format!("{} : ABSENT ({e})\n", chemin.display());
        }
    };
    ligne(&d.join("poids-preentraines/choix.bin"), &|o| choix::ClasseurChoix::depuis_octets(o).map(|_| ()));
    let t = traducteur::dossier();
    for nom in ["fr-en.bin", "en-fr.bin"] {
        ligne(&t.join(nom), &|_| traducteur::Traducteur::charger(&t.join(nom)).map(|_| ()));
    }
    // Chiffré (PCHF1) ou en clair : réglage du traducteur, lisible une fois ouvert.
    ligne(&t.join("poids.txt"), &|o| coffre::ouvrir(o).and_then(|c| std::str::from_utf8(&c).map(|_| ()).map_err(|e| e.to_string())));
    // Les fichiers livrés (assistant, aiguilleur, prédicteur, correcteur, mot caché, JEPA code) : présents,
    // puis l'assistant construit avec.
    for (_, chemin) in FICHIERS_LIVRES {
        ligne(&d.join(chemin), &|_| Ok(()));
    }
    // Le JEPA maths (02/12) : ses 14 poids compacts, chiffrés par blocs, lus par morceaux (pas en entier).
    let maths = d.join(assistant::jepa_maths::DOSSIER_COMPACT);
    let mut n = 0;
    for s in ["", "verifie"] {
        let mut f: Vec<_> = std::fs::read_dir(maths.join(s)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "bin")).collect();
        f.sort();
        for p in f {
            n += 1;
            let bon = coffre::Fichier::ouvrir(&p).is_some() && assistant::jepa_maths::Modele::depuis_fichier(&p).is_some();
            tout_bon &= bon;
            r += &format!("{} : {}\n", p.display(), if bon { "chargé" } else { "REFUSÉ" });
        }
    }
    // Version open source : le comité vérifié (5) et le JEPA à l'envers (3), sans l'ancien comité.
    if n != 8 {
        tout_bon = false;
        r += &format!("{} : {n} poids au lieu de 8\n", maths.display());
    }
    if tout_bon {
        match assistant_depuis_disque(|_| None) {
            Ok(_) => r += "modèle Pioupiou : chargé\n",
            Err(e) => {
                tout_bon = false;
                r += &format!("modèle Pioupiou : REFUSÉ ({e})\n");
            }
        }
    }
    if tout_bon { Ok(r) } else { Err(r) }
}

/// Les poids de l'assistant et de l'aiguilleur livrés avec l'appli : (nom, chemin dans
/// `dossier_poids`). Lus sur le disque, hors du programme de l'appli (ils l'alourdissaient de
/// 98 Mo, deux fois sur le Mac universel). Les paquets de Ricuicui les copient dans son dossier
/// `pioupiou` (outils/empaqueter.sh, outils/windows/). Les noms sont aussi ceux des poids mis à
/// jour que Ricuicui télécharge depuis ricuicui.com.
pub const FICHIERS_LIVRES: [(&str, &str); 17] = [
    // L'aiguilleur, appris par `cargo run --release --bin entrainer`.
    ("aiguilleur.bin", "poids/aiguilleur.bin"),
    // Le JEPA chiffré (lettres, résumés, traductions).
    ("jepa.bin", "poids/jepa.bin"),
    // L'extracteur et le résumeur appris, figés (`cargo run --release --bin figer`).
    ("appris.bin", "poids/appris.bin"),
    // Le sens appris (encodeur pré-entraîné) : la bibliothèque choisit mieux avec (moins de faux).
    // Décision de l'utilisateur du 23/11. Coût : ≈ +0,8 s de préparation et ≈ +68 Mo de mémoire.
    ("encodeur.bin", "poids-preentraines/leger/encodeur.bin"),
    // Le prédicteur JEPA (≈ 1 Mo) : il choisit la réponse au bavardage (« bonjour », « merci »…,
    // `assistant::bavardage`) ; sans lui, rien n'est répondu au bavardage. Ajouté le 28/11.
    ("predicteur.bin", "poids-preentraines/leger/predicteur.bin"),
    // Le correcteur d'orthographe (`orthographe.rs`) : mots et paires de mots, français (≈ 43 Mo)
    // et anglais (≈ 46 Mo) ; sans eux, il ne corrige rien. Ajoutés le 28/11.
    ("orthographe-fr.bin", "poids-preentraines/orthographe/fr.bin"),
    ("orthographe-en.bin", "poids-preentraines/orthographe/en.bin"),
    // Le correcteur en italien, espagnol et allemand (`orthographe_langues.rs`, ≈ 110 Mo) : les 4 vont ensemble
    // (langues.bin est lié aux trois tables) ; s'il en manque, ces langues sont corrigées comme avant. Ajoutés le 10/12.
    ("orthographe-it.bin", "poids-preentraines/orthographe/it.bin"),
    ("orthographe-es.bin", "poids-preentraines/orthographe/es.bin"),
    ("orthographe-de.bin", "poids-preentraines/orthographe/de.bin"),
    ("orthographe-langues.bin", "poids-preentraines/orthographe/langues.bin"),
    // Le JEPA mot caché (`mot_cache.rs`, ≈ 29 Mo) : en plus du correcteur, sur les mots inconnus ; sans lui, comme avant. Ajouté le 01/12.
    ("mot-cache.bin", "poids-preentraines/mot-cache/modele.bin"),
    // Le JEPA code (`jepa_code.rs`) : il comprend l'idée (cases et rôles des nombres), puis remplit
    // un des 4 830 modèles de programme exacts. Ajouté le 29/11.
    ("jepa-code.bin", "poids-preentraines/jepa-code/jepa.bin"), // ≈ 23 Mo : cases mot à mot, rôles, encodeur des demandes
    ("jepa-code-modeles.json", "poids-preentraines/jepa-code/modeles.json"),
    // Les fonctions du JEPA code (`jepa_fonctions.rs`) : nombres et listes d'entiers, 166 recettes
    // vérifiées en 6 langages (≈ 37 Mo) ; sans lui, aucune fonction n'est écrite. Ajouté le 01/12.
    ("jepa-code-fonctions.bin", "poids-preentraines/jepa-code/fonctions.bin"),
    // Les algorithmes assemblés (`jepa_combiner.rs`, ≈ 19 Mo) : 589 assemblages vérifiés en 6 langages ; sans
    // lui, seules les 166 fonctions répondent. Ajouté le 01/12.
    ("jepa-code-combiner.bin", "poids-preentraines/jepa-code/combiner.bin"),
    // Les métiers (`jepa_fonctions.rs`, `trouvees`) : montants, taxes, dates, contrôles, tris de fiches ; sans lui,
    // ces demandes reçoivent la fonction la plus proche, comme avant. Ajouté le 10/12.
    ("jepa-code-metiers.bin", "poids-preentraines/jepa-code/metiers.bin"),
];

/// Les poids livrés `nom` (l'un de `FICHIERS_LIVRES`), lus dans `dossier_poids`.
pub fn poids_livre(nom: &str) -> Option<Vec<u8>> {
    let chemin = FICHIERS_LIVRES.iter().find(|(n, _)| *n == nom)?.1;
    std::fs::read(dossier_poids().join(chemin)).ok()
}

/// L'assistant construit avec les poids `telecharges(nom)` (mis à jour par l'appli) s'il y en a,
/// sinon avec ceux livrés. Sans aiguilleur ni JEPA : erreur. Sans les figés ou le sens, il se
/// construit quand même (réappris, ou choix un peu moins bons). Environ 1 s : dans un fil à part.
pub fn assistant_depuis_disque(telecharges: impl Fn(&str) -> Option<Vec<u8>>) -> Result<assistant::Assistant, String> {
    let p = |nom: &str| telecharges(nom).or_else(|| poids_livre(nom));
    let aig = p("aiguilleur.bin").ok_or("aiguilleur.bin introuvable")?;
    let jepa = p("jepa.bin").ok_or("jepa.bin introuvable")?;
    let (appris, sens) = (p("appris.bin"), p("encodeur.bin"));
    figes::assistant_avec_sens(&aig, &jepa, appris.as_deref(), sens.as_deref())
}

/// L'aiguilleur seul (le vote), avec les mêmes poids qu'`assistant_depuis_disque` : pour
/// reconnaître les commandes avant que l'assistant soit prêt. Installe l'encodeur de sens dont un
/// aiguilleur hybride a besoin.
pub fn aiguilleur_depuis_disque(telecharges: impl Fn(&str) -> Option<Vec<u8>>) -> Option<modele::Vote> {
    let p = |nom: &str| telecharges(nom).or_else(|| poids_livre(nom));
    if let Some(sens) = p("encodeur.bin") {
        let _ = modele::installer_sens(&sens);
    }
    modele::Vote::depuis_octets(&p("aiguilleur.bin")?).ok()
}

/// La version de Pioupiou JEPA (celle de Cargo.toml) : la version de dev tant qu'elle n'est pas
/// publiée, puis celle que Ricuicui affiche comme « incluse dans l'appli ».
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Nom affiché du modèle.
pub const NOM_MODELE: &str = "Pioupiou JEPA v1.8";

/// Résumés en phrases entières, sans le style de notes (« Équipes ont validé calendrier ») qui évite au banc de
/// recopier 12 mots de suite : la ligne de commande le met, `banc_jsonl` non (15/12).
pub static PHRASES_ENTIERES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Nom envoyé dans `model` quand rien d'autre n'est indiqué.
/// À confirmer : `cargo run -- --modeles` donne les noms que l'API accepte.
pub const MODELE_PAR_DEFAUT: &str = "pioupiou-jepa-v1.8";

/// Réglages de connexion.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reglages {
    /// Adresse de base en https://, sans `/chat/completions` (ex. https://api.exemple.fr/v1).
    pub adresse: String,
    pub modele: String,
    pub cle: Option<String>,
}

impl Reglages {
    /// Lit `PIOUPIOU_JEPA_ADRESSE`, `PIOUPIOU_JEPA_MODELE` et `PIOUPIOU_JEPA_CLE`.
    pub fn depuis_env() -> Self {
        let lire = |nom: &str| std::env::var(nom).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        Reglages {
            adresse: lire("PIOUPIOU_JEPA_ADRESSE").unwrap_or_default(),
            modele: lire("PIOUPIOU_JEPA_MODELE").unwrap_or_else(|| MODELE_PAR_DEFAUT.to_string()),
            cle: lire("PIOUPIOU_JEPA_CLE"),
        }
    }

    fn base(&self) -> Result<&str, String> {
        let base = self.adresse.trim().trim_end_matches('/');
        if base.is_empty() {
            return Err(format!("Adresse de l'API de {NOM_MODELE} manquante : réglez PIOUPIOU_JEPA_ADRESSE (ex. https://…/v1)."));
        }
        verifier_transport(base, self.cle.as_deref())?;
        Ok(base)
    }

    fn cle(&self) -> Option<&str> {
        self.cle.as_deref().filter(|c| !c.is_empty())
    }
}

/// Un message de la conversation (`system`, `user` ou `assistant`).
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub role: &'static str,
    pub contenu: String,
}

impl Message {
    pub fn systeme(t: impl Into<String>) -> Self {
        Message { role: "system", contenu: t.into() }
    }
    pub fn utilisateur(t: impl Into<String>) -> Self {
        Message { role: "user", contenu: t.into() }
    }
    pub fn assistant(t: impl Into<String>) -> Self {
        Message { role: "assistant", contenu: t.into() }
    }
}

/// Un appel d'outil demandé par le modèle (`choices[0].delta.tool_calls`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppelOutil {
    pub id: String,
    pub nom: String,
    /// Texte JSON, recollé à partir des morceaux reçus.
    pub arguments: String,
}

/// La réponse complète, une fois le flux terminé.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reponse {
    pub texte: String,
    pub appels: Vec<AppelOutil>,
    /// `stop`, `tool_calls` ou `length` (vide si le serveur ne l'a pas donné).
    pub fin: String,
    /// Jetons (entrée, sortie), si le serveur les donne.
    pub jetons: Option<(u64, u64)>,
}

fn client() -> Result<reqwest::blocking::Client, String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(None)
        // Une API n'a pas à rediriger : sinon la clé partirait vers l'autre serveur.
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("Ricuicui-pioupiou-jepa/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

/// Les messages d'erreur, comme Ricuicui les affiche.
pub fn message_erreur(statut: u16, corps: &str) -> String {
    let detail = serde_json::from_str::<Value>(corps)
        .ok()
        .and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(String::from))
        .unwrap_or_else(|| corps.chars().take(200).collect());
    match statut {
        401 | 403 => format!("Clé API refusée ({detail})"),
        404 => format!("Modèle ou adresse introuvable ({detail})"),
        429 => format!("Trop de demandes : réessayez dans un instant ({detail})"),
        _ => format!("Erreur {statut} : {detail}"),
    }
}

/// Une clé ne part jamais en clair (http://) vers un serveur qui n'est pas sur cet ordinateur.
pub fn verifier_transport(adresse: &str, cle: Option<&str>) -> Result<(), String> {
    if cle.is_some_and(|c| !c.is_empty()) && adresse.trim().to_ascii_lowercase().starts_with("http://") {
        let hote = url::Url::parse(adresse.trim()).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let hote = hote.trim_start_matches('[').trim_end_matches(']');
        let ici = hote == "localhost" || hote.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback());
        if !ici {
            return Err(format!("Adresse non chiffrée (http://) : la clé API n'est pas envoyée à {hote}. Utilisez https://."));
        }
    }
    Ok(())
}

/// Le corps JSON de la requête `/chat/completions`.
pub fn corps_requete(modele: &str, messages: &[Message]) -> Value {
    let messages: Vec<Value> = messages.iter().map(|m| json!({"role": m.role, "content": m.contenu})).collect();
    json!({"model": modele.trim(), "stream": true, "messages": messages})
}

/// Lit un flux `data: {…}` … `data: [DONE]` ; chaque morceau de texte passe par `sur_texte`.
pub fn lire_flux(flux: impl Read, mut sur_texte: impl FnMut(&str)) -> Result<Reponse, String> {
    let mut r = Reponse::default();
    for ligne in BufReader::new(flux).lines() {
        let ligne = ligne.map_err(|e| e.to_string())?;
        let Some(donnee) = ligne.strip_prefix("data:").map(str::trim) else { continue };
        if donnee == "[DONE]" {
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(donnee) else { continue };
        if let Some(m) = v.pointer("/error/message").and_then(Value::as_str) {
            return Err(m.to_string());
        }
        if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
            let n = |cle: &str| u.get(cle).and_then(Value::as_u64).unwrap_or(0);
            r.jetons = Some((n("prompt_tokens"), n("completion_tokens")));
        }
        let Some(choix) = v.pointer("/choices/0") else { continue };
        if let Some(f) = choix.get("finish_reason").and_then(Value::as_str) {
            r.fin = f.to_string();
        }
        if let Some(morceau) = choix.pointer("/delta/content").and_then(Value::as_str).filter(|m| !m.is_empty()) {
            r.texte.push_str(morceau);
            sur_texte(morceau);
        }
        for appel in choix.pointer("/delta/tool_calls").and_then(Value::as_array).into_iter().flatten() {
            let i = appel.get("index").and_then(Value::as_u64).unwrap_or(r.appels.len() as u64) as usize;
            if r.appels.len() <= i {
                r.appels.resize(i + 1, AppelOutil::default());
            }
            let a = &mut r.appels[i];
            if let Some(id) = appel.get("id").and_then(Value::as_str) {
                a.id = id.to_string();
            }
            if let Some(nom) = appel.pointer("/function/name").and_then(Value::as_str) {
                a.nom.push_str(nom);
            }
            if let Some(args) = appel.pointer("/function/arguments").and_then(Value::as_str) {
                a.arguments.push_str(args);
            }
        }
    }
    Ok(r)
}

/// Envoie la conversation et lit la réponse en flux.
pub fn discuter(reglages: &Reglages, messages: &[Message], sur_texte: impl FnMut(&str)) -> Result<Reponse, String> {
    let base = reglages.base()?;
    if reglages.modele.trim().is_empty() {
        return Err("Nom du modèle manquant (PIOUPIOU_JEPA_MODELE).".into());
    }
    let mut requete = client()?.post(format!("{base}/chat/completions")).header("content-type", "application/json");
    if let Some(cle) = reglages.cle() {
        requete = requete.header("authorization", format!("Bearer {cle}"));
    }
    let reponse = requete
        .body(corps_requete(&reglages.modele, messages).to_string())
        .send()
        .map_err(|e| format!("Connexion impossible à {base} : {e}"))?;
    let statut = reponse.status().as_u16();
    if !(200..300).contains(&statut) {
        return Err(message_erreur(statut, &reponse.text().unwrap_or_default()));
    }
    lire_flux(reponse, sur_texte)
}

/// Les modèles que propose l'API (`GET {adresse}/models`).
pub fn lister_modeles(reglages: &Reglages) -> Result<Vec<String>, String> {
    let base = reglages.base()?;
    let mut requete = client()?.get(format!("{base}/models"));
    if let Some(cle) = reglages.cle() {
        requete = requete.header("authorization", format!("Bearer {cle}"));
    }
    let reponse = requete.send().map_err(|e| format!("Connexion impossible à {base} : {e}"))?;
    let statut = reponse.status().as_u16();
    let texte = reponse.text().unwrap_or_default();
    if !(200..300).contains(&statut) {
        return Err(message_erreur(statut, &texte));
    }
    let v: Value = serde_json::from_str(&texte).map_err(|e| e.to_string())?;
    let mut noms: Vec<String> =
        v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(String::from)).collect();
    noms.sort();
    Ok(noms)
}

#[cfg(test)]
mod tests {
    #[test]
    fn poids_du_disque_verifies() {
        if std::env::var_os("PIOUPIOU_POIDS").is_none() {
            let r = super::verifier_poids();
            assert!(r.is_ok(), "{}", r.unwrap_err());
        }
    }

    #[test]
    fn dossier_des_poids_trouve() {
        // En développement (ni PIOUPIOU_POIDS, ni dossier « pioupiou » à côté de l'exécutable des
        // tests) : le dossier des sources, qui contient bien les poids.
        if std::env::var_os("PIOUPIOU_POIDS").is_none() {
            assert!(super::dossier_poids().join("poids-preentraines").is_dir(), "{:?}", super::dossier_poids());
        }
    }

    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::mpsc;

    /// Un faux serveur qui répond une fois `reponse` et renvoie la requête reçue.
    fn faux_serveur(reponse: &'static str) -> (String, mpsc::Receiver<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}/v1", l.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            let mut recu = Vec::new();
            let mut tampon = [0u8; 4096];
            while let Ok(n) = s.read(&mut tampon) {
                if n == 0 {
                    break;
                }
                recu.extend_from_slice(&tampon[..n]);
            }
            let _ = tx.send(String::from_utf8_lossy(&recu).into_owned());
            s.write_all(reponse.as_bytes()).unwrap();
        });
        (adresse, rx)
    }

    fn reglages(adresse: String) -> Reglages {
        Reglages { adresse, modele: MODELE_PAR_DEFAUT.into(), cle: Some("cle-test".into()) }
    }

    #[test]
    fn flux_texte_fin_et_jetons() {
        let flux = "data: {\"choices\":[{\"delta\":{\"content\":\"Voici \"}}]}\n\n\
                    data: {\"choices\":[{\"delta\":{\"content\":\"le résumé.\"}}]}\n\n\
                    data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":812,\"completion_tokens\":95}}\n\n\
                    data: [DONE]\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"après la fin\"}}]}\n";
        let mut morceaux = Vec::new();
        let r = lire_flux(flux.as_bytes(), |m| morceaux.push(m.to_string())).unwrap();
        assert_eq!(r.texte, "Voici le résumé.");
        assert_eq!(morceaux, ["Voici ", "le résumé."]);
        assert_eq!(r.fin, "stop");
        assert_eq!(r.jetons, Some((812, 95)));
    }

    #[test]
    fn flux_appels_outils_en_morceaux() {
        let flux = "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"appel_1\",\"type\":\"function\",\"function\":{\"name\":\"browser_click\",\"arguments\":\"{\\\"ref\\\"\"}}]}}]}\n\
                    data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\":\\\"e12\\\"}\"}}]}}]}\n\
                    data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\
                    data: [DONE]\n";
        let r = lire_flux(flux.as_bytes(), |_| {}).unwrap();
        assert_eq!(r.fin, "tool_calls");
        assert_eq!(r.appels, [AppelOutil { id: "appel_1".into(), nom: "browser_click".into(), arguments: "{\"ref\":\"e12\"}".into() }]);
    }

    #[test]
    fn flux_erreur_en_cours() {
        let flux = "data: {\"choices\":[{\"delta\":{\"content\":\"Dé\"}}]}\ndata: {\"error\":{\"message\":\"Surcharge\"}}\n";
        assert_eq!(lire_flux(flux.as_bytes(), |_| {}).unwrap_err(), "Surcharge");
    }

    #[test]
    fn erreurs_http() {
        assert!(message_erreur(401, r#"{"error":{"message":"non"}}"#).starts_with("Clé API refusée (non)"));
        assert!(message_erreur(404, "absent").starts_with("Modèle ou adresse introuvable"));
        assert_eq!(message_erreur(500, r#"{"error":{"message":"panne"}}"#), "Erreur 500 : panne");
    }

    #[test]
    fn cle_jamais_en_clair_hors_de_cet_ordinateur() {
        assert!(verifier_transport("http://api.exemple.fr/v1", Some("k")).is_err());
        assert!(verifier_transport("http://127.0.0.1:7879/v1", Some("k")).is_ok());
        assert!(verifier_transport("http://[::1]:7879/v1", Some("k")).is_ok());
        assert!(verifier_transport("http://localhost/v1", Some("k")).is_ok());
        assert!(verifier_transport("https://api.exemple.fr/v1", Some("k")).is_ok());
        assert!(verifier_transport("http://api.exemple.fr/v1", None).is_ok());
        let r = Reglages { adresse: "http://api.exemple.fr/v1".into(), modele: "m".into(), cle: Some("k".into()) };
        assert!(discuter(&r, &[Message::utilisateur("x")], |_| {}).is_err());
    }

    #[test]
    fn adresse_manquante() {
        let e = discuter(&Reglages::default(), &[], |_| {}).unwrap_err();
        assert!(e.contains("PIOUPIOU_JEPA_ADRESSE"), "{e}");
    }

    #[test]
    fn discussion_de_bout_en_bout() {
        let (adresse, recu) = faux_serveur(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n\
             data: {\"choices\":[{\"delta\":{\"content\":\"Bonjour M. Martin,\"}}]}\n\n\
             data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
        );
        let messages = [Message::systeme("Sois poli."), Message::utilisateur("Relance M. Martin pour la facture F-118.")];
        let r = discuter(&reglages(adresse), &messages, |_| {}).unwrap();
        assert_eq!(r.texte, "Bonjour M. Martin,");
        assert_eq!(r.fin, "stop");
        let requete = recu.recv().unwrap();
        assert!(requete.starts_with("POST /v1/chat/completions "), "{requete}");
        assert!(requete.to_ascii_lowercase().contains("authorization: bearer cle-test"));
        let corps: Value = serde_json::from_str(requete.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(corps["model"], MODELE_PAR_DEFAUT);
        assert_eq!(corps["stream"], true);
        assert_eq!(corps["messages"][1]["content"], "Relance M. Martin pour la facture F-118.");
    }

    #[test]
    fn cle_refusee() {
        let corps = r#"{"error":{"message":"jeton inconnu"}}"#;
        let (adresse, _) = faux_serveur(Box::leak(
            format!("HTTP/1.1 401 Unauthorized\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{corps}", corps.len())
                .into_boxed_str(),
        ));
        let e = discuter(&reglages(adresse), &[Message::utilisateur("x")], |_| {}).unwrap_err();
        assert_eq!(e, "Clé API refusée (jeton inconnu)");
    }

    #[test]
    fn liste_des_modeles() {
        let corps = r#"{"object":"list","data":[{"id":"pioupiou-table-v0.23"},{"id":"pioupiou-jepa-v1.8"}]}"#;
        let (adresse, recu) = faux_serveur(Box::leak(
            format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{corps}", corps.len()).into_boxed_str(),
        ));
        let noms = lister_modeles(&reglages(adresse)).unwrap();
        assert_eq!(noms, ["pioupiou-jepa-v1.8", "pioupiou-table-v0.23"]);
        assert!(recu.recv().unwrap().starts_with("GET /v1/models "));
    }
}
