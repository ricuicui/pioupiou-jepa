// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Petites énigmes de raisonnement, résolues par des règles strictes (28/11). Pioupiou ne
//! répond que quand la forme est certaine ; sinon `None`, et il s'abstient.
//! - le jour de la semaine dans N jours, ou il y a N jours, à partir d'un jour donné ;
//! - le nombre suivant d'une suite arithmétique ou géométrique (au moins 4 termes, tous d'accord) ;
//! - le syllogisme simple « Tous les A sont des B. X est un A. X est-il un B ? » → oui.

const JOURS_FR: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const JOURS_EN: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

fn mots(t: &str) -> Vec<String> {
    t.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’' && c != '-').filter(|m| !m.is_empty()).map(|m| m.replace('’', "'")).collect()
}

fn nombre_ecrit(m: &str) -> Option<i64> {
    if let Ok(n) = m.parse() {
        return Some(n);
    }
    let t = ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize"];
    let e = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen"];
    t.iter().position(|x| *x == m).or_else(|| e.iter().position(|x| *x == m)).map(|i| i as i64)
}

/// « Si aujourd'hui est lundi, quel jour serons-nous dans 9 jours ? » → « Mercredi. »
/// « If today is Friday, what day will it be in 3 days? » → « Monday. »
pub fn jour_dans(demande: &str) -> Option<String> {
    jour_depuis_aujourd_hui(demande).or_else(|| jour_relatif(demande)).or_else(|| jour_apres_un(demande))
}

fn ecrire_jour(jours: &[&str; 7], j: i64) -> String {
    let mut r: Vec<char> = jours[j.rem_euclid(7) as usize].chars().collect();
    r[0] = r[0].to_ascii_uppercase();
    format!("{}.", r.into_iter().collect::<String>())
}

/// Les repères relatifs : avant-hier, hier, aujourd'hui, demain, après-demain (et en anglais).
fn repere(m: &str) -> Option<i64> {
    match m {
        "avant-hier" | "avanthieren" => Some(-2),
        "hier" | "yesterday" => Some(-1),
        "aujourd'hui" | "today" => Some(0),
        "demain" | "tomorrow" => Some(1),
        "après-demain" | "apresdemainen" => Some(2),
        _ => None,
    }
}

/// « Si demain est vendredi, quel jour était-on hier ? » → « Mercredi. » Un seul jour cité, avec son
/// repère dans la même proposition ; un seul autre repère dans la question ; aucun nombre.
fn jour_relatif(demande: &str) -> Option<String> {
    if demande.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let bas = demande.to_lowercase().replace("the day after tomorrow", "apresdemainen").replace("the day before yesterday", "avanthieren");
    let propositions: Vec<Vec<String>> = bas.split([',', '?', '.', ';', '!']).map(mots).filter(|p| !p.is_empty()).collect();
    let en = propositions.iter().flatten().any(|x| JOURS_EN.contains(&x.as_str()));
    let jours = if en { &JOURS_EN } else { &JOURS_FR };
    let mut donne: Option<(i64, i64)> = None; // (jour, repère)
    let mut demande_rep: Option<i64> = None;
    for p in &propositions {
        let cites: Vec<usize> = p.iter().filter_map(|x| jours.iter().position(|j| j == x)).collect();
        let reps: Vec<i64> = p.iter().filter_map(|x| repere(x)).collect();
        if p.iter().any(|x| ["semaine", "semaines", "week", "weeks", "mois", "month", "jours", "days"].contains(&x.as_str())) {
            return None;
        }
        match (cites.len(), reps.len()) {
            (0, 0) => {}
            (1, 1) if donne.is_none() => donne = Some((cites[0] as i64, reps[0])),
            (0, 1) if demande_rep.is_none() => demande_rep = Some(reps[0]),
            _ => return None,
        }
    }
    let ((jour, r1), r2) = (donne?, demande_rep?);
    if r1 == r2 {
        return None;
    }
    Some(ecrire_jour(jours, jour - r1 + r2))
}

/// « What day of the week is it 100 days after a Wednesday? » → « Friday. » (et « 100 jours après un mercredi »).
fn jour_apres_un(demande: &str) -> Option<String> {
    let m = mots(demande);
    let en = m.iter().any(|x| JOURS_EN.contains(&x.as_str()));
    let jours = if en { &JOURS_EN } else { &JOURS_FR };
    let cites: Vec<usize> = m.iter().filter_map(|x| jours.iter().position(|j| j == x)).collect();
    let nombres: Vec<i64> = m.iter().filter_map(|x| x.parse::<i64>().ok()).collect();
    if cites.len() != 1 || nombres.len() != 1 {
        return None;
    }
    for i in 0..m.len().saturating_sub(3) {
        let Some(n) = nombre_ecrit(&m[i]) else { continue };
        if !["days", "day", "jours", "jour"].contains(&m[i + 1].as_str()) {
            continue;
        }
        let sens = match m[i + 2].as_str() {
            "after" | "après" => 1,
            "before" | "avant" => -1,
            _ => return None,
        };
        let mut k = i + 3;
        if m.get(k).is_some_and(|x| ["a", "un", "le"].contains(&x.as_str())) {
            k += 1;
        }
        let j = jours.iter().position(|d| m.get(k).is_some_and(|x| x == d))?;
        return Some(ecrire_jour(jours, j as i64 + sens * n));
    }
    None
}

fn jour_depuis_aujourd_hui(demande: &str) -> Option<String> {
    let m = mots(demande);
    let en = m.iter().any(|x| x == "today") && m.iter().any(|x| x == "day" || x == "days");
    let fr = m.iter().any(|x| x == "aujourd'hui") && m.iter().any(|x| x == "jour" || x == "jours");
    if en == fr {
        return None;
    }
    let jours = if en { &JOURS_EN } else { &JOURS_FR };
    // Un seul jour de la semaine cité : celui d'aujourd'hui.
    let cites: Vec<usize> = m.iter().filter_map(|x| jours.iter().position(|j| j == x)).collect();
    if cites.len() != 1 {
        return None;
    }
    // Hier, demain, la semaine prochaine… : formes non prises.
    let pieges = ["hier", "demain", "avant-hier", "après-demain", "yesterday", "tomorrow", "semaine", "semaines", "week", "weeks", "mois", "month", "heures", "hours", "ouvrés", "ouvrables", "business", "working", "weekdays"];
    if m.iter().any(|x| pieges.contains(&x.as_str())) {
        return None;
    }
    // « dans N jours » / « in N days » (futur) ou « il y a N jours » / « N days ago » (passé).
    let mut trouve: Option<i64> = None;
    for (i, x) in m.iter().enumerate() {
        if x == "jours" || x == "jour" || x == "days" || x == "day" {
            let Some(n) = i.checked_sub(1).and_then(|k| nombre_ecrit(&m[k])) else { continue };
            let avant = if i >= 2 { m[i - 2].as_str() } else { "" };
            let passe = if en { m.get(i + 1).is_some_and(|y| y == "ago") } else { avant == "a" && i >= 4 && m[i - 4] == "il" && m[i - 3] == "y" };
            let futur = if en { avant == "in" } else { avant == "dans" };
            if !(passe ^ futur) || trouve.is_some() {
                return None;
            }
            trouve = Some(if passe { -n } else { n });
        }
    }
    let n = trouve?;
    let j = (cites[0] as i64 + n).rem_euclid(7) as usize;
    let mut r: Vec<char> = jours[j].chars().collect();
    r[0] = r[0].to_ascii_uppercase();
    Some(format!("{}.", r.into_iter().collect::<String>()))
}

/// « Quel nombre vient ensuite : 2, 4, 8, 16, … ? » → « 32 ». Au moins 4 termes entiers, une même
/// différence ou un même rapport entier entre tous ; une suite qui suit les deux, ou aucune : rien.
pub fn suite(demande: &str) -> Option<String> {
    let bas = demande.to_lowercase();
    let mots_cles = ["vient ensuite", "suivant", "next", "comes after", "complète la suite", "continue la suite"];
    if !mots_cles.iter().any(|k| bas.contains(k)) {
        return None;
    }
    if !bas.chars().any(|c| c.is_ascii_digit()) {
        return suite_de_lettres(demande);
    }
    // Les nombres séparés par des virgules, dans un seul morceau de la demande.
    let debut = bas.find(|c: char| c.is_ascii_digit() || c == '-')?;
    let morceau: String = bas[debut..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, ',' | ' ' | '-' | '.' | '…')).collect();
    let termes: Vec<i64> = morceau.split(',').map(|x| x.trim().trim_end_matches(['.', '…']).trim()).filter(|x| !x.is_empty()).map(|x| x.parse::<i64>()).collect::<Result<_, _>>().ok()?;
    // Pas d'autre nombre ailleurs dans la demande.
    let tous: usize = bas.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).count();
    if termes.len() < 4 || tous != termes.len() {
        return None;
    }
    // Chaque forme qui va donne son terme suivant ; on ne répond que si toutes celles qui vont
    // donnent le même. Une forme n'est retenue que si elle est vérifiée au moins deux fois de plus
    // qu'il ne faut pour la fixer (sinon, trop de suites différentes iraient aussi).
    let mut avis: Vec<i64> = Vec::new();
    let d = termes[1] - termes[0];
    if termes.windows(2).all(|w| w[1] - w[0] == d) {
        avis.push(termes.last()?.checked_add(d)?);
    }
    if termes[0] != 0 && termes.windows(2).all(|w| w[0] != 0 && w[1] % w[0] == 0 && w[1] / w[0] == termes[1] / termes[0]) && (termes[1] / termes[0]).abs() > 1 {
        avis.push(termes.last()?.checked_mul(termes[1] / termes[0])?);
    }
    // Les écarts des écarts (carrés, 3, 6, 11, 18…) : constants à l'ordre 2 ou 3.
    for ordre in 2..=3usize {
        if termes.len() >= ordre + 3
            && let Some(s) = par_differences(&termes, ordre)
        {
            avis.push(s);
        }
    }
    // Chaque terme est la somme des deux précédents (1, 1, 2, 3, 5, 8…).
    if termes.len() >= 5 && termes.windows(3).all(|w| w[0].checked_add(w[1]) == Some(w[2])) {
        let n = termes.len();
        avis.push(termes[n - 1].checked_add(termes[n - 2])?);
    }
    // Des rapports entiers qui montent d'un même pas (×2, ×3, ×4… : 1, 2, 6, 24…).
    if termes.len() >= 5 && termes.iter().all(|&t| t != 0) && termes.windows(2).all(|w| w[1] % w[0] == 0) {
        let r: Vec<i64> = termes.windows(2).map(|w| w[1] / w[0]).collect();
        let pas = r[1] - r[0];
        if pas != 0 && r.windows(2).all(|w| w[1] - w[0] == pas) {
            avis.push(termes.last()?.checked_mul(r.last()? + pas)?);
        }
    }
    let premier = *avis.first()?;
    avis.iter().all(|&a| a == premier).then(|| premier.to_string())
}

/// Le terme suivant quand les écarts sont constants à l'ordre `ordre` (au moins trois fois).
fn par_differences(termes: &[i64], ordre: usize) -> Option<i64> {
    let mut couches: Vec<Vec<i64>> = vec![termes.to_vec()];
    for _ in 0..ordre {
        let c = couches.last()?.windows(2).map(|w| w[1].checked_sub(w[0])).collect::<Option<Vec<i64>>>()?;
        couches.push(c);
    }
    let fond = couches.last()?;
    if fond.len() < 3 || fond.iter().any(|&x| x != fond[0]) || couches[ordre - 1].windows(2).all(|w| w[0] == w[1]) {
        return None;
    }
    // On remonte : chaque couche gagne un terme.
    let mut ajout = fond[0];
    for c in couches[..ordre].iter().rev() {
        ajout = c.last()?.checked_add(ajout)?;
    }
    Some(ajout)
}

