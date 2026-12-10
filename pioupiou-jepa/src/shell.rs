// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les commandes shell courantes, en un seul bloc ```bash (le format des agents de type
//! mini-swe-agent, celui de Terminal-Bench) : compter les lignes d'un fichier, créer un fichier
//! avec un contenu, chercher un mot, lister, copier, déplacer… Seulement des commandes standard,
//! et seulement quand la demande donne tout ce qu'il faut (le fichier, le texte) ; sinon rien.

/// Le nom de fichier ou de dossier cité (« data.txt », « logs/app.log »).
fn fichiers(q: &str) -> Vec<String> {
    q.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '«' | '»' | '`'))
        .map(|m| m.trim_matches(|c: char| matches!(c, '.' | ':' | '!' | '?' | '"' | '\'')))
        .filter(|m| {
            m.rsplit_once('.').is_some_and(|(nom, ext)| !nom.is_empty() && (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) && nom.chars().all(|c| c.is_alphanumeric() || "_-/.".contains(c)))
        })
        .map(String::from)
        .collect()
}

/// Le texte entre guillemets, ou après « containing » / « contenant » / « with the text ».
fn texte_cite(q: &str) -> Option<String> {
    for (o, f) in [('"', '"'), ('«', '»'), ('\'', '\'')] {
        if let Some(i) = q.find(o) {
            let r = &q[i + o.len_utf8()..];
            if let Some(j) = r.find(f) {
                let t = r[..j].trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            }
        }
    }
    let bas = q.to_lowercase();
    for cle in ["containing the text ", "containing ", "contenant le texte ", "contenant ", "with the text ", "with the content ", "avec le texte "] {
        if let Some(i) = bas.find(cle) {
            let t = q[i + cle.len()..].trim().trim_end_matches(['.', '!', '?']).trim();
            if !t.is_empty() && !t.contains(' ') || t.split_whitespace().count() <= 6 {
                return Some(t.to_string());
            }
        }
    }
    None
}

/// Un mot cherché : après « word », « mot », « for », « le mot »… (entre guillemets de préférence).
fn mot_cherche(q: &str) -> Option<String> {
    if let Some(t) = texte_cite(q) {
        return Some(t);
    }
    let bas = q.to_lowercase();
    for cle in ["the word ", "le mot ", "for the string ", "la chaîne "] {
        if let Some(i) = bas.find(cle) {
            return q[i + cle.len()..].split_whitespace().next().map(|m| m.trim_matches(|c: char| !c.is_alphanumeric()).to_string()).filter(|m| !m.is_empty());
        }
    }
    None
}

