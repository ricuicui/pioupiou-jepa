// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Une fonction à compléter : une consigne (« Complete the Python function… »), puis l'en-tête et sa docstring.
//! La réponse est la fonction entière, écrite par le JEPA des fonctions ou, à défaut, par sa meilleure hypothèse.
//! Si aucune recette n'a le bon nombre de paramètres, c'est l'hypothèse du JEPA lue sur la description seule, renommée,
//! même fausse, et jamais un squelette vide (09/12, Tony : « 0 silence », « améliore les notes », pas de remplissage).
//! Depuis le 28/11, ces demandes ne recevaient rien.

use crate::jepa_code::fonctions as f;

const ENTETES: &[&str] = &["async def ", "def ", "pub fn ", "fn ", "async function ", "function ", "public function ", "func "];

/// L'en-tête de la fonction à compléter : (ligne, nom, paramètres). C'est la dernière ligne d'en-tête : les fonctions
/// d'aide données avant restent comme elles sont.
fn entete(demande: &str) -> Option<(String, String, Vec<String>)> {
    demande.lines().rev().find_map(|l| {
        let t = l.trim_start();
        let reste = ENTETES.iter().find_map(|e| t.strip_prefix(e))?;
        let (nom, r) = reste.split_once('(')?;
        let nom = nom.trim();
        if nom.is_empty() || !nom.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        let dedans = r.rsplit_once(')').map_or(r, |x| x.0);
        let mut params = Vec::new();
        let mut prof = 0i32;
        let mut cour = String::new();
        for c in dedans.chars() {
            match c {
                '[' | '(' | '<' | '{' => prof += 1,
                ']' | ')' | '>' | '}' => prof -= 1,
                ',' if prof == 0 => {
                    params.push(std::mem::take(&mut cour));
                    continue;
                }
                _ => {}
            }
            cour.push(c);
        }
        params.push(cour);
        let params: Vec<String> = params
            .iter()
            .map(|p| p.split([':', '=']).next().unwrap_or("").trim().trim_start_matches(['$', '*', '&']).trim_start_matches("mut ").trim().to_string())
            .filter(|p| !p.is_empty() && p != "self")
            .collect();
        Some((t.trim_end().to_string(), nom.to_string(), params))
    })
}

/// La réponse contient la fonction demandée entière (son en-tête, avec le même nom).
pub fn contient_la_fonction(demande: &str, texte: &str) -> bool {
    entete(demande).is_some_and(|(_, n, _)| ENTETES.iter().any(|e| texte.contains(&format!("{e}{n}("))))
}

/// Le nom d'une fonction écrite, remplacé partout (appels récursifs compris), mot entier seulement.
fn renommer(code: &str, de: &str, vers: &str) -> String {
    if de == vers {
        return code.to_string();
    }
    let mut o = String::new();
    let mut reste = code;
    while let Some(i) = reste.find(de) {
        let avant = reste[..i].chars().next_back();
        let apres = reste[i + de.len()..].chars().next();
        let mot = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        o.push_str(&reste[..i]);
        o.push_str(if mot(avant) || mot(apres) { de } else { vers });
        reste = &reste[i + de.len()..];
    }
    o + reste
}

/// Le nom de la première fonction définie dans un code.
fn premier_nom(code: &str) -> Option<String> {
    code.lines().find_map(|l| {
        let t = l.trim_start();
        let r = ENTETES.iter().find_map(|e| t.strip_prefix(e))?;
        Some(r.split('(').next()?.trim().to_string())
    })
}

fn langage_de(ligne: &str) -> &'static str {
    let t = ligne.trim_start();
    if t.starts_with("def ") || t.starts_with("async def ") {
        "python"
    } else if t.starts_with("fn ") || t.starts_with("pub fn ") {
        "rust"
    } else if t.contains('$') || t.starts_with("public function ") {
        "php"
    } else if t.starts_with("func ") {
        "go"
    } else {
        "javascript"
    }
}

/// Les ordres d'arguments essayés : toutes les permutations jusqu'à 3 paramètres, l'ordre écrit au-delà.
fn ordres(k: usize) -> Vec<Vec<usize>> {
    match k {
        0 => vec![vec![]],
        1 => vec![vec![0]],
        2 => vec![vec![0, 1], vec![1, 0]],
        3 => vec![vec![0, 1, 2], vec![0, 2, 1], vec![1, 0, 2], vec![1, 2, 0], vec![2, 0, 1], vec![2, 1, 0]],
        _ => vec![(0..k).collect()],
    }
}