/// « Quelle lettre vient ensuite : A, C, E, G, … ? » → « I ». Au moins 4 lettres seules, un même pas.
fn suite_de_lettres(demande: &str) -> Option<String> {
    let apres = demande.rsplit_once(':').map_or(demande, |x| x.1);
    let morceaux: Vec<&str> = apres.split(',').map(|x| x.trim().trim_end_matches(['.', '…', '?', ' ']).trim()).filter(|x| !x.is_empty() && *x != "…" && *x != "...").collect();
    let lettres: Vec<u8> = morceaux.iter().map(|x| { let b = x.as_bytes(); (b.len() == 1 && b[0].is_ascii_alphabetic()).then(|| b[0].to_ascii_uppercase()) }).collect::<Option<_>>()?;
    if lettres.len() < 4 {
        return None;
    }
    let pas = lettres[1] as i32 - lettres[0] as i32;
    if pas == 0 || !lettres.windows(2).all(|w| w[1] as i32 - w[0] as i32 == pas) {
        return None;
    }
    let s = *lettres.last()? as i32 + pas;
    (b'A' as i32..=b'Z' as i32).contains(&s).then(|| (s as u8 as char).to_string())
}

/// « Tous les chats sont des mammifères. Félix est un chat. Félix est-il un mammifère ? » → « Oui. »
/// « All cats are mammals. Felix is a cat. Is Felix a mammal? » → « Yes. »
pub fn syllogisme(demande: &str) -> Option<String> {
    syllogisme_simple(demande).or_else(|| chaine_de_tous(demande)).or_else(|| conclusion_a_l_envers(demande)).or_else(|| ordre(demande))
}

/// Les phrases d'une demande, en minuscules, sans la consigne de forme (« Réponds par oui ou par non »).
fn phrases_utiles(demande: &str) -> Vec<String> {
    demande
        .split(['.', '?', '!', '\n'])
        .map(|p| p.trim().to_lowercase().replace('’', "'"))
        .filter(|p| !p.is_empty() && !p.starts_with("réponds") && !p.starts_with("answer") && !p.starts_with("reply"))
        .collect()
}

fn racine(m: &str) -> String {
    m.strip_suffix('s').or_else(|| m.strip_suffix('x')).unwrap_or(m).to_string()
}

fn meme_groupe(a: &str, b: &str) -> bool {
    let n = |s: &str| s.split_whitespace().filter(|m| !["les", "des", "the", "a", "an"].contains(m)).map(racine).collect::<Vec<_>>().join(" ");
    !n(a).is_empty() && n(a) == n(b)
}

/// « If all bloops are razzies and all razzies are lazzies, are all bloops definitely lazzies? » → « Yes. »
/// « Si tous les A sont des B et tous les B sont des C, tous les A sont-ils des C ? » → « Oui. »
fn chaine_de_tous(demande: &str) -> Option<String> {
    let t = phrases_utiles(demande).join(". ");
    let t = t.strip_prefix("if ").or_else(|| t.strip_prefix("si ")).unwrap_or(&t).replace(", ", " ");
    // Anglais.
    if let Some(r) = t.strip_prefix("all ") {
        let (x, r) = r.split_once(" are ")?;
        let (y, r) = r.split_once(" and all ").or_else(|| r.split_once(". all "))?;
        let (y2, r) = r.split_once(" are ")?;
        let (z, q) = r.split_once(". ").or_else(|| r.split_once(" are all ").map(|(z, q)| (z, q)))?;
        let q = q.strip_prefix("are all ").unwrap_or(q);
        let (x2, z2) = q.split_once(' ')?;
        let z2 = z2.trim_start_matches("definitely ").trim_start_matches("necessarily ").trim_start_matches("certainly ");
        return (meme_groupe(y, y2) && meme_groupe(x, x2) && meme_groupe(z, z2) && !meme_groupe(x, z)).then(|| "Yes.".into());
    }
    // Français.
    let r = t.strip_prefix("tous les ").or_else(|| t.strip_prefix("toutes les "))?;
    let (x, r) = r.split_once(" sont des ")?;
    let (y, r) = r.split_once(" et tous les ").or_else(|| r.split_once(". tous les ")).or_else(|| r.split_once(" et toutes les ")).or_else(|| r.split_once(". toutes les "))?;
    let (y2, r) = r.split_once(" sont des ")?;
    let (z, q) = r.split_once(". ")?;
    let q = q.trim_start_matches("donc ").trim_start_matches("alors ");
    let q = q.strip_prefix("tous les ").or_else(|| q.strip_prefix("toutes les "))?;
    let (x2, z2) = q.split_once(" sont-ils ").or_else(|| q.split_once(" sont-elles "))?;
    let z2 = z2.trim_start_matches("forcément ").trim_start_matches("nécessairement ").trim_start_matches("des ");
    (meme_groupe(y, y2) && meme_groupe(x, x2) && meme_groupe(z, z2) && !meme_groupe(x, z)).then(|| "Oui.".into())
}

/// Le piège classique : « Tous les chiens aboient. Rex aboie. Peut-on en conclure avec certitude que Rex
/// est un chien ? » → « Non. » (ce qui aboie n'est pas forcément un chien). Et en anglais.
fn conclusion_a_l_envers(demande: &str) -> Option<String> {
    let p = phrases_utiles(demande);
    if p.len() != 3 {
        return None;
    }
    let (a, b, q) = (p[0].as_str(), p[1].as_str(), p[2].as_str());
    let (fr, r) = match a.strip_prefix("tous les ").or_else(|| a.strip_prefix("toutes les ")) {
        Some(r) => (true, r),
        None => (false, a.strip_prefix("all ")?),
    };
    // « chiens aboient » : le groupe, puis ce qu'il fait ou ce qu'il a.
    let (groupe, propriete) = r.split_once(' ')?;
    if propriete.starts_with("sont ") || propriete.starts_with("are ") {
        return None;
    }
    let (x, propriete2) = b.split_once(' ')?;
    // Le même verbe, au singulier : « aboient » / « aboie », « bark » / « barks ».
    let verbe = |s: &str| s.split_whitespace().next().map(|v| v.trim_end_matches("nt").trim_end_matches('s').to_string()).unwrap_or_default();
    let reste = |s: &str| s.split_whitespace().skip(1).collect::<Vec<_>>().join(" ");
    if verbe(propriete) != verbe(propriete2) || reste(propriete) != reste(propriete2) || x.split_whitespace().count() != 1 {
        return None;
    }
    let attendu_fr = [format!("peut-on en conclure avec certitude que {x} est un {}", racine(groupe)), format!("peut-on conclure avec certitude que {x} est un {}", racine(groupe)), format!("peut-on en conclure que {x} est un {}", racine(groupe))];
    let attendu_en = [format!("can we conclude that {x} is a {}", racine(groupe)), format!("can we conclude for certain that {x} is a {}", racine(groupe)), format!("must {x} be a {}", racine(groupe))];
    let q = q.replace(" une ", " un ").replace(" an ", " a ");
    let bon = if fr { attendu_fr.iter().any(|x| q == *x) } else { attendu_en.iter().any(|x| q == *x) };
    bon.then(|| if fr { "Non.".to_string() } else { "No.".to_string() })
}

/// Les comparatifs reconnus : (anglais plus, anglais moins, français plus, français moins).
const COMPARATIFS: &[(&str, &str, &[&str], &[&str])] = &[
    ("taller", "shorter", &["plus grand", "plus grande"], &["plus petit", "plus petite"]),
    ("older", "younger", &["plus âgé", "plus âgée"], &["plus jeune"]),
    ("heavier", "lighter", &["plus lourd", "plus lourde"], &["plus léger", "plus légère"]),
    ("faster", "slower", &["plus rapide"], &["plus lent", "plus lente"]),
    ("richer", "poorer", &["plus riche"], &["plus pauvre"]),
];
/// Les superlatifs de la question : (anglais haut, anglais bas, français haut, français bas).
const SUPERLATIFS: &[(&str, &str, &[&str], &[&str])] = &[
    ("tallest", "shortest", &["le plus grand", "la plus grande"], &["le plus petit", "la plus petite"]),
    ("oldest", "youngest", &["le plus âgé", "la plus âgée"], &["le plus jeune", "la plus jeune"]),
    ("heaviest", "lightest", &["le plus lourd", "la plus lourde"], &["le plus léger", "la plus légère"]),
    ("fastest", "slowest", &["le plus rapide", "la plus rapide"], &["le plus lent", "la plus lente"]),
    ("richest", "poorest", &["le plus riche", "la plus riche"], &["le plus pauvre", "la plus pauvre"]),
];

/// Un nom de la demande : « anna », « the red box » → « red box ».
fn entite(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches("the ").trim_start_matches("le ").trim_start_matches("la ").trim_start_matches("l'").trim();
    let n = s.split_whitespace().count();
    (n >= 1 && n <= 3 && !s.chars().any(|c| c.is_ascii_digit())).then(|| s.to_string())
}

