// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les fonctions du JEPA code dans un framework : un composant React (19), un composant Vue (3, `<script setup>`),
//! une route Express (5). Les valeurs lues sont contrôlées ; les calculs qui pourraient dépasser les
//! entiers exacts de JavaScript ne sont pas écrits. Contrôle : `jepa_fonctions verifier-frameworks`.

use super::scripts::{controles, invite, messages, multiplie, BORNE};
use super::{comprendre, traduire, Recette, SEUILS, T};

pub const FRAMEWORKS: &[&str] = &["react", "vue", "express"];

/// « plus_grand_de_deux » → « plusGrandDeDeux ».
fn chameau(s: &str, majuscule: bool) -> String {
    let mut o = String::new();
    for (i, m) in s.split('_').enumerate() {
        let mut c = m.chars();
        match c.next() {
            Some(x) if i > 0 || majuscule => o.extend(x.to_uppercase().chain(c)),
            Some(x) => o.extend(std::iter::once(x).chain(c)),
            None => {}
        }
    }
    o
}

/// Ce que partagent les trois frameworks : la fonction, la lecture des valeurs et `calculer`.
/// `retrait` : devant chaque ligne (dans un composant Vue : rien).
fn calcul(r: &Recette, anglais: bool) -> Option<(String, String, Vec<String>)> {
    if multiplie(r) {
        return None;
    }
    let (nom, vars) = super::noms(r, anglais);
    let nom = chameau(&nom, false);
    let fonction = traduire(r, "javascript", &nom, &vars, None, anglais)?;
    let (entier, vide) = if anglais { ("A whole number is expected, at most 10 million.", "empty list") } else { ("Un nombre entier est attendu, au plus 10 millions.", "liste vide") };
    let types = r.types();
    let liste = types.contains(&T::L);
    let mut o = format!("{fonction}\nfunction lireEntier(texte) {{\n  const x = Number(texte);\n  if (texte.trim() === \"\" || !Number.isInteger(x) || Math.abs(x) > {BORNE}) {{\n    throw new Error(\"{entier}\");\n  }}\n  return x;\n}}\n\n");
    if liste {
        o += "function lireListe(texte) {\n  return texte.split(/[\\s,]+/).filter((x) => x !== \"\").map(lireEntier);\n}\n\n";
    }
    o += &format!("function calculer(saisies) {{\n");
    for (v, t) in vars.iter().zip(&types) {
        o += &format!("  const {v} = {}(saisies.{v});\n", if *t == T::L { "lireListe" } else { "lireEntier" });
    }
    for c in &controles(r, &vars) {
        o += &format!("  if ({}) {{\n    throw new Error(\"{}\");\n  }}\n", c.javascript(), messages(c, anglais));
    }
    let appel = format!("{nom}({})", vars.join(", "));
    let (oui, non) = if anglais { ("yes", "no") } else { ("oui", "non") };
    o += &match r.rend {
        T::D | T::LD | T::F => return None,
        T::N | T::S => format!("  return String({appel});\n"),
        T::B => format!("  return {appel} ? \"{oui}\" : \"{non}\";\n"),
        T::L | T::LS => format!("  const resultat = {appel};\n  return resultat.length === 0 ? \"{vide}\" : resultat.join(\" \");\n"),
    };
    o += "}\n";
    Some((o, nom, vars))
}