/// La recette qui passe tous les exemples écrits dans la question, essayée sur toutes celles du même nombre de
/// paramètres, dans tous les ordres (la première dans l'ordre des recettes si plusieurs passent). Le code est écrit
/// avec le nom et l'en-tête demandés.
fn par_les_exemples(demande: &str, nom: &str, params: &[String], ligne: &str, langage: &str) -> Option<String> {
    let d = f::lire_avec(demande, true)?;
    if d.exemples.is_empty() || d.exemples.iter().any(|(a, _)| a.len() != params.len()) {
        return None;
    }
    // Les recettes, puis les algorithmes assemblés par le JEPA combiner (source, filtre, transformation, résultat ; 09/12).
    // Construits une seule fois (le nom est remplacé par celui demandé).
    static ASSEMBLES: std::sync::OnceLock<Vec<(f::combiner::Combinaison, &'static f::Recette)>> = std::sync::OnceLock::new();
    let assembles = ASSEMBLES.get_or_init(|| f::combiner::Combinaison::toutes().into_iter().map(|c| (c, c.recette(None, true))).collect());
    // Avec peu d'exemples, une recette passe souvent par hasard (MBPP train, 09/12 : « smallest prime divisor » pris
    // pour « nombre de chiffres ») : d'abord celles qui portent le nom demandé ou dont la description nomme chaque pièce,
    // puis les autres.
    let passe = |r: &'static f::Recette| -> Option<(&'static f::Recette, Vec<usize>)> {
        if r.params.len() != params.len() {
            return None;
        }
        let o = ordres(params.len()).into_iter().find(|o| d.exemples.iter().all(|(a, att)| f::executer(r, &o.iter().map(|i| a[*i].clone()).collect::<Vec<_>>()).as_ref() == Some(att)))?;
        Some((r, o))
    };
    let mut nommes = f::RECETTES.iter().filter(|r| f::ressemblance_noms(nom, r) >= 0.5).chain(assembles.iter().filter(|(c, _)| f::combiner::nomme(c, &d.texte)).map(|(_, r)| *r));
    let (r, o) = nommes.find_map(passe).or_else(|| f::RECETTES.iter().chain(assembles.iter().map(|(_, r)| *r)).find_map(passe))?;
    let p: Vec<String> = o.iter().map(|i| params[*i].clone()).collect();
    let entete = d.signature.as_ref().map(|g| g.entete.clone()).unwrap_or_else(|| ligne.to_string());
    f::traduire(r, langage, nom, &p, Some(&entete), f::en_anglais(demande)).or_else(|| f::traduire(r, langage, nom, &p, None, f::en_anglais(demande)))
}

/// L'assemblage que nomme la description (« Count the vowels in the string »), avec le bon nombre de paramètres ;
/// s'il y a des exemples, il doit tous les passer (dans un ordre des paramètres).
fn par_la_description(demande: &str, nom: &str, params: &[String], ligne: &str, langage: &str) -> Option<String> {
    let d = f::lire_avec(demande, true)?;
    let (c, k) = f::combiner::lire_description(&d.texte)?;
    let r = c.recette(k, f::en_anglais(demande));
    if r.params.len() != params.len() {
        return None;
    }
    let o = if d.exemples.is_empty() {
        (0..params.len()).collect()
    } else {
        ordres(params.len()).into_iter().find(|o| d.exemples.iter().all(|(a, att)| a.len() == o.len() && f::executer(r, &o.iter().map(|i| a[*i].clone()).collect::<Vec<_>>()).as_ref() == Some(att)))?
    };
    let p: Vec<String> = o.iter().map(|i| params[*i].clone()).collect();
    let entete = d.signature.as_ref().map(|g| g.entete.clone()).unwrap_or_else(|| ligne.to_string());
    f::traduire(r, langage, nom, &p, Some(&entete), f::en_anglais(demande)).or_else(|| f::traduire(r, langage, nom, &p, None, f::en_anglais(demande)))
}

/// La fonction seulement si elle est vérifiée : une recette ou un assemblage qui passe tous les exemples de la question,
/// ou l'assemblage que nomme sa description (tour 3, 09/12). Elle passe devant toute autre réponse.
pub fn verifiee(demande: &str) -> Option<(String, String)> {
    if !crate::assistant::appels::fonction_a_completer(demande) {
        return None;
    }
    let (langage, x) = code_verifie(demande)?;
    Some(("code.completer".into(), format!("```{langage}\n{}\n```", x.trim_end())))
}

/// `verifiee` sans le bloc : (langage, code).
pub fn code_verifie(demande: &str) -> Option<(String, String)> {
    if !crate::assistant::appels::fonction_a_completer(demande) {
        return None;
    }
    let (ligne, nom, params) = entete(demande)?;
    let langage = langage_de(&ligne);
    let x = par_les_exemples(demande, &nom, &params, &ligne, langage).or_else(|| par_la_description(demande, &nom, &params, &ligne, langage))?;
    Some((langage.to_string(), x))
}