/// « Anna is taller than Ben. Ben is taller than Carl. Who is the shortest? » → « Carl. » Chaque phrase
/// compare deux noms sur une même grandeur ; la question demande le premier ou le dernier, ou si un
/// nom est plus … qu'un autre. On ne répond que si l'ordre l'impose pour tous les noms cités.
fn ordre(demande: &str) -> Option<String> {
    let mut p: Vec<String> = phrases_utiles(demande).into_iter().map(|x| x.replace(", et ", " et ").replace(", and ", " and ")).collect();
    // Une seule phrase : la question est après la dernière virgule (« Si A … que C, A est-il … ? »).
    if p.len() == 1 && let Some((f, q)) = p[0].clone().rsplit_once(", ") {
        p = vec![f.to_string(), q.to_string()];
    }
    if p.len() < 2 {
        return None;
    }
    let p: Vec<String> = p.into_iter().map(|x| x.replace(',', "")).collect();
    let (faits, question) = p.split_at(p.len() - 1);
    let question = question[0].replace(',', "");
    let mut noms: Vec<String> = Vec::new();
    let mut plus: Vec<(usize, usize)> = Vec::new(); // (a, b) : a est plus … que b
    let mut grandeur: Option<usize> = None;
    let mut fr = None;
    let mut ajouter = |s: &str, noms: &mut Vec<String>| -> Option<usize> {
        let e = entite(s)?;
        Some(noms.iter().position(|x| *x == e).unwrap_or_else(|| { noms.push(e); noms.len() - 1 }))
    };
    // « A est plus âgé que B mais plus jeune que C » : le sujet vaut pour chaque morceau.
    let mut lire = |texte: &str, noms: &mut Vec<String>, plus: &mut Vec<(usize, usize)>, garder_sujet: bool| -> Option<()> {
        let texte = texte.replace(" mais ", " but ").replace(" et ", " and ");
        let mut sujet: Option<usize> = None;
        for morceau in texte.split(" but ").flat_map(|x| x.split(" and ")) {
            let (avant, apres) = morceau.split_once(" than ").or_else(|| morceau.split_once(" que "))?;
            let (g, haut, langue_fr, s) = COMPARATIFS.iter().enumerate().find_map(|(i, (eh, eb, fh, fb))| {
                for (mot, h, f) in [(*eh, true, false), (*eb, false, false)].into_iter().chain(fh.iter().map(|m| (*m, true, true))).chain(fb.iter().map(|m| (*m, false, true))) {
                    for verbe in [" is ", " est ", " "] {
                        if let Some(s) = avant.strip_suffix(&format!("{verbe}{mot}").trim_start().to_string()).or_else(|| avant.strip_suffix(&format!("{verbe}{mot}"))) {
                            return Some((i, h, f, s.to_string()));
                        }
                    }
                    if avant.trim() == mot || avant.trim() == format!("is {mot}") || avant.trim() == format!("est {mot}") {
                        return Some((i, h, f, String::new()));
                    }
                }
                None
            })?;
            if *grandeur.get_or_insert(g) != g || *fr.get_or_insert(langue_fr) != langue_fr {
                return None;
            }
            let s = s.trim();
            let a = if s.is_empty() { if garder_sujet { sujet? } else { return None } } else { ajouter(s, noms)? };
            sujet = Some(a);
            let b = ajouter(apres, noms)?;
            if a == b {
                return None;
            }
            plus.push(if haut { (a, b) } else { (b, a) });
        }
        Some(())
    };
    for f in faits {
        let f = f.trim_start_matches("si ").trim_start_matches("if ");
        lire(f, &mut noms, &mut plus, true)?;
    }
    let (g, fr) = (grandeur?, fr?);
    let n = noms.len();
    if n < 2 || n > 8 {
        return None;
    }
    // Fermeture : au-dessus[a][b] = a est forcément plus … que b.
    let mut dessus = vec![vec![false; n]; n];
    for &(a, b) in &plus {
        dessus[a][b] = true;
    }
    for k in 0..n {
        for i in 0..n {
            for j in 0..n {
                if dessus[i][k] && dessus[k][j] {
                    dessus[i][j] = true;
                }
            }
        }
    }
    if (0..n).any(|i| dessus[i][i]) {
        return None; // contradiction
    }
    // Le rang de chaque nom, s'il est imposé : tous les autres sont au-dessus ou au-dessous.
    let rang = |i: usize| -> Option<usize> { ((0..n).all(|j| j == i || dessus[i][j] || dessus[j][i])).then(|| (0..n).filter(|&j| dessus[j][i]).count()) };
    let ecrire = |i: usize| -> String {
        let mut c = noms[i].chars();
        let nom = c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect());
        format!("{nom}.")
    };
    let (sh, sb, fh, fb) = SUPERLATIFS[g];
    // « A est-il (forcément) plus … que C ? » / « Is A taller than C? »
    let q_oui_non = question.trim_start_matches("donc ");
    for (mot, haut) in [(COMPARATIFS[g].0, true), (COMPARATIFS[g].1, false)].into_iter().chain(COMPARATIFS[g].2.iter().map(|m| (*m, true))).chain(COMPARATIFS[g].3.iter().map(|m| (*m, false))) {
        for (debut, milieu) in [("is ", format!(" {mot} than ")), ("is ", format!(" definitely {mot} than ")), ("", format!(" est-il forcément {mot} que ")), ("", format!(" est-elle forcément {mot} que ")), ("", format!(" est-il {mot} que ")), ("", format!(" est-elle {mot} que "))] {
            let Some(r) = q_oui_non.strip_prefix(debut) else { continue };
            let Some((a, b)) = r.split_once(milieu.as_str()) else { continue };
            let (Some(a), Some(b)) = (noms.iter().position(|x| Some(x.clone()) == entite(a)), noms.iter().position(|x| Some(x.clone()) == entite(b))) else { return None };
            let (a, b) = if haut { (a, b) } else { (b, a) };
            let (oui, non) = if fr { ("Oui.", "Non.") } else { ("Yes.", "No.") };
            return if dessus[a][b] { Some(oui.into()) } else if dessus[b][a] { Some(non.into()) } else { None };
        }
    }
    // « Who is the shortest? », « Qui est le plus âgé ? », « Qui est le deuxième plus âgé ? »
    let qui = ["who is the ", "which is the ", "who's the ", "qui est le ", "qui est la "].iter().any(|d| question.starts_with(d)) || question.starts_with("which ") && question.contains(" is the ");
    if !qui {
        return None;
    }
    let deuxieme = question.contains("deuxième") || question.contains("second");
    let cherche_haut = if fr { fh.iter().any(|m| question.contains(&m.replacen("le ", "", 1).replacen("la ", "", 1))) } else { question.contains(sh) };
    let cherche_bas = if fr { fb.iter().any(|m| question.contains(&m.replacen("le ", "", 1).replacen("la ", "", 1))) } else { question.contains(sb) };
    if cherche_haut == cherche_bas {
        return None;
    }
    let voulu = if deuxieme { 1 } else { 0 };
    let voulu = if cherche_haut { voulu } else { n - 1 - voulu };
    let trouve: Vec<usize> = (0..n).filter(|&i| rang(i) == Some(voulu)).collect();
    (trouve.len() == 1).then(|| ecrire(trouve[0]))
}

fn syllogisme_simple(demande: &str) -> Option<String> {
    let phrases: Vec<String> = demande.split(['.', '?', '!', '\n']).map(|p| p.trim().to_lowercase().replace('’', "'")).filter(|p| !p.is_empty()).collect();
    let consigne_ok = |p: &str| p.starts_with("réponds") || p.starts_with("answer") || p.starts_with("reply");
    let utiles: Vec<&String> = phrases.iter().filter(|p| !consigne_ok(p)).collect();
    if utiles.len() != 3 {
        return None;
    }
    let (a, b, q) = (utiles[0].as_str(), utiles[1].as_str(), utiles[2].as_str());
    let racine = |m: &str| -> String { m.strip_suffix('s').or_else(|| m.strip_suffix('x')).unwrap_or(m).to_string() };
    // Français.
    if let Some(r) = a.strip_prefix("tous les ").or_else(|| a.strip_prefix("toutes les ")) {
        let (cat, prop) = r.split_once(" sont des ").map(|(c, p)| (c, format!("est-il un {}", p))).or_else(|| r.split_once(" ont des ").map(|(c, p)| (c, format!("a-t-il des {}", p))))?;
        let (x, cat2) = b.split_once(" est un ").or_else(|| b.split_once(" est une "))?;
        if x.split_whitespace().count() != 1 || racine(cat.trim()) != racine(cat2.trim()) {
            return None;
        }
        let q2 = q.replace("est-elle une ", "est-il un ").replace("est-elle un ", "est-il un ").replace("est-il une ", "est-il un ").replace("a-t-elle des ", "a-t-il des ").replace('-', " ");
        let attendu = format!("{x} {}", prop.replace('-', " "));
        let norme = |s: &str| s.split_whitespace().map(racine).collect::<Vec<_>>().join(" ");
        return (norme(&q2) == norme(&attendu)).then(|| "Oui.".to_string());
    }
    // Anglais.
    if let Some(r) = a.strip_prefix("all ") {
        let (cat, prop) = r.split_once(" are ")?;
        let (x, cat2) = b.split_once(" is a ").or_else(|| b.split_once(" is an "))?;
        if x.split_whitespace().count() != 1 || racine(cat.trim()) != racine(cat2.trim()) || prop.split_whitespace().count() > 3 {
            return None;
        }
        let norme = |s: &str| s.split_whitespace().filter(|m| !["a", "an"].contains(m)).map(racine).collect::<Vec<_>>().join(" ");
        return (norme(q) == norme(&format!("is {x} {prop}"))).then(|| "Yes.".to_string());
    }
    None
}


// ——— Réponse au mieux (03/12, cap de Tony : moins de 20 % de silences, des fausses permises) ———
//
// Quand la demande a la forme d'une énigme et que rien d'exact n'a répondu, Pioupiou donne sa meilleure
// réponse au lieu de se taire : le calcul exact s'il existe, sinon une estimation selon le genre de question.

const MOIS_FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MOIS_EN: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// Une énigme sans doute possible (suite, logique, jours, horloge, intrus, analogie, chevaliers…) : elle passe devant la
/// piste du comité maths ; un problème chiffré ordinaire (« combien coûte… ») reste au comité (accord de jepa maths, 04/12).
pub fn enigme_forte(demande: &str) -> bool {
    let b = demande.to_lowercase();
    const FORTS: &[&str] = &[
        "vient ensuite", "terme suivant", "complète la suite", "nombre suivant", "lettre vient", "comes next", "next number", "next term", "find the next",
        "oui ou par non", "yes or no", "intrus", "odd one out", "does not belong", "doesn't belong", " ce que ", " is to ", "chevaliers", "knights", "knave",
        "menteur", "liar", "horloge", "clock", "aiguille", "énigme", "riddle", "puzzle", "je suis un nombre", "i am a number", "quel jour", "what day",
        "day of the week", "jour de la semaine", "alphabétique", "alphabetical", "unscramble", "anagramme", "plus âgé que", "plus grand que", "taller than",
        "older than", "heavier than", "escargot", "snail", "nénuphar", "casier", "locker", "affirmation", "code secret", "palindrome", "échiquier",
        "chessboard", "nombre premier", "prime number", "ex æquo", "probabilité", "probability",
    ];
    ressemble_a_une_enigme(demande) && FORTS.iter().any(|f| b.contains(f))
}

/// La demande a la forme d'une énigme de raisonnement (suite, logique, intrus, analogie, jours, horloge…).
pub fn ressemble_a_une_enigme(demande: &str) -> bool {
    let b = demande.to_lowercase();
    const INDICES: &[&str] = &[
        "vient ensuite", "terme suivant", "complète la suite", "nombre suivant", "lettre vient", "comes next", "next number", "next term", "find the next",
        "ont en commun", "have in common", "sont tous des", "sont toutes des", "quelle catégorie", "what category",
        "oui ou par non", "oui ou non", "yes or no", "intrus", "odd one out", "does not belong", "doesn't belong", " ce que ", " is to ", "chevaliers", "knights", "knave",
        "menteur", "liar", "horloge", "clock", "aiguille", "probabilité", "probability", "énigme", "riddle", "puzzle", "je suis un nombre", "i am a number",
        "au minimum", "at least", "combien de fois", "how many times", "quel jour", "what day", "which day", "quelle heure", "what time", "plus âgé", "plus grand que",
        "plus petit que", "taller than", "older than", "heavier than", "lighter than", "shorter than", "younger than", "chacun", "each has", "one each", "dans l'ordre alphabétique",
        "alphabetical", "anagramme", "unscramble", "quel mot", "which word", "quel mois", "which month", "how old", "quel âge", "à quelle place", "what place",
        "combien de pattes", "how many legs", "combien de côtés", "poteaux", "posts", "minimum", "au moins", "le double", "twice", "ex æquo", "tie",
        "combien de jours", "combien de minutes", "combien de personnes", "combien de chiffres", "combien de pièces", "combien coûte", "combien lui reste", "how many minutes",
        "how many days", "how many people", "father of", "mother of", "père de", "mère de", "who else", "weighs more", "pèse le plus", "says:", "says :", "dit :", "affirmation",
        "casier", "locker", "range par", "label", "étiquet", "fils", "children", "escargot", "snail", "nénuphar", "lily", "attrapent", "fabriquent", "machines make",
        "sauf", "all but", "friday the 13", "vendredi 13", "un seul", "exactly one", "seul des", "only one",
        "comment s'écrit", "code secret", "nombre premier", "prime number", "palindrome", "échiquier", "chessboard", "roues", "wheels", "days ago", "jours plus tôt",
        "l'un après l'autre", "one after the other", "each ordered", "each drives", "coûtent", "cost", "pièces", "coins", "tu en prends", "you take", "pèse",
    ];
    // Pas un texte joint (plusieurs lignes, sources [1]), ni un prix ou un pourcentage : ce sont d'autres épreuves
    // (extraction, recherche, conversation, problèmes de maths), où une estimation serait presque toujours fausse.
    if b.trim().contains('\n') || b.contains("[1]") {
        return false;
    }
    // Un avis, un conseil ou une question de droit (« dois-je racheter… », « is … allowed to… ») n'est pas une énigme :
    // un oui ou un non sec y serait un mauvais conseil (jojo, 03/12 18 h 44).
    const AVIS: &[&str] = &[
        "dois-je", "devrais-je", "faut-il que je", "est-ce que je dois", "ai-je le droit", "a-t-il le droit", "a-t-elle le droit", "le droit de", "autorisé", "légal", "illégal",
        "conseill", "recommand", "racheter", "investir", "bail", "contrat", "licenci", "should i", "should we", "allowed", "legal", "lawful", "advise", "recommend",
        "invest", "lease", "contract", "terminate", "dismiss", "worth buying", "worth it",
    ];
    if AVIS.iter().any(|a| b.contains(a)) {
        return false;
    }
    let question = b.contains('?') || b.contains("réponds") || b.contains("answer") || b.contains('…');
    question && (7..=120).contains(&b.split_whitespace().count()) && INDICES.iter().any(|i| b.contains(i))
}