/// Le code dans le framework : (langage du bloc, code), ou `None` si le résultat pourrait être faux.
pub fn ecrire(r: &Recette, framework: &str, anglais: bool) -> Option<(&'static str, String)> {
    let (commun, nom, vars) = calcul(r, anglais)?;
    let composant = chameau(&super::noms(r, anglais).0, true);
    let invites: Vec<String> = r.params.iter().map(|p| invite(p, anglais).trim_end_matches(':').trim_end().to_string()).collect();
    let bouton = if anglais { "Compute" } else { "Calculer" };
    let initial = vars.iter().map(|v| format!("{v}: \"\"")).collect::<Vec<_>>().join(", ");
    Some(match framework {
        "react" => {
            let champs: String = vars
                .iter()
                .zip(&invites)
                .map(|(v, q)| format!("      <label>\n        {q}\n        <input\n          value={{saisies.{v}}}\n          onChange={{(e) => setSaisies({{ ...saisies, {v}: e.target.value }})}}\n        />\n      </label>\n"))
                .collect();
            (
                "jsx",
                format!("import {{ useState }} from \"react\";\n\n{commun}\nexport default function {composant}() {{\n  const [saisies, setSaisies] = useState({{ {initial} }});\n  const [reponse, setReponse] = useState(null);\n  const [erreur, setErreur] = useState(null);\n\n  function soumettre(evenement) {{\n    evenement.preventDefault();\n    try {{\n      setReponse(calculer(saisies));\n      setErreur(null);\n    }} catch (e) {{\n      setReponse(null);\n      setErreur(e.message);\n    }}\n  }}\n\n  return (\n    <form onSubmit={{soumettre}}>\n{champs}      <button type=\"submit\">{bouton}</button>\n      {{erreur !== null && <p role=\"alert\">{{erreur}}</p>}}\n      {{reponse !== null && <p role=\"status\">{{reponse}}</p>}}\n    </form>\n  );\n}}\n"),
            )
        }
        "vue" => {
            let champs: String = vars.iter().zip(&invites).map(|(v, q)| format!("    <label>\n      {q}\n      <input v-model=\"saisies.{v}\" />\n    </label>\n")).collect();
            (
                "vue",
                format!("<script setup>\nimport {{ reactive, ref }} from \"vue\";\n\n{commun}\nconst saisies = reactive({{ {initial} }});\nconst reponse = ref(null);\nconst erreur = ref(null);\n\nfunction soumettre() {{\n  try {{\n    reponse.value = calculer(saisies);\n    erreur.value = null;\n  }} catch (e) {{\n    reponse.value = null;\n    erreur.value = e.message;\n  }}\n}}\n</script>\n\n<template>\n  <form @submit.prevent=\"soumettre\">\n{champs}    <button type=\"submit\">{bouton}</button>\n    <p v-if=\"erreur !== null\" role=\"alert\">{{{{ erreur }}}}</p>\n    <p v-if=\"reponse !== null\" role=\"status\">{{{{ reponse }}}}</p>\n  </form>\n</template>\n"),
            )
        }
        "express" => {
            let route = super::noms(r, anglais).0.replace('_', "-");
            let lues = vars.iter().map(|v| format!("{v}: String(requete.query.{v} ?? \"\")")).collect::<Vec<_>>().join(", ");
            let exemple = vars.iter().zip(r.types()).map(|(v, t)| format!("{v}={}", if t == T::L { "1,2,3" } else { "2" })).collect::<Vec<_>>().join("&");
            let (dit, cle, cle_erreur) = if anglais { ("Try:", "result", "error") } else { ("Essayez :", "resultat", "erreur") };
            let _ = nom;
            (
                "javascript",
                format!("import express from \"express\";\n\n{commun}\nconst app = express();\n\n// {dit} /{route}?{exemple}\napp.get(\"/{route}\", (requete, reponse) => {{\n  try {{\n    reponse.json({{ {cle}: calculer({{ {lues} }}) }});\n  }} catch (e) {{\n    reponse.status(400).json({{ {cle_erreur}: e.message }});\n  }}\n}});\n\nconst port = process.env.PORT ?? 3000;\napp.listen(port, () => console.log(`http://localhost:${{port}}/{route}`));\n"),
            )
        }
        _ => return None,
    })
}