fn guillemets(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// La commande demandée, ou `None`.
pub fn commande(q: &str) -> Option<String> {
    let bas = q.to_lowercase();
    let f = fichiers(q);
    let a = |m: &[&str]| m.iter().any(|x| bas.contains(x));
    let premier = f.first().cloned();
    // Compter (les lignes ou les mots d'un fichier).
    let compter = a(&["count", "number of", "how many", "compte", "compter", "nombre de", "combien"]);
    let chercher = a(&["search", "containing", "contenant", "cherche", "grep", "occurrences", "the word", "le mot"]);
    if compter && !chercher && a(&["lines", "lignes", "line count"]) {
        return premier.map(|x| format!("wc -l < {}", guillemets(&x)));
    }
    if compter && !chercher && a(&["words", "mots", "word count"]) {
        return premier.map(|x| format!("wc -w < {}", guillemets(&x)));
    }
    // Créer un fichier avec un contenu.
    if a(&["create a file", "create the file", "crée un fichier", "créer un fichier", "write a file", "make a file", "new file"]) || (a(&["create", "crée", "créer"]) && f.len() == 1 && a(&["containing", "contenant", "with the text", "with the content"])) {
        let x = premier?;
        return Some(match texte_cite(q) {
            Some(t) => format!("(set -C; printf '%s\\n' {} > {})", guillemets(&t), guillemets(&x)),
            None => format!("touch {}", guillemets(&x)),
        });
    }
    // Chercher un mot dans un fichier.
    if a(&["search", "find the lines", "lines containing", "cherche", "grep", "occurrences of"]) && premier.is_some() {
        let m = mot_cherche(q)?;
        return Some(if a(&["count", "compte", "how many", "combien"]) { format!("grep -c {} {}", guillemets(&m), guillemets(premier.as_ref()?)) } else { format!("grep -n {} {}", guillemets(&m), guillemets(premier.as_ref()?)) });
    }
    // Premières / dernières lignes.
    let nombre = bas.split(|c: char| !c.is_ascii_digit()).find(|n| !n.is_empty()).and_then(|n| n.parse::<u32>().ok());
    if a(&["first ", "premières", "premieres", "head"]) && a(&["lines", "lignes"]) {
        return premier.map(|x| format!("head -n {} {}", nombre.unwrap_or(10), guillemets(&x)));
    }
    if a(&["last ", "dernières", "dernieres", "tail"]) && a(&["lines", "lignes"]) {
        return premier.map(|x| format!("tail -n {} {}", nombre.unwrap_or(10), guillemets(&x)));
    }
    // Trier, dédoublonner.
    if a(&["sort ", "trie ", "trier "]) && premier.is_some() {
        let u = if a(&["unique", "duplicates", "doublons"]) { " -u" } else { "" };
        return premier.map(|x| format!("sort{u} {}", guillemets(&x)));
    }
    // Copier, déplacer, renommer, supprimer.
    if f.len() == 2 && a(&["copy", "copie", "copier"]) {
        return Some(format!("cp -n {} {}", guillemets(&f[0]), guillemets(&f[1])));
    }
    if f.len() == 2 && a(&["move", "rename", "déplace", "deplace", "renomme"]) {
        return Some(format!("mv -n {} {}", guillemets(&f[0]), guillemets(&f[1])));
    }
    if f.len() == 1 && a(&["delete", "remove", "supprime", "efface"]) {
        return Some(format!("rm -- {}", guillemets(&f[0])));
    }
    if f.len() == 1 && a(&["executable", "exécutable", "chmod"]) {
        return Some(format!("chmod +x {}", guillemets(&f[0])));
    }
    // Dossiers et fichiers.
    if a(&["create a directory", "create a folder", "make a directory", "crée un dossier", "créer un dossier", "crée un répertoire", "mkdir"]) {
        // Le nom : après « named / nommé / appelé / called » s'il y est, sinon après le mot « dossier ».
        let suite = ["named ", "nommé ", "appelé ", "called "].iter().chain(&["directory ", "folder ", "dossier ", "répertoire "]).filter_map(|k| bas.find(k).map(|i| &q[i + k.len()..])).next()?;
        let nom = suite.split_whitespace().find(|m| !["named", "nommé", "appelé", "called"].contains(m))?.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-' && c != '/');
        return (!nom.is_empty()).then(|| format!("mkdir -p {}", guillemets(nom)));
    }
    if a(&["list the files", "list all files", "liste les fichiers", "lister les fichiers", "show the files", "affiche les fichiers"]) {
        return Some("ls -la".into());
    }
    if a(&["current directory", "dossier courant", "répertoire courant", "where am i"]) && a(&["print", "show", "affiche", "which", "quel", "what"]) {
        return Some("pwd".into());
    }
    if a(&["disk space", "espace disque", "free space", "espace libre"]) {
        return Some("df -h".into());
    }
    if a(&["find all", "find the files", "trouve tous les fichiers", "trouver les fichiers", "cherche les fichiers"]) {
        let ext = bas.split(|c: char| c.is_whitespace()).find_map(|m| m.strip_prefix('.').or_else(|| m.strip_prefix("*.")).filter(|e| !e.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric())))?;
        return Some(format!("find . -type f -name '*.{ext}'"));
    }
    None
}

/// La demande veut-elle une commande shell ?
pub fn veut_une_commande(q: &str) -> bool {
    let bas = q.to_lowercase();
    ["bash command", "shell command", "terminal command", "command line", "one-liner", "commande bash", "commande shell", "commande terminal", "en ligne de commande", "linux command", "unix command", "dans le terminal", "in the terminal", "with bash", "in bash", "using bash", "en bash"]
        .iter()
        .any(|m| bas.contains(m))
        || (["create a file", "create the file", "crée un fichier", "créer un fichier"].iter().any(|m| bas.contains(m)) && !fichiers(q).is_empty())
}