/// La fonction entière : (action, texte en bloc de code). `None` seulement si la demande n'est pas une fonction à compléter.
pub fn repondre(demande: &str) -> Option<(String, String)> {
    if !crate::assistant::appels::fonction_a_completer(demande) {
        return None;
    }
    let (ligne, nom, params) = entete(demande)?;
    let langage = langage_de(&ligne);
    // Le nom de la recette (« has_duplicates ») devient celui demandé ; avec le nombre de paramètres écrit.
    let renomme = |(l, code): (String, String)| -> Option<(String, String, usize)> {
        let n = premier_nom(&code)?;
        let code = renommer(&code, &n, &nom);
        let k = entete(code.lines().find(|x| x.contains(&format!("{nom}(")))?).map_or(0, |x| x.2.len());
        Some((l, code, k))
    };
    // Les exemples de la question (« >>> f(2) », « assert f(2) == 4 ») d'abord : la recette qui les passe tous.
    if let Some(x) = par_les_exemples(demande, &nom, &params, &ligne, langage) {
        return Some(("code.completer".into(), format!("```{langage}\n{}\n```", x.trim_end())));
    }
    // Puis la description, lue par le JEPA combiner (tour 3, 09/12) : l'assemblage qu'elle nomme, s'il passe les exemples.
    if let Some(x) = par_la_description(demande, &nom, &params, &ligne, langage) {
        return Some(("code.completer".into(), format!("```{langage}\n{}\n```", x.trim_end())));
    }
    let avec_signature = f::repondre(demande).or_else(|| f::hypothese(demande)).and_then(renomme);
    let ecrit = match avec_signature {
        Some(x) if x.2 == params.len() => Some(x),
        autre => {
            // Aucune recette de cette arité : l'hypothèse du JEPA sur la description seule (sans l'en-tête ni les appels).
            let description: Vec<&str> = demande.lines().filter(|l| !ENTETES.iter().any(|e| l.trim_start().starts_with(e)) && !l.contains(&format!("{nom}("))).collect();
            f::la_plus_proche(&format!("Write a {langage} function: {}", description.join("\n"))).and_then(renomme).or(autre)
        }
    };
    let (l, code, _) = ecrit?;
    let action = if l == "python" || l == langage { "code.completer" } else { "code.ecrire" };
    Some((action.into(), format!("```{l}\n{}\n```", code.trim_end())))
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn lit_l_entete_et_renomme() {
        let (l, n, p) = entete("Complete the function.\n\ndef aire(largeur: float, hauteur: float = 1.0) -> float:\n    \"\"\"Aire d'un rectangle.\"\"\"\n").unwrap();
        assert_eq!((n.as_str(), p), ("aire", vec!["largeur".to_string(), "hauteur".to_string()]));
        assert!(l.starts_with("def aire("));
        let (_, n, p) = entete("def f(m: Dict[str, int], k) -> List[int]:\n").unwrap();
        assert_eq!((n.as_str(), p.len()), ("f", 2));
        assert_eq!(renommer("def fact(n):\n    return n * fact(n - 1) if n else 1\nfactory = 2", "fact", "factorielle"), "def factorielle(n):\n    return n * factorielle(n - 1) if n else 1\nfactory = 2");
    }

    #[test]
    fn une_fonction_a_completer_recoit_la_fonction_entiere() {
        // Des exemples écrits ici, pas des questions d'un banc.
        let d = "Complete the Python function. Answer with the full function in a ```python block.\n\ndef plus_grand_nombre(valeurs):\n    \"\"\"\n    Write a function to find the largest number in a list.\n    assert plus_grand_nombre([3, 9, 2]) == 9\n    \"\"\"\n";
        let (_, t) = repondre(d).unwrap();
        assert!(t.starts_with("```python\n") && t.contains("def plus_grand_nombre(valeurs"), "{t}");
        assert!(contient_la_fonction(d, &t));
        // Aucune recette à 5 paramètres : l'hypothèse du JEPA renommée, jamais un squelette « return False ».
        let d = "def plus_grand_de_cinq(a, b, c, d, e) -> int:\n    \"\"\" Return the largest of the numbers.\n    \"\"\"\n";
        let (_, t) = repondre(d).unwrap();
        assert!(t.contains("def plus_grand_de_cinq(") && !t.contains("return 0\n"), "{t}");
        assert!(repondre("Écris une fonction Python qui trie une liste").is_none());
        // Les exemples tranchent : une description vague, mais deux exemples que seule la somme des chiffres passe.
        let d = "def truc(n):\n    \"\"\"Do the thing with n.\n    >>> truc(123)\n    6\n    >>> truc(905)\n    14\n    \"\"\"\n";
        let (_, t) = repondre(d).unwrap();
        assert!(t.contains("def truc(n") && t.contains("% 10"), "{t}");
        // Un algorithme assemblé (la somme des carrés des pairs), trouvé par les exemples seuls.
        let d = "def machin(xs):\n    \"\"\"Do it.\n    >>> machin([1, 2, 3, 4])\n    20\n    >>> machin([5, 6])\n    36\n    >>> machin([3])\n    0\n    \"\"\"\n";
        let t = par_les_exemples(d, "machin", &["xs".to_string()], "def machin(xs):", "python").unwrap_or_default();
        assert!(t.contains("def machin(xs") && t.contains("% 2"), "{t}");
    }
}