/// La demande d'un code de framework : (framework, demande de la fonction qu'il contient).
pub fn fonction_du_framework(demande: &str) -> Option<(&'static str, String)> {
    if demande.contains('\n') {
        return None;
    }
    let net = |m: &str| m.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let mots: Vec<&str> = demande.split_whitespace().collect();
    // Seulement ces mots devant « qui » : « un composant React Native qui… » ou « avec TypeScript » se taisent.
    const AVANT: &[&str] = &["écris", "écrire", "crée", "fais", "donne-moi", "write", "create", "make", "give", "me", "moi", "un", "une", "a", "an", "composant", "component", "route", "api", "serveur", "server", "page", "react", "vue", "vue.js", "vuejs", "react.js", "express", "express.js", "en", "in", "avec", "with", "using", "the", "code", "petit", "petite", "simple", "small", "j'ai", "besoin", "d'un", "d'une", "i", "need"];
    let d = mots.iter().take(12).position(|m| ["qui", "that", "which", "to", "pour"].contains(&net(m).as_str()))?;
    if !mots[..d].iter().all(|m| AVANT.contains(&net(m).as_str())) {
        return None;
    }
    // « en vue de » n'est pas Vue : il faut un composant, une page, une route… à côté.
    let nomme = |l: &[&str]| mots[..d].iter().any(|m| l.contains(&net(m).as_str()));
    let f = if nomme(&["react", "react.js"]) {
        "react"
    } else if nomme(&["vue", "vue.js", "vuejs"]) && nomme(&["composant", "component", "page", "code"]) {
        "vue"
    } else if nomme(&["express", "express.js"]) && nomme(&["route", "api", "serveur", "server", "code"]) {
        "express"
    } else {
        return None;
    };
    // Deux frameworks à la fois : lequel ?
    if [nomme(&["react", "react.js"]), nomme(&["vue", "vue.js", "vuejs"]), nomme(&["express", "express.js"])].iter().filter(|x| **x).count() > 1 {
        return None;
    }
    let anglais = ["that", "which", "to"].contains(&net(mots[d]).as_str());
    let suite = mots[d + 1..].join(" ");
    // La même lecture que pour un script : « affiche », « lit une liste et… ».
    let script = if anglais { format!("Write a JavaScript program {} {suite}", mots[d]) } else { format!("Écris un programme JavaScript qui {suite}") };
    Some((f, super::scripts::fonction_du_script(&script)?))
}

/// Le code demandé : (nom du framework, langage du bloc, code), ou `None`.
pub fn repondre(demande: &str) -> Option<(&'static str, &'static str, String)> {
    let (f, fonction) = fonction_du_framework(demande)?;
    let d = super::lire(&fonction)?;
    let (r, _) = comprendre(super::charge()?, &d.texte, SEUILS)?;
    if r.exemple {
        return None;
    }
    let (l, code) = ecrire(r, f, super::en_anglais(&fonction))?;
    Some((f, l, code))
}

#[cfg(test)]
mod essais {
    use super::super::recette;
    use super::*;

    #[test]
    fn lit_la_demande() {
        let f = |s: &str| fonction_du_framework(s).map(|x| x.0);
        assert_eq!(f("Écris un composant React qui calcule la somme d'une liste."), Some("react"));
        assert_eq!(f("Create a Vue component that finds the maximum of a list."), Some("vue"));
        assert_eq!(f("Écris une route Express qui dit si un nombre est premier."), Some("express"));
        for s in ["Écris un composant React Native qui calcule la somme d'une liste.", "Écris un composant Angular qui calcule la somme d'une liste.", "Écris un mémo en vue de la réunion qui approche.", "Écris un composant React avec TypeScript qui trie une liste.", "Le train express qui va à Lyon"] {
            assert_eq!(f(s), None, "{s}");
        }
    }

    #[test]
    fn ecrit_les_trois() {
        let r = recette("max_liste").unwrap();
        assert!(ecrire(r, "react", false).unwrap().1.contains("export default function MaxListe()"));
        assert!(ecrire(r, "vue", true).unwrap().1.contains("<script setup>"));
        assert!(ecrire(r, "express", true).unwrap().1.contains("app.get(\"/list-max\""));
        assert!(ecrire(recette("factorielle").unwrap(), "react", false).is_none());
    }
}