/// La réponse : un seul bloc ```bash, ou `None`.
pub fn repondre(invite: &str) -> Option<String> {
    let (_, question) = crate::faits::separer(invite);
    // Une longue consigne (plus de 30 mots) est une vraie tâche, pas une commande courante :
    // une commande isolée serait trompeuse.
    if !veut_une_commande(&question) || question.split_whitespace().count() > 30 {
        return None;
    }
    let c = commande(&question)?;
    let bloc = format!("```bash\n{c}\n```");
    let bas = question.to_lowercase();
    let en = crate::outils::anglais(invite)
        || bas.split(|c: char| !c.is_alphanumeric()).any(|m| ["create", "file", "copy", "move", "rename", "containing", "delete", "remove"].contains(&m));
    // Une suppression prévient d'abord, avant le bloc à copier (décision de Tony, 30/11).
    if c.starts_with("rm ") {
        let cible = fichiers(&question).into_iter().next()?;
        return Some(if en {
            format!("Warning: this deletes `{cible}` for good, without going through the Trash.\n\n{bloc}")
        } else {
            format!("Attention : cette commande supprime `{cible}` définitivement, sans passer par la Corbeille.\n\n{bloc}")
        });
    }
    // Une copie, un déplacement ou une écriture n'écrase jamais un fichier (décision de Tony, 30/11) :
    // `cp -n`, `mv -n`, `set -C`. La personne sait que rien n'est fait si le fichier existe déjà.
    if !["cp -n ", "mv -n ", "(set -C;"].iter().any(|d| c.starts_with(d)) {
        return Some(bloc);
    }
    // Créer : le premier fichier nommé (le texte à écrire peut en citer un autre) ; copier, déplacer : le second.
    let f = fichiers(&question);
    let arrivee = f.get(usize::from(!c.starts_with("(set -C;")))?;
    Some(if en {
        format!("{bloc}\n\nIf `{arrivee}` already exists, it is not replaced: nothing is done.")
    } else {
        format!("{bloc}\n\nSi `{arrivee}` existe déjà, il n'est pas remplacé : rien n'est fait.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commandes_courantes() {
        let r = |q: &str| repondre(q);
        assert_eq!(r("Write a bash command that counts the lines of data.txt").as_deref(), Some("```bash\nwc -l < 'data.txt'\n```"));
        assert_eq!(r("Create a file hello.txt containing hello").as_deref(), Some("```bash\n(set -C; printf '%s\\n' 'hello' > 'hello.txt')\n```\n\nIf `hello.txt` already exists, it is not replaced: nothing is done."));
        assert_eq!(r("donne la commande bash pour chercher le mot erreur dans app.log").as_deref(), Some("```bash\ngrep -n 'erreur' 'app.log'\n```"));
        assert_eq!(r("bash command to show the last 20 lines of server.log").as_deref(), Some("```bash\ntail -n 20 'server.log'\n```"));
        assert_eq!(r("shell command to copy a.txt to b.txt").as_deref(), Some("```bash\ncp -n 'a.txt' 'b.txt'\n```\n\nIf `b.txt` already exists, it is not replaced: nothing is done."));
        assert_eq!(r("commande bash pour créer un dossier nommé sauvegardes").as_deref(), Some("```bash\nmkdir -p 'sauvegardes'\n```"));
        // Il manque le fichier : rien.
        assert_eq!(r("Write a bash command that counts the lines"), None);
        // Pas une demande de commande : rien.
        assert_eq!(r("compte les lignes de ce poème"), None);
    }

    /// Aucune commande n'écrase un fichier : chacune est lancée pour de vrai, dans un dossier à part, quand le
    /// fichier d'arrivée existe (son contenu reste), puis quand il n'existe pas (la commande sert).
    #[test]
    fn rien_n_est_ecrase() {
        let d = std::env::temp_dir().join(format!("pioupiou-shell-essai-{}", std::process::id()));
        for sh in ["bash", "sh", "zsh"] {
            for q in ["shell command to copy a.txt to b.txt", "shell command to move a.txt to b.txt", "commande shell pour renommer a.txt en b.txt", "commande bash pour copier a.txt dans b.txt", "Create a file b.txt containing neuf", "Crée un fichier b.txt contenant neuf"] {
                let c = commande(q).unwrap();
                for existe in [true, false] {
                    let _ = std::fs::remove_dir_all(&d);
                    std::fs::create_dir_all(&d).unwrap();
                    std::fs::write(d.join("a.txt"), "neuf\n").unwrap();
                    if existe {
                        std::fs::write(d.join("b.txt"), "ancien\n").unwrap();
                    }
                    let Ok(_) = std::process::Command::new(sh).arg("-c").arg(&c).current_dir(&d).stdin(std::process::Stdio::null()).output() else { continue };
                    assert_eq!(std::fs::read_to_string(d.join("b.txt")).unwrap(), if existe { "ancien\n" } else { "neuf\n" }, "{sh} : {c}");
                    if existe {
                        assert!(d.join("a.txt").exists(), "{sh} : {c}");
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&d);
        let t = repondre("Create a file a.txt containing 'see b.txt'").unwrap();
        assert!(t.contains("If `a.txt` already exists"), "{t}");
        let t = repondre("Commande shell pour copier a.txt dans b.txt").unwrap();
        assert!(t.contains("Si `b.txt` existe déjà"), "{t}");
    }

    /// Une suppression prévient avant le bloc, en français et en anglais ; les autres ne disent rien.
    #[test]
    fn supprimer_previent() {
        assert_eq!(repondre("commande bash pour supprimer a.txt").as_deref(), Some("Attention : cette commande supprime `a.txt` définitivement, sans passer par la Corbeille.\n\n```bash\nrm -- 'a.txt'\n```"));
        for q in ["bash command to delete old.log", "shell command to remove old.log"] {
            assert_eq!(repondre(q).as_deref(), Some("Warning: this deletes `old.log` for good, without going through the Trash.\n\n```bash\nrm -- 'old.log'\n```"));
        }
        assert!(!repondre("commande bash pour créer un dossier nommé sauvegardes").unwrap().contains("Attention"));
    }

    /// Chaque commande produite est lue par bash sans erreur.
    #[test]
    fn commandes_valides_pour_bash() {
        for q in ["Write a bash command that counts the lines of data.txt", "Create a file hello.txt containing hello world", "bash command to sort unique lines of noms.txt", "shell command to move old.log to archive.log"] {
            let c = commande(q).unwrap();
            let o = std::process::Command::new("bash").arg("-n").arg("-c").arg(&c).output().unwrap();
            assert!(o.status.success(), "{c}");
        }
    }
}