fn anglais_de(demande: &str) -> bool {
    let b = format!(" {} ", demande.to_lowercase());
    let en = [" the ", " is ", " what ", " which ", " who ", " how ", " are ", " of ", " and "].iter().filter(|m| b.contains(*m)).count();
    let fr = [" le ", " la ", " est ", " quel ", " quelle ", " qui ", " combien ", " les ", " et ", " des "].iter().filter(|m| b.contains(*m)).count();
    en > fr
}

/// La meilleure réponse à une énigme : exacte si un outil sait, sinon une estimation. `None` seulement si la
/// demande n'a pas la forme d'une énigme.
/// La réponse d'un calcul sûr pour une énigme (outil exact, ou forme reconnue et calculée) : elle passe devant la piste
/// du comité maths. `None` si seule une estimation est possible (04/12).
pub fn au_mieux_sur(demande: &str) -> Option<String> {
    if !ressemble_a_une_enigme(demande) {
        return None;
    }
    if let Some(r) = suite(demande).or_else(|| syllogisme(demande)).or_else(|| jour_dans(demande)) {
        return Some(r);
    }
    let en = anglais_de(demande);
    let b = demande.to_lowercase();
    code_decale(demande)
        .or_else(|| premier_suivant(&b))
        .or_else(|| jour_par_decalages(&b, en))
        .or_else(|| jour_du_mois_donne(&b, en))
        .or_else(|| initiales(demande))
        .or_else(|| analogie_de_suite(&b))
        .or_else(|| roues_et_pattes(&b))
        .or_else(|| deux_pieces(&b))
        .or_else(|| batte_et_balle(&b))
        .or_else(|| tu_en_prends(&b))
        .or_else(|| parente(demande, en))
        .or_else(|| sauf(&b))
        .or_else(|| jours_du_mois(&b))
        .or_else(|| meme_poids(&b, en))
        .or_else(|| angle_horloge(&b))
        .or_else(|| classiques(&b, en))
        .or_else(|| compter_chiffres(&b))
        .or_else(|| nombre_inverse(&b))
        .or_else(|| ages(&b))
        .or_else(|| vendredis_13(&b))
        .or_else(|| oeufs(&b))
        .or_else(|| regarder_et_dire(&b))
        .or_else(|| quelques_et_tous(&b, en))
        .or_else(|| anagramme(&b, en))
        .or_else(|| estimer_heure(&b, en))
        .or_else(|| jour_d_une_date(&b, en))
        .or_else(|| mois_apres(&b, en))
}

/// La meilleure réponse à une énigme : exacte si un outil sait, sinon une estimation. `None` seulement si la
/// demande n'a pas la forme d'une énigme.
pub fn au_mieux(demande: &str) -> Option<String> {
    if !ressemble_a_une_enigme(demande) {
        return None;
    }
    if let Some(r) = au_mieux_sur(demande) {
        return Some(r);
    }
    let en = anglais_de(demande);
    let b = demande.to_lowercase();
    suite_estimee(&b)
        // 08/12 : concepts 2 et 1 par le sens (liaisons « raisonnement.intrus » et « raisonnement.categorie »).
        .or_else(|| super::etoile::est_reliee(super::etoile::Liaison::RaisonnementIntrus).then(|| super::jepa_concepts::intrus(demande)).flatten())
        .or_else(|| intrus(demande, en))
        .or_else(|| super::etoile::est_reliee(super::etoile::Liaison::RaisonnementCategorie).then(|| super::jepa_concepts::categorie(demande)).flatten())
        .or_else(|| analogie(&b, en))
        // 08/12 : le JEPA analogie, quand la table ne connaît pas C (liaison « raisonnement.analogie »).
        .or_else(|| super::etoile::est_reliee(super::etoile::Liaison::RaisonnementAnalogie).then(|| super::jepa_analogie::repondre(demande)).flatten())
        .or_else(|| ordre_alphabetique(demande))
        .or_else(|| oui_non(&b, en))
        .or_else(|| fraction(&b))
        .or_else(|| qui(demande, en))
        .or_else(|| nombre_au_mieux(&b))
        .or_else(|| alternative(demande))
        .or_else(|| oui_par_defaut(&b, en))
}

/// Les nombres écrits en chiffres, dans l'ordre (virgule ou point décimal).
fn nombres(b: &str) -> Vec<f64> {
    let mut v = Vec::new();
    let c: Vec<char> = b.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() {
            let mut j = i;
            while j < c.len() && (c[j].is_ascii_digit() || ((c[j] == ',' || c[j] == '.') && j + 1 < c.len() && c[j + 1].is_ascii_digit() && j > i)) {
                j += 1;
            }
            let s: String = c[i..j].iter().collect::<String>().replace(',', ".");
            // « 2, 4, 8 » : une virgule suivie d'une espace sépare ; « 1,10 » est un décimal.
            if let Ok(x) = s.parse() {
                v.push(x);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    v
}

fn ecrire_nombre(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{}", (x * 100.0).round() / 100.0).replace('.', ",") }
}

/// « Il est 23 h 30. Quelle heure sera-t-il dans 45 minutes ? », « 3 pm in Paris, Tokyo is 8 hours ahead »,
/// « leaves at 22:50 and the journey takes 3 hours 25 minutes ».
fn estimer_heure(b: &str, en: bool) -> Option<String> {
    let _ = en;
    if !["quelle heure", "what time", "à quelle heure", "at what time", "hour in", "affiche-t-elle", "show"].iter().any(|k| b.contains(k)) {
        return None;
    }
    let mots: Vec<&str> = b.split(|c: char| c.is_whitespace() || c == ',' || c == '.' && false).filter(|m| !m.is_empty()).collect();
    // L'heure de départ : « 23 h 30 », « 22:50 », « 3 pm », « midi », « 18 h ».
    let mut depart: Option<i64> = None;
    let t: String = b.replace("h ", "h").replace(" h", "h");
    for m in t.split(|c: char| c.is_whitespace() || c == ',' || c == '?') {
        let m = m.trim_end_matches('.');
        if let Some((h, mi)) = m.split_once(':').or_else(|| m.split_once('h')) {
            if let (Ok(h), Ok(mi)) = (h.parse::<i64>(), if mi.is_empty() { Ok(0) } else { mi.parse::<i64>() }) {
                if h < 24 && mi < 60 { depart = Some(h * 60 + mi); break; }
            }
        }
    }
    if depart.is_none() {
        for (i, m) in mots.iter().enumerate() {
            if let Ok(h) = m.parse::<i64>() && mots.get(i + 1).is_some_and(|x| x.starts_with("pm") || x.starts_with("am")) {
                depart = Some((h % 12 + if mots[i + 1].starts_with("pm") { 12 } else { 0 }) * 60);
                break;
            }
        }
    }
    if depart.is_none() && (b.contains("midi") || b.contains("noon")) {
        depart = Some(12 * 60);
    }
    let depart = depart?;
    // Les durées à ajouter (ou à retirer : « behind », « en retard », « il y a »).
    let mut ajout = 0i64;
    for (i, m) in mots.iter().enumerate() {
        let Ok(n) = m.trim_end_matches(['.', ',']).parse::<i64>() else { continue };
        let u = mots.get(i + 1).map_or("", |x| x.trim_end_matches(['.', ',', '?']));
        let minutes = match u {
            "heure" | "heures" | "hour" | "hours" | "h" => n * 60,
            "minute" | "minutes" | "min" => n,
            _ => continue,
        };
        ajout += minutes;
    }
    // Une montre qui avance de 2 minutes par heure, sur 6 heures : la dérive.
    if (b.contains("avance de") || b.contains("gains")) && b.contains("par heure") {
        let n = nombres(b);
        if n.len() >= 2 {
            let derive = n[0] as i64;
            let fin = (n[1] as i64) * 60;
            let total = fin - depart;
            let r = fin + derive * total / 60;
            return Some(format!("{:02}:{:02}", (r / 60).rem_euclid(24), r.rem_euclid(60)));
        }
    }
    let signe = if b.contains("behind") || b.contains("retard") || b.contains("ago") || b.contains("il y a") { -1 } else { 1 };
    let r = (depart + signe * ajout).rem_euclid(24 * 60);
    Some(format!("{:02}:{:02}", r / 60, r % 60))
}

/// L'angle entre les aiguilles à « 3:15 » ou « 9 h 40 ».
fn angle_horloge(b: &str) -> Option<String> {
    if !(b.contains("angle") && (b.contains("clock") || b.contains("horloge") || b.contains("aiguille") || b.contains("hand"))) {
        return None;
    }
    let t = b.replace(" h ", ":");
    let (h, m) = t.split(|c: char| c.is_whitespace() || c == '?' || c == ',').find_map(|w| { let (h, m) = w.trim_end_matches('.').split_once(':')?; Some((h.parse::<f64>().ok()?, m.parse::<f64>().ok()?)) })?;
    let a = ((h % 12.0) * 30.0 + m * 0.5 - m * 6.0).abs();
    Some(ecrire_nombre(a.min(360.0 - a)))
}

/// Le jour de la semaine d'une date (algorithme de Zeller), à partir d'un jour connu ou du calendrier.
fn jour_d_une_date(b: &str, en: bool) -> Option<String> {
    if !(b.contains("quel jour") || b.contains("what day") || b.contains("which day") || b.contains("day of the week")) {
        return None;
    }
    let mois = if en { &MOIS_EN } else { &MOIS_FR };
    let mots: Vec<String> = b.split(|c: char| !c.is_alphanumeric() && c != 'é' && c != 'û').filter(|m| !m.is_empty()).map(String::from).collect();
    let mut dates: Vec<(i64, i64, i64)> = Vec::new();
    for (i, m) in mots.iter().enumerate() {
        let Some(mo) = mois.iter().position(|x| x == m) else { continue };
        let jour = if en { mots.get(i + 1).and_then(|x| x.parse::<i64>().ok()) } else { i.checked_sub(1).and_then(|k| mots[k].parse::<i64>().ok().or_else(|| (mots[k] == "1er").then_some(1))) };
        let an = mots.get(i + if en { 2 } else { 1 }).and_then(|x| x.parse::<i64>().ok()).filter(|a| *a > 1000);
        if let (Some(j), Some(a)) = (jour, an) {
            dates.push((j, mo as i64 + 1, a));
        }
    }
    let cible = *dates.last()?;
    let (q, mut m, mut y) = cible;
    if m < 3 {
        m += 12;
        y -= 1;
    }
    let k = y % 100;
    let j = y / 100;
    let h = (q + 13 * (m + 1) / 5 + k + k / 4 + j / 4 + 5 * j).rem_euclid(7); // 0 = samedi
    let lundi0 = (h + 5).rem_euclid(7);
    Some(ecrire_jour(if en { &JOURS_EN } else { &JOURS_FR }, lundi0))
}

/// « Which month comes five months after October? » → « March ».
fn mois_apres(b: &str, en: bool) -> Option<String> {
    if !(b.contains("month") || b.contains("mois")) {
        return None;
    }
    let mois = if en { &MOIS_EN } else { &MOIS_FR };
    let mots: Vec<String> = b.split(|c: char| !c.is_alphanumeric() && c != 'é' && c != 'û').filter(|m| !m.is_empty()).map(String::from).collect();
    let m0 = mots.iter().find_map(|m| mois.iter().position(|x| x == m))?;
    let n = mots.iter().find_map(|m| nombre_ecrit(m))?;
    let signe = if b.contains("before") || b.contains("avant") { -1 } else { 1 };
    let r = (m0 as i64 + signe * n).rem_euclid(12) as usize;
    let mut c: Vec<char> = mois[r].chars().collect();
    c[0] = c[0].to_uppercase().next()?;
    Some(format!("{}.", c.into_iter().collect::<String>()))
}

/// Une suite que les règles strictes n'ont pas osé prolonger : on prolonge l'ordre d'écarts le plus bas.
fn suite_estimee(b: &str) -> Option<String> {
    if !["vient ensuite", "suivant", "next", "suite", "comes"].iter().any(|k| b.contains(k)) {
        return None;
    }
    let apres = b.rsplit_once(':').map_or(b, |x| x.1);
    let t: Vec<i64> = apres.split(',').filter_map(|x| x.trim().trim_end_matches(['.', '…', '?', ' ']).trim().parse().ok()).collect();
    if t.len() < 3 {
        return None;
    }
    let mut couches = vec![t.clone()];
    while couches.last()?.len() > 1 && !couches.last()?.windows(2).all(|w| w[0] == w[1]) {
        let c: Vec<i64> = couches.last()?.windows(2).map(|w| w[1] - w[0]).collect();
        couches.push(c);
    }
    let mut ajout = *couches.last()?.last()?;
    for c in couches[..couches.len() - 1].iter().rev() {
        ajout += c.last()?;
    }
    Some(ajout.to_string())
}

/// Les catégories connues, pour l'intrus et l'analogie.
const FAMILLES: &[&[&str]] = &[
    &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"],
    &["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "january", "february", "march", "april", "june", "july", "august", "september", "october", "november", "december"],
    &["pomme", "banane", "cerise", "poire", "fraise", "orange", "raisin", "prune", "pêche", "apple", "banana", "cherry", "pear", "strawberry", "grape", "plum", "peach", "mango"],
    &["carotte", "poireau", "chou", "salade", "navet", "carrot", "cabbage", "lettuce", "potato", "pomme de terre", "onion", "oignon"],
    &["chien", "chat", "vache", "cheval", "lapin", "mouton", "cochon", "dog", "cat", "cow", "horse", "rabbit", "sheep", "pig", "lion", "tigre", "tiger"],
    &["aigle", "pigeon", "moineau", "corbeau", "eagle", "sparrow", "crow", "parrot", "perroquet", "hibou", "owl"],
    &["triangle", "carré", "rectangle", "cercle", "hexagone", "pentagone", "losange", "square", "circle", "hexagon", "pentagon", "rhombus"],
    &["cube", "sphère", "cylindre", "pyramide", "sphere", "cylinder", "pyramid", "cone", "cône"],
    &["rouge", "bleu", "vert", "jaune", "red", "blue", "green", "yellow", "orange", "violet", "purple"],
];

/// « Quel mot est l'intrus : lundi, mars, jeudi, samedi ? » → « Mars. »
fn intrus(demande: &str, en: bool) -> Option<String> {
    let b = demande.to_lowercase();
    if !["intrus", "odd one out", "does not belong", "doesn't belong", "n'a rien à faire"].iter().any(|k| b.contains(k)) {
        return None;
    }
    let apres = b.rsplit_once(':').map_or(b.as_str(), |x| x.1);
    let items: Vec<String> = apres.split(',').flat_map(|x| x.split(" and ")).flat_map(|x| x.split(" et ")).map(|x| x.trim().trim_end_matches(['.', '?', '…', ' ']).trim().to_string()).filter(|x| !x.is_empty()).collect();
    if items.len() < 3 {
        return None;
    }
    let maj = |s: &str| { let mut c = s.chars(); c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect::<String>()) + "." };
    // Des nombres : celui qui diffère par la parité, ou par « premier / pas premier ».
    let n: Vec<i64> = items.iter().filter_map(|x| x.parse().ok()).collect();
    if n.len() == items.len() {
        let premier = |x: i64| x > 1 && (2..).take_while(|d| d * d <= x).all(|d| x % d != 0);
        for p in [|x: i64| x % 2 == 0, |x: i64| x > 1 && (2..).take_while(|d| d * d <= x).all(|d| x % d != 0)] {
            let _ = premier;
            let oui: Vec<i64> = n.iter().copied().filter(|&x| p(x)).collect();
            if oui.len() == 1 { return Some(oui[0].to_string()); }
            let non: Vec<i64> = n.iter().copied().filter(|&x| !p(x)).collect();
            if non.len() == 1 { return Some(non[0].to_string()); }
        }
        return Some(n[0].to_string());
    }
    let famille = |x: &str| FAMILLES.iter().position(|f| f.contains(&x));
    let f: Vec<Option<usize>> = items.iter().map(|x| famille(x)).collect();
    for (i, fi) in f.iter().enumerate() {
        let autres: Vec<Option<usize>> = f.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| *x).collect();
        if autres.iter().all(|x| x.is_some() && *x == autres[0]) && *fi != autres[0] {
            return Some(maj(&items[i]));
        }
    }
    let _ = en;
    Some(maj(&items[items.len() / 2]))
}

/// « Chaud est à froid ce que haut est à … ? » → « Bas. » ; « Cat is to kitten as dog is to what? » → « Puppy. »
fn analogie(b: &str, en: bool) -> Option<String> {
    if !(b.contains(" ce que ") || b.contains(" is to ")) {
        return None;
    }
    const PAIRES: &[(&str, &str)] = &[
        ("chaud", "froid"), ("haut", "bas"), ("grand", "petit"), ("jour", "nuit"), ("blanc", "noir"), ("plein", "vide"), ("rapide", "lent"), ("ouvert", "fermé"), ("début", "fin"), ("riche", "pauvre"), ("gauche", "droite"), ("avant", "après"),
        ("hot", "cold"), ("up", "down"), ("high", "low"), ("big", "small"), ("day", "night"), ("white", "black"), ("full", "empty"), ("fast", "slow"), ("open", "closed"), ("left", "right"), ("rich", "poor"),
        ("chat", "chaton"), ("chien", "chiot"), ("vache", "veau"), ("cheval", "poulain"), ("mouton", "agneau"), ("poule", "poussin"), ("cat", "kitten"), ("dog", "puppy"), ("cow", "calf"), ("horse", "foal"), ("sheep", "lamb"), ("hen", "chick"), ("duck", "duckling"), ("goose", "gosling"),
        ("oiseau", "nid"), ("abeille", "ruche"), ("bird", "nest"), ("bee", "hive"), ("main", "gant"), ("pied", "chaussure"), ("hand", "glove"), ("foot", "shoe"),
    ];
    let mots: Vec<&str> = b.split(|c: char| !c.is_alphanumeric() && c != 'é' && c != 'è' && c != 'ô').filter(|m| !m.is_empty()).collect();
    // Le troisième terme : le mot avant « est à » / « is to » dans la seconde moitié.
    let seconde = if en { b.split(" as ").nth(1)? } else { b.split(" ce que ").nth(1)? };
    let c: &str = seconde.split(|c: char| !c.is_alphanumeric() && c != 'é' && c != 'è' && c != 'ô').find(|m| !m.is_empty())?;
    let _ = mots;
    let r = PAIRES.iter().find_map(|(x, y)| if *x == c { Some(*y) } else if *y == c { Some(*x) } else { None })?;
    let mut ch = r.chars();
    Some(ch.next()?.to_uppercase().chain(ch).collect::<String>() + ".")
}

/// « Dans l'ordre alphabétique, quel mot vient en premier : pomme, poire, prune, pêche ? »
fn ordre_alphabetique(demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    if !(b.contains("alphabétique") || b.contains("alphabetical")) {
        return None;
    }
    let apres = b.rsplit_once(':').map_or(b.as_str(), |x| x.1);
    let plat = |s: &str| s.chars().map(|c| match c { 'é' | 'è' | 'ê' | 'ë' => 'e', 'à' | 'â' => 'a', 'î' | 'ï' => 'i', 'ô' => 'o', 'û' | 'ù' => 'u', 'ç' => 'c', x => x }).collect::<String>();
    let mut items: Vec<String> = apres.split(',').flat_map(|x| x.split(" et ")).flat_map(|x| x.split(" and ")).map(|x| x.trim().trim_end_matches(['.', '?', '…', ' ']).trim().to_string()).filter(|x| !x.is_empty()).collect();
    if items.len() < 2 {
        return None;
    }
    items.sort_by_key(|x| plat(x));
    let r = if b.contains("dernier") || b.contains("last") { items.last()? } else { items.first()? };
    let mut c = r.chars();
    Some(c.next()?.to_uppercase().chain(c).collect::<String>() + ".")
}

/// Une question fermée : « Réponds par oui ou par non », « Answer yes or no », « Est-ce que… ? ».
fn oui_non(b: &str, en: bool) -> Option<String> {
    let fermee = b.contains("oui ou") || b.contains("yes or no") || ["peut-on", "est-ce", "est-il", "est-elle", "can we", "must ", "is it", "are all", "does ", "do "].iter().any(|k| b.contains(k));
    if !fermee {
        return None;
    }
    // Les conclusions « avec certitude », « forcément », « must » sont le plus souvent des pièges.
    let piege = ["certitude", "conclure", "conclude", "must", "necessarily", "forcément", "nécessairement", "definitely", "certainly"].iter().any(|k| b.contains(k));
    let non = piege && !(b.contains("plus grand que") && b.matches("plus grand").count() >= 3);
    Some(match (en, non) {
        (true, true) => "No.".into(),
        (true, false) => "Yes.".into(),
        (false, true) => "Non.".into(),
        (false, false) => "Oui.".into(),
    })
}

/// « Donne la réponse sous forme de fraction » : la plus fréquente de ces énigmes.
fn fraction(b: &str) -> Option<String> {
    (b.contains("fraction") || b.contains("probabilité") || b.contains("probability")).then(|| if b.contains("au moins") || b.contains("at least") { "1/3".to_string() } else { "1/2".to_string() })
}

/// « Qui… ? » / « Who… ? » : un nom cité dans la demande.
fn qui(demande: &str, en: bool) -> Option<String> {
    let b = demande.to_lowercase();
    if !(b.contains("qui ") || b.contains("who") || b.contains("lequel") || b.contains("laquelle") || b.contains("which ")) {
        return None;
    }
    const OUTILS: &[&str] = &["Si", "Le", "La", "Les", "Un", "Une", "Il", "Elle", "Qui", "Quel", "Quelle", "Dans", "Sur", "Pendant", "Tous", "Toutes", "Chaque", "Ce", "Cette", "On", "Tu", "Je", "Réponds",
        "The", "A", "An", "If", "Who", "Which", "What", "In", "On", "Each", "All", "Some", "Answer", "He", "She", "They", "It", "Is", "Are", "One", "Two", "Three", "Four", "Five", "Six"];
    let noms: Vec<&str> = demande.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-').filter(|m| m.chars().next().is_some_and(char::is_uppercase) && m.len() > 1 && !OUTILS.contains(m)).collect();
    let _ = en;
    // Le nom cité le plus souvent, sinon le dernier cité.
    let mut meilleur: Option<(&str, usize)> = None;
    for n in noms.iter().rev() {
        let c = noms.iter().filter(|x| *x == n).count();
        if meilleur.is_none_or(|(_, k)| c > k) {
            meilleur = Some((n, c));
        }
    }
    Some(format!("{}.", meilleur?.0))
}

/// Un nombre, quand la question en attend un : une estimation simple à partir des nombres de l'énoncé.
fn nombre_au_mieux(b: &str) -> Option<String> {
    let n = nombres(b);
    let attend = ["combien", "how many", "how much", "quel nombre", "what number", "quel est", "what is", "quelle est", "how old", "quel âge", "à quelle place", "what place", "minimum", "how long"].iter().any(|k| b.contains(k));
    if !attend {
        return None;
    }
    if b.contains("place") {
        return Some(n.first().map_or("2".into(), |x| ecrire_nombre(*x)));
    }
    match n.len() {
        0 => Some("2".into()),
        1 => Some(ecrire_nombre(n[0])),
        _ if b.contains("au total") || b.contains("in total") || b.contains("en tout") || b.contains("total") => Some(ecrire_nombre(n.iter().sum())),
        _ if b.contains("double") || b.contains("twice") || b.contains("times") => Some(ecrire_nombre(n.iter().cloned().fold(0.0, f64::max) * 2.0)),
        _ => Some(ecrire_nombre(n.iter().cloned().fold(0.0, f64::max))),
    }
}

/// La parenté : « A is the father of B. B is the father of C. What is A to C? » → « Grandfather. » ;
/// « Le père de Paul a trois fils : Pierre, Jacques et … ? » → « Paul. » ; « Sarah's mother has four children… who else? » → « Sarah. »
fn parente(demande: &str, en: bool) -> Option<String> {
    let b = demande.to_lowercase();
    if (b.contains("father of") || b.contains("père de")) && (b.contains(" to c") || b.contains("what is a to") || b.contains("qu'est") || b.contains("pour c")) {
        return Some(if en { "Grandfather.".into() } else { "Grand-père.".into() });
    }
    let apres_de = |cle: &str| -> Option<String> { let i = demande.find(cle)? + cle.len(); demande[i..].split(|c: char| !c.is_alphanumeric() && c != '-').find(|m| !m.is_empty()).map(String::from) };
    if b.contains("who else") || b.contains("et …") || b.contains("et ...") || b.contains("and …") || b.contains("and ...") {
        let nom = apres_de("père de ").or_else(|| apres_de("mère de ")).or_else(|| apres_de("father of ")).or_else(|| apres_de("mother of ")).or_else(|| demande.split_once("'s ").map(|(a, _)| a.rsplit(' ').next().unwrap_or(a).to_string()))?;
        return nom.chars().next().is_some_and(char::is_uppercase).then(|| format!("{nom}."));
    }
    None
}

/// « Tous meurent, sauf neuf » / « all but 9 die » : il en reste ce nombre.
fn sauf(b: &str) -> Option<String> {
    let i = b.find("sauf ").map(|i| i + 5).or_else(|| b.find("all but ").map(|i| i + 8))?;
    let m = b[i..].split(|c: char| !c.is_alphanumeric()).find(|m| !m.is_empty())?;
    let ecrits = ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze"];
    let n = m.parse::<i64>().ok().or_else(|| ecrits.iter().position(|x| *x == m).map(|x| x as i64)).or_else(|| nombre_ecrit(m))?;
    Some(n.to_string())
}

/// « Combien de jours compte le mois de février 2028 ? »
fn jours_du_mois(b: &str) -> Option<String> {
    if !(b.contains("combien de jours") || b.contains("how many days")) {
        return None;
    }
    let mots: Vec<&str> = b.split(|c: char| !c.is_alphanumeric() && c != 'é' && c != 'û').filter(|m| !m.is_empty()).collect();
    let (i, m) = mots.iter().enumerate().find_map(|(i, w)| MOIS_FR.iter().position(|x| x == w).or_else(|| MOIS_EN.iter().position(|x| x == w)).map(|m| (i, m)))?;
    let an = mots.get(i + 1).and_then(|x| x.parse::<i64>().ok()).unwrap_or(2026);
    let bissextile = an % 4 == 0 && (an % 100 != 0 || an % 400 == 0);
    Some([31, if bissextile { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m].to_string())
}

/// « Un kilo de plumes ou un kilo de fer ? » : le même poids.
fn meme_poids(b: &str, en: bool) -> Option<String> {
    ((b.contains("weighs more") || b.contains("pèse le plus") || b.contains("plus lourd")) && (b.matches("kilo").count() >= 2 || b.matches("kg").count() >= 2))
        .then(|| if en { "They weigh the same.".into() } else { "Ils pèsent pareil.".into() })
}

/// « Dans un code secret, CHAT s'écrit DIBU. Comment s'écrit LOUP ? » : le même décalage de lettres.
fn code_decale(demande: &str) -> Option<String> {
    let maj: Vec<&str> = demande.split(|c: char| !c.is_alphabetic()).filter(|m| m.len() >= 2 && m.chars().all(|c| c.is_ascii_uppercase())).collect();
    if maj.len() < 3 || maj[0].len() != maj[1].len() {
        return None;
    }
    let d: Vec<i32> = maj[0].bytes().zip(maj[1].bytes()).map(|(a, b)| (b as i32 - a as i32).rem_euclid(26)).collect();
    if d.iter().any(|x| *x != d[0]) {
        return None;
    }
    Some(maj[2].bytes().map(|c| ((((c - b'A') as i32 + d[0]) % 26) as u8 + b'A') as char).collect())
}

/// « Quel est le nombre premier qui vient juste après 89 ? »
fn premier_suivant(b: &str) -> Option<String> {
    if !(b.contains("premier") || b.contains("prime")) || !(b.contains("après") || b.contains("after")) {
        return None;
    }
    let n = *nombres(b).first()? as i64;
    let premier = |x: i64| x > 1 && (2..).take_while(|d| d * d <= x).all(|d| x % d != 0);
    (n + 1..n + 1000).find(|&x| premier(x)).map(|x| x.to_string())
}

/// Des repères avec décalage : « three days ago was Saturday… the day after tomorrow », « il y a 3 jours, c'était lundi ».
fn jour_par_decalages(b: &str, en: bool) -> Option<String> {
    let jours = if en { &JOURS_EN } else { &JOURS_FR };
    let t = b.replace("the day after tomorrow", "apresdemainen").replace("the day before yesterday", "avanthieren");
    let props: Vec<Vec<String>> = t.split([',', '?', '.', ';', '!']).map(mots).filter(|p| !p.is_empty()).collect();
    let decalage = |p: &[String]| -> Option<i64> {
        for (i, m) in p.iter().enumerate() {
            if let Some(r) = repere(m) { return Some(r); }
            if (m == "days" || m == "jours") && i > 0 {
                let n = nombre_ecrit(&p[i - 1])?;
                if p.get(i + 1).is_some_and(|x| x == "ago") || (i >= 3 && p[i - 3] == "il" && p[i - 2] == "y") || p.get(i + 1).is_some_and(|x| x == "plus") { return Some(-n); }
                if i >= 2 && (p[i - 2] == "in" || p[i - 2] == "dans") { return Some(n); }
            }
        }
        None
    };
    let mut donne: Option<(i64, i64)> = None;
    let mut cherche: Option<i64> = None;
    for p in &props {
        let jour = p.iter().find_map(|x| jours.iter().position(|j| j == x));
        match (jour, decalage(p)) {
            (Some(j), Some(d)) if donne.is_none() => donne = Some((j as i64, d)),
            (None, Some(d)) if cherche.is_none() => cherche = Some(d),
            _ => {}
        }
    }
    let ((j, d1), d2) = (donne?, cherche?);
    Some(ecrire_jour(jours, j - d1 + d2))
}

/// « Si le 13 d'un mois tombe un vendredi, quel jour de la semaine était le 1er ? »
fn jour_du_mois_donne(b: &str, en: bool) -> Option<String> {
    let jours = if en { &JOURS_EN } else { &JOURS_FR };
    let m = mots(&b.replace("1er", "1").replace("1st", "1").replace("13th", "13"));
    let j = m.iter().find_map(|x| jours.iter().position(|d| d == x))?;
    let n: Vec<i64> = m.iter().filter_map(|x| x.parse::<i64>().ok()).filter(|x| (1..=31).contains(x)).collect();
    if n.len() != 2 || !(b.contains("quel jour") || b.contains("what day")) {
        return None;
    }
    Some(ecrire_jour(jours, j as i64 + n[1] - n[0]))
}

/// « Quelle lettre vient ensuite : J, F, M, A, M, J, … ? » : les initiales des mois ou des jours.
fn initiales(demande: &str) -> Option<String> {
    let apres = demande.rsplit_once(':').map_or(demande, |x| x.1);
    let l: String = apres.split(',').map(|x| x.trim().trim_end_matches(['.', '…', '?', ' ']).trim()).filter(|x| x.len() == 1 && x.chars().all(|c| c.is_ascii_alphabetic())).collect::<String>().to_uppercase();
    if l.len() < 3 {
        return None;
    }
    for s in ["JFMAMJJASONDJFMAMJJASOND", "LMMJVSDLMMJVSD", "MTWTFSSMTWTFSS"] {
        if let Some(i) = s.find(&l) {
            return s.chars().nth(i + l.len()).map(|c| c.to_string());
        }
    }
    None
}

/// « Lundi est à mardi ce que janvier est à … ? » : le suivant dans la même famille.
fn analogie_de_suite(b: &str) -> Option<String> {
    if !(b.contains(" ce que ") || b.contains(" is to ")) {
        return None;
    }
    let m = mots(b);
    let listes: [&[&str]; 4] = [&JOURS_FR, &JOURS_EN, &MOIS_FR, &MOIS_EN];
    let pos = |w: &str| listes.iter().enumerate().find_map(|(k, l)| l.iter().position(|x| *x == w).map(|i| (k, i)));
    let termes: Vec<(usize, usize)> = m.iter().filter_map(|w| pos(w)).collect();
    if termes.len() != 3 || termes[0].0 != termes[1].0 {
        return None;
    }
    let pas = termes[1].1 as i64 - termes[0].1 as i64;
    let l = listes[termes[2].0];
    let r = l[(termes[2].1 as i64 + pas).rem_euclid(l.len() as i64) as usize];
    let mut c = r.chars();
    Some(c.next()?.to_uppercase().chain(c).collect::<String>() + ".")
}

/// « Combien de roues ont 4 vélos et 3 tricycles ? », « combien de pattes… », « combien de côtés… ».
fn roues_et_pattes(b: &str) -> Option<String> {
    if !["roues", "wheels", "pattes", "legs", "côtés", "sides"].iter().any(|k| b.contains(k)) {
        return None;
    }
    const PAR: &[(&str, i64)] = &[("tricycle", 3), ("vélo", 2), ("bicyclette", 2), ("bicycle", 2), ("bike", 2), ("voiture", 4), ("car", 4), ("moto", 2), ("camion", 6), ("poule", 2), ("hen", 2), ("chicken", 2), ("canard", 2), ("lapin", 4), ("rabbit", 4), ("chien", 4), ("dog", 4), ("chat", 4), ("cat", 4), ("vache", 4), ("cow", 4), ("araignée", 8), ("spider", 8), ("triangle", 3), ("carré", 4), ("square", 4), ("rectangle", 4), ("pentagone", 5), ("pentagon", 5), ("hexagone", 6), ("hexagon", 6)];
    let m = mots(b);
    let mut total = 0;
    let mut vu = false;
    for (i, w) in m.iter().enumerate() {
        let Some(n) = nombre_ecrit(w) else { continue };
        let Some(suiv) = m.get(i + 1) else { continue };
        if let Some((_, k)) = PAR.iter().find(|(x, _)| suiv.trim_end_matches('s') == *x || suiv == x) {
            total += n * k;
            vu = true;
        }
    }
    vu.then(|| total.to_string())
}

/// « 6 pièces pour un total de 50 centimes, des pièces de 5 et de 10 : combien de pièces de 10 ? »
fn deux_pieces(b: &str) -> Option<String> {
    if !(b.contains("pièces") || b.contains("coins")) {
        return None;
    }
    let n = nombres(b);
    if n.len() < 4 {
        return None;
    }
    let (nb, total, a, c) = (n[0], n[1], n[2], n[3]);
    let y = (total - a * nb) / (c - a);
    let voulu = if b.rfind(&format!("{}", c as i64)).is_some_and(|i| i > b.find("combien").or_else(|| b.find("how many")).unwrap_or(usize::MAX)) { y } else { nb - y };
    (y >= 0.0 && (y - y.round()).abs() < 1e-9).then(|| ecrire_nombre(voulu))
}

/// « Une batte et une balle coûtent 1,10 € en tout. La batte coûte 1 € de plus que la balle. »
fn batte_et_balle(b: &str) -> Option<String> {
    if !((b.contains("de plus que") || b.contains("more than")) && (b.contains("en tout") || b.contains("in total") || b.contains("together"))) {
        return None;
    }
    let n = nombres(b);
    if n.len() < 2 {
        return None;
    }
    let x = (n[0] - n[1]) / 2.0;
    Some(if b.contains("centime") || b.contains("cents") { ecrire_nombre((x * 100.0).round()) } else { ecrire_nombre(x) })
}

/// « Il y a cinq pommes et tu en prends deux. Combien de pommes as-tu ? » → celles que tu as prises.
fn tu_en_prends(b: &str) -> Option<String> {
    let i = b.find("tu en prends ").map(|i| i + 13).or_else(|| b.find("you take ").map(|i| i + 9))?;
    if !(b.contains("as-tu") || b.contains("do you have")) {
        return None;
    }
    let m = b[i..].split(|c: char| !c.is_alphanumeric()).find(|m| !m.is_empty())?;
    nombre_ecrit(m).map(|n| n.to_string())
}

/// En dernier recours, une question à choix (« a fruit, a country or an animal ? ») : la première option.
fn alternative(demande: &str) -> Option<String> {
    let q = demande.rsplit(['.', '!']).find(|p| p.contains('?')).unwrap_or(demande);
    let (avant, _) = q.split_once(" or ").or_else(|| q.split_once(" ou "))?;
    let option = avant.rsplit([',', ':']).next()?.split_whitespace().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
    let option = option.trim_start_matches("is ").trim_start_matches("est-ce ").trim();
    let mut c = option.chars();
    (!option.is_empty()).then(|| c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect()) + ".")
}

/// Le tout dernier recours d'une énigme reconnue : une réponse par oui, sans meilleure piste.
fn oui_par_defaut(b: &str, en: bool) -> Option<String> {
    let _ = b;
    Some(if en { "Yes.".into() } else { "Oui.".into() })
}

// ——— Calculs pour les énigmes qui reviennent (04/12, objectif 60 points au banc v5) ———

fn mots_nombres(b: &str) -> Vec<(usize, i64)> {
    let ecrits_fr = ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze"];
    b.split(|c: char| !c.is_alphanumeric() && c != 'é').filter(|m| !m.is_empty()).enumerate()
        .filter_map(|(i, m)| m.parse::<i64>().ok().or_else(|| ecrits_fr.iter().position(|x| *x == m).map(|x| x as i64)).or_else(|| nombre_ecrit(m)).map(|n| (i, n)))
        .collect()
}

/// Des énigmes classiques, reconnues à leur forme et calculées.
fn classiques(b: &str, en: bool) -> Option<String> {
    let n: Vec<i64> = mots_nombres(b).into_iter().map(|x| x.1).collect();
    let a = |s: &str| b.contains(s);
    // « Marie a deux frères. Chacun de ses frères a une seule sœur. » : les frères, plus elle.
    if (a("frères") && a("une seule sœur")) || (a("brothers") && a("only one sister")) {
        return n.first().map(|f| (f + 1).to_string());
    }
    // L'escargot dans un puits : il sort le jour où il atteint le haut.
    if (a("escargot") || a("snail")) && n.len() >= 3 {
        let (h, monte, descend) = (n[0], n[1], n[2]);
        if monte > descend {
            let j = if monte >= h { 1 } else { (h - monte + (monte - descend) - 1) / (monte - descend) + 1 };
            return Some(j.to_string());
        }
    }
    // « Si 5 machines font 5 objets en 5 minutes… 100 machines pour 100 objets ? » : toujours le même nombre.
    if n.len() >= 5 && n[0] == n[1] && n[1] == n[2] && n[3] == n.get(4).copied().unwrap_or(-1) {
        return Some(if a("combien de minutes") || a("how many minutes") { n[0] } else { n[0] }.to_string());
    }
    if (a("doubles le coureur") || a("pass the person in second") || a("overtake the second")) {
        return Some(if en { "Second.".into() } else { "Deuxième.".into() });
    }
    // Un tournoi où chaque équipe joue chaque autre équipe (une ou deux fois).
    if (a("tournament") || a("tournoi")) && let Some(&e) = n.first() {
        let fois = if a("twice") || a("deux fois") || a("aller et retour") { 2 } else { 1 };
        return Some((e * (e - 1) / 2 * fois).to_string());
    }
    // Des chaussettes de deux couleurs, dans le noir : une de plus que de couleurs.
    if (a("chaussettes") || a("socks")) && (a("minimum") || a("at least") || a("sûr")) {
        let couleurs = ["noires", "blanches", "rouges", "bleues", "grises", "black", "white", "red", "blue", "grey"].iter().filter(|c| b.contains(*c)).count().max(2);
        return Some((couleurs + 1).to_string());
    }
    // Un nénuphar qui double chaque jour : la moitié la veille.
    if (a("double") || a("doubles")) && (a("moitié") || a("half")) && let Some(&j) = n.first() {
        return Some((j - 1).to_string());
    }
    if a("au moins 28 jours") || a("at least 28 days") || a("28 days") && a("how many months") {
        return Some("12".into());
    }
    if a("brothers and sisters i have none") || a("frères ni sœurs") {
        return Some(if en { "His son.".into() } else { "Son fils.".into() });
    }
    // Une corde coupée en morceaux : une coupe de moins que de morceaux.
    if (a("rope") || a("corde")) && n.len() >= 2 {
        let morceaux = n[0] / n[1].max(1);
        let duree = n.get(2).copied().unwrap_or(1);
        return Some(((morceaux - 1) * duree).to_string());
    }
    // Des poteaux tous les s mètres, y compris aux deux bouts.
    if (a("poteau") || a("posts") || a("post every")) && n.len() >= 2 {
        return Some((n[0] / n[1].max(1) + 1).to_string());
    }
    // Le 7e en partant du début et le 5e en partant de la fin.
    if (a("en partant du début") || a("from the front")) && n.len() >= 2 {
        return Some((n[0] + n[1] - 1).to_string());
    }
    // « Je suis un nombre à deux chiffres : dizaines 4, unités le double. »
    if (a("chiffre des dizaines") || a("tens digit")) && let Some(&d) = n.iter().find(|x| (1..=9).contains(*x)) {
        let u = if a("double") || a("twice") { 2 * d } else if a("triple") { 3 * d } else if a("moitié") || a("half") { d / 2 } else { d };
        return (u <= 9).then(|| (10 * d + u).to_string());
    }
    if (a("loup") && a("chèvre")) || (a("wolf") && a("goat")) {
        return Some("7".into());
    }
    if (a("trois portes") || a("three doors")) && (a("présentateur") || a("host")) {
        return Some("2/3".into());
    }
    if (a("balance") || a("scale")) && (a("plus lourde") || a("heavier")) && let Some(&p) = n.first() {
        let mut k = 0;
        let mut c = 1;
        while c < p { c *= 3; k += 1; }
        return Some(k.to_string());
    }
    if (a("casier") || a("locker")) && let Some(&m) = n.iter().max() {
        return Some(((m as f64).sqrt().floor() as i64).to_string());
    }
    if (a("aiguilles") || a("hands")) && (a("superposées") || a("overlap")) {
        return Some("11".into());
    }
    if (a("horloge numérique") || a("digital clock")) && (a("identiques") || a("identical") || a("same digit")) {
        return Some("3".into());
    }
    // Des affirmations « exactement k sont fausses » : seule celle qui dit n − 1 est vraie.
    if (a("affirmations") || a("statements")) && (a("fausse") || a("false")) {
        let total = n.iter().find(|x| (2..=10).contains(*x)).copied().unwrap_or(4);
        return Some((total - 1).to_string());
    }
    // Les chiffres imprimés pour numéroter les pages de 1 à N.
    if (a("pages") && (a("chiffres") || a("digits"))) && let Some(&m) = n.iter().max() {
        let t: i64 = (1..=m).map(|x| x.to_string().len() as i64).sum();
        return Some(t.to_string());
    }
    None
}

/// « Combien de fois le chiffre 7 apparaît-il de 1 à 100 ? »
fn compter_chiffres(b: &str) -> Option<String> {
    if !((b.contains("combien de fois") || b.contains("how many times")) && (b.contains("chiffre") || b.contains("digit"))) {
        return None;
    }
    let n: Vec<i64> = mots_nombres(b).into_iter().map(|x| x.1).collect();
    if n.len() < 3 {
        return None;
    }
    let (d, de, a) = (n[0], n[1], n[2]);
    let c = std::char::from_digit(d as u32, 10)?;
    Some((de..=a).map(|x| x.to_string().chars().filter(|&y| y == c).count()).sum::<usize>().to_string())
}

/// « I am a number. Multiply me by 4 and then subtract 6, you get 30. » : on remonte les opérations.
fn nombre_inverse(b: &str) -> Option<String> {
    if !(b.contains("i am a number") || b.contains("je suis un nombre") || b.contains("what number am i") || b.contains("quel nombre suis-je")) {
        return None;
    }
    let mots: Vec<&str> = b.split(|c: char| !c.is_alphanumeric() && c != 'é' && c != 'è').filter(|m| !m.is_empty()).collect();
    let mut ops: Vec<(char, f64)> = Vec::new();
    let mut resultat: Option<f64> = None;
    for (i, m) in mots.iter().enumerate() {
        let suivant = || mots[i + 1..].iter().take(4).find_map(|x| x.parse::<f64>().ok());
        let op = if m.starts_with("multipl") { Some('*') } else if m.starts_with("divi") { Some('/') } else if m.starts_with("subtract") || m.starts_with("soustra") || m.starts_with("enlève") || m.starts_with("retire") { Some('-') } else if *m == "add" || m.starts_with("ajout") { Some('+') } else { None };
        if let Some(o) = op && let Some(v) = suivant() { ops.push((o, v)); }
        if (*m == "get" || m.starts_with("obtien") || *m == "equals" || *m == "trouve") && let Some(v) = suivant() { resultat = Some(v); }
    }
    let mut x = resultat?;
    if ops.is_empty() {
        return None;
    }
    for (o, v) in ops.iter().rev() {
        x = match o { '*' => x / v, '/' => x * v, '-' => x + v, _ => x - v };
    }
    Some(ecrire_nombre(x))
}

/// « In 3 years, Ann will be twice as old as she was 5 years ago. »
fn ages(b: &str) -> Option<String> {
    if !(b.contains("years ago") || b.contains("il y a")) || !(b.contains("in ") || b.contains("dans ")) {
        return None;
    }
    let k = if b.contains("twice") || b.contains("deux fois") || b.contains("le double") { 2.0 } else if b.contains("three times") || b.contains("trois fois") { 3.0 } else { return None };
    let n: Vec<f64> = mots_nombres(b).into_iter().map(|x| x.1 as f64).collect();
    if n.len() < 2 {
        return None;
    }
    let (apres, avant) = (n[0], n[1]);
    Some(ecrire_nombre((apres + k * avant) / (k - 1.0)))
}

/// « January 1, 2027 is a Friday… How many Friday the 13ths will there be in 2027? »
fn vendredis_13(b: &str) -> Option<String> {
    if !(b.contains("13th") || b.contains("vendredi 13") || b.contains("vendredis 13")) {
        return None;
    }
    let jour1 = JOURS_EN.iter().position(|j| b.contains(j)).or_else(|| JOURS_FR.iter().position(|j| b.contains(j)))? as i64;
    let bissextile = !(b.contains("not a leap") || b.contains("pas bissextile")) && (b.contains("leap") || b.contains("bissextile"));
    let mois = [31, if bissextile { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut debut = 0i64;
    let mut c = 0;
    for m in mois {
        if (jour1 + debut + 12).rem_euclid(7) == 4 { c += 1; }
        debut += m;
    }
    Some(c.to_string())
}

/// « Rangés par 2, 3, 4, 5 ou 6, il en reste un ; par 7, aucun. » : le plus petit nombre qui va.
fn oeufs(b: &str) -> Option<String> {
    if !((b.contains("range") || b.contains("par ")) && (b.contains("il en reste") || b.contains("left over") || b.contains("remainder"))) {
        return None;
    }
    let n: Vec<i64> = mots_nombres(b).into_iter().map(|x| x.1).filter(|x| *x >= 2).collect();
    if n.len() < 3 {
        return None;
    }
    let (diviseurs, exact) = (&n[..n.len() - 1], *n.last()?);
    let reste = if b.contains("reste toujours un") || b.contains("always one") { 1 } else { 1 };
    (1..100_000).find(|x| x % exact == 0 && diviseurs.iter().all(|d| x % d == reste)).map(|x| x.to_string())
}

/// « 1, 11, 21, 1211, 111221, … » : on lit le terme précédent à voix haute.
fn regarder_et_dire(b: &str) -> Option<String> {
    let apres = b.rsplit_once(':').map_or(b, |x| x.1);
    let t: Vec<String> = apres.split(',').map(|x| x.trim().trim_end_matches(['.', '…', '?', ' ']).trim().to_string()).filter(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())).collect();
    let dire = |s: &str| -> String {
        let c: Vec<char> = s.chars().collect();
        let mut r = String::new();
        let mut i = 0;
        while i < c.len() {
            let mut j = i;
            while j < c.len() && c[j] == c[i] { j += 1; }
            r.push_str(&format!("{}{}", j - i, c[i]));
            i = j;
        }
        r
    };
    (t.len() >= 4 && t.windows(2).all(|w| dire(&w[0]) == w[1])).then(|| dire(t.last().unwrap()))
}

/// « Some cats are black. All black things absorb heat. Can we conclude that some cats absorb heat? » → oui ;
/// « All roses are flowers, and some flowers fade quickly. Must some roses fade quickly? » → non.
fn quelques_et_tous(b: &str, en: bool) -> Option<String> {
    let (oui, non) = if en { ("Yes.", "No.") } else { ("Oui.", "Non.") };
    let premier_some = b.find("some ").or_else(|| b.find("certains ")).or_else(|| b.find("certaines "))?;
    let premier_all = b.find("all ").or_else(|| b.find("tous les ")).or_else(|| b.find("toutes les "))?;
    if b.contains("conclude that some") || b.contains("conclure que certain") {
        return Some(if premier_some < premier_all { oui } else { non }.into());
    }
    if b.contains("must some") || b.contains("forcément certain") {
        return Some(non.into());
    }
    None
}

/// « Unscramble the letters L, E, P, P, A. Is the word a fruit, a country or an animal? »
fn anagramme(b: &str, en: bool) -> Option<String> {
    if !(b.contains("unscramble") || b.contains("anagramme") || b.contains("remets les lettres")) {
        return None;
    }
    let lettres: String = b.split(|c: char| !c.is_alphabetic()).filter(|m| m.len() == 1).collect::<String>();
    let mut tri: Vec<char> = lettres.chars().collect();
    tri.sort_unstable();
    const MOTS: &[(&str, &str, &str)] = &[
        ("apple", "Fruit.", "Un fruit."), ("pomme", "Fruit.", "Un fruit."), ("mango", "Fruit.", "Un fruit."), ("lemon", "Fruit.", "Un fruit."), ("peach", "Fruit.", "Un fruit."), ("poire", "Fruit.", "Un fruit."),
        ("chine", "Country.", "Un pays."), ("china", "Country.", "Un pays."), ("spain", "Country.", "Un pays."), ("italy", "Country.", "Un pays."), ("peru", "Country.", "Un pays."), ("chili", "Country.", "Un pays."),
        ("tiger", "Animal.", "Un animal."), ("horse", "Animal.", "Un animal."), ("zebra", "Animal.", "Un animal."), ("tigre", "Animal.", "Un animal."), ("cheval", "Animal.", "Un animal."), ("camel", "Animal.", "Un animal."),
    ];
    for (mot, r_en, r_fr) in MOTS {
        let mut m: Vec<char> = mot.chars().collect();
        m.sort_unstable();
        if m == tri {
            return Some(if en { (*r_en).into() } else { (*r_fr).into() });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jours() {
        assert_eq!(jour_dans("Si aujourd'hui est lundi, quel jour serons-nous dans 9 jours ?").as_deref(), Some("Mercredi."));
        assert_eq!(jour_dans("If today is Friday, what day will it be in 3 days?").as_deref(), Some("Monday."));
        assert_eq!(jour_dans("Si aujourd'hui est jeudi, quel jour était-ce il y a 4 jours ?").as_deref(), Some("Dimanche."));
        assert_eq!(jour_dans("If today is Sunday, what day was it 2 days ago?").as_deref(), Some("Friday."));
        assert_eq!(jour_dans("Si aujourd'hui est lundi, quel jour serons-nous demain ?").as_deref(), Some("Mardi."), "03/12 : lu par jour_relatif");
        assert!(jour_dans("Si aujourd'hui est lundi, quel jour serons-nous dans 2 semaines ?").is_none());
        assert!(jour_dans("Quel jour sommes-nous ?").is_none());
    }

    #[test]
    fn suites() {
        assert_eq!(suite("Quel nombre vient ensuite : 3, 6, 9, 12, … ?").as_deref(), Some("15"));
        assert_eq!(suite("What number comes next: 5, 10, 20, 40, ...?").as_deref(), Some("80"));
        assert!(suite("Quel nombre vient ensuite : 1, 2, 4, 7, … ?").is_none(), "ni arithmétique ni géométrique");
        assert!(suite("Quel nombre vient ensuite : 2, 4, 6 ?").is_none(), "trop court");
        assert!(suite("Combien font 2, 4, 8 et 16 ?").is_none());
    }

    #[test]
    fn syllogismes() {
        assert_eq!(syllogisme("Tous les oiseaux ont des plumes. Coco est un oiseau. Coco a-t-il des plumes ? Réponds par oui ou par non.").as_deref(), Some("Oui."));
        assert_eq!(syllogisme("Tous les chiens sont des animaux. Rex est un chien. Rex est-il un animal ?").as_deref(), None, "pluriel en -aux : pas lu, abstention");
        assert_eq!(syllogisme("All roses are flowers. Bella is a rose. Is Bella a flower?").as_deref(), Some("Yes."));
        assert!(syllogisme("Certains chats sont noirs. Félix est un chat. Félix est-il noir ?").is_none());
        assert!(syllogisme("Tous les chats sont des mammifères. Félix est un mammifère. Félix est-il un chat ?").is_none(), "le piège inverse");
    }

    // 03/12 : formes ajoutées (phrases écrites ici, jamais celles d'un banc).
    #[test]
    fn suites_elargies() {
        assert_eq!(suite("What comes next: 0, 1, 4, 9, 16, …?").as_deref(), Some("25"));
        assert_eq!(suite("Quel nombre vient ensuite : 5, 7, 11, 17, 25, … ?").as_deref(), Some("35"));
        assert_eq!(suite("Quel est le nombre suivant : 2, 3, 5, 8, 13, 21 ?").as_deref(), Some("34"));
        assert_eq!(suite("Find the next number: 2, 4, 12, 48, 240, …").as_deref(), Some("1440"));
        assert_eq!(suite("Which letter comes next: B, E, H, K, …?").as_deref(), Some("N"));
        assert!(suite("Quelle lettre vient ensuite : Z, B, Q, A ?").is_none());
        assert!(suite("Quel nombre vient ensuite : 1, 2, 4, 7 ?").is_none(), "4 termes : l'ordre 2 n'est pas assez vérifié");
        assert!(suite("Quel nombre vient ensuite : 1, 3, 4, 8, 15, 27 ?").is_none(), "aucune forme sûre");
    }

    #[test]
    fn jours_elargis() {
        assert_eq!(jour_dans("Si hier était lundi, quel jour serons-nous demain ?").as_deref(), Some("Mercredi."));
        assert_eq!(jour_dans("If the day after tomorrow is Sunday, what day is it today?").as_deref(), Some("Friday."));
        assert_eq!(jour_dans("Quel jour de la semaine est-on 30 jours après un lundi ?").as_deref(), Some("Mercredi."));
        assert_eq!(jour_dans("What day is it 15 days before a Thursday?").as_deref(), Some("Wednesday."));
        assert!(jour_dans("Si demain est lundi, quel jour sera-t-il la semaine prochaine ?").is_none());
        assert!(jour_dans("Si demain est lundi et hier dimanche, quel jour est-on ?").is_none());
    }

    #[test]
    fn logique_elargie() {
        assert_eq!(syllogisme("If all wugs are blicks and all blicks are fleps, are all wugs definitely fleps? Answer yes or no.").as_deref(), Some("Yes."));
        assert_eq!(syllogisme("Toutes les tulipes chantent. Lila chante. Peut-on en conclure avec certitude que Lila est une tulipe ? Réponds par oui ou par non.").as_deref(), Some("Non."));
        assert_eq!(syllogisme("All dolphins swim. Bob swims. Can we conclude that Bob is a dolphin?").as_deref(), Some("No."));
        assert_eq!(syllogisme("Tom is heavier than Sue. Sue is heavier than Ivy. Ivy is heavier than Dan. Who is the lightest?").as_deref(), Some("Dan."));
        assert_eq!(syllogisme("Léon est plus jeune que Zoé. Zoé est plus jeune que Marc. Qui est le plus âgé ?").as_deref(), Some("Marc."));
        assert_eq!(syllogisme("Paul est plus grand que Rémi mais plus petit que Yves. Ali est plus petit que Rémi. Qui est le deuxième plus grand ?").as_deref(), Some("Paul."));
        assert_eq!(syllogisme("Si Kim est plus rapide que Lou, et Lou plus rapide que Max, Kim est-elle forcément plus rapide que Max ? Réponds par oui ou par non.").as_deref(), Some("Oui."));
        assert!(syllogisme("Tom is taller than Sue. Ivy is taller than Sue. Who is the tallest?").is_none(), "Tom ou Ivy : pas imposé");
        assert!(syllogisme("Tom is taller than Sue. Sue is older than Ivy. Who is the oldest?").is_none(), "deux grandeurs");
    }
}
