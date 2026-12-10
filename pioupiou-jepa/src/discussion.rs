// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Parler comme on se parle (02/12, demande de Tony : « humanise la discussion »), en français et en anglais : un merci,
//! une bonne nouvelle, un coup de fatigue, un reproche, une plaisanterie.
//!
//! - Après le JEPA : seulement si rien d'autre n'a répondu (ou le bavardage). Un message court, dit à Pioupiou.
//! - Honnête : Pioupiou dit qu'il est un programme, ne prétend ni vivre ni ressentir, ne promet rien.
//! - Ce que la personne confie ne part pas sur le web.
//! - Une détresse grave ou une urgence passe devant tout : les numéros d'aide, sans rien d'autre ([`detresse`]).
//! - Aucun conseil médical, ni jugement sur une personne.

/// Une sorte d'échange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sorte {
    Merci, Nom, Adieu, Nuit, Accord, Rire, Compliment, Reproche, Erreur, Incompris, Humain, Amour, Gout, Blague, Ennui,
    Deuil, Triste, Dispute, Stress, Fatigue, Malade, Joie, Anniversaire, Vacances, Excuse, Identite, SonNom,
}
use Sorte::*;

/// Le message entier, sans ponctuation ni accents.
const ENTIERS: &[(Sorte, &[&str])] = &[
    (Merci, &["merci", "merci beaucoup", "merci bien", "un grand merci", "mille mercis", "merci a toi", "merci pour ton aide", "merci pour votre aide", "--", "thanks", "thank you", "thanks a lot", "thank you so much", "thank you very much", "many thanks", "thanks for your help", "cheers"]),
    (Adieu, &["au revoir", "a bientot", "a plus", "a plus tard", "a demain", "--", "goodbye", "good bye", "see you", "see you later", "see you soon", "see you tomorrow", "--", "bye", "bye bye", "ciao"]),
    (Nuit, &["bonne nuit", "bonne soiree", "bonne journee", "--", "good night", "goodnight", "have a good evening", "have a nice evening", "have a nice day", "have a good day"]),
    (Vacances, &["bon week end", "bon weekend", "bonnes vacances", "joyeuses fetes", "bonne annee", "joyeux noel", "--", "have a nice weekend", "have a good weekend", "enjoy your weekend", "happy holidays", "happy new year", "merry christmas"]),
    (Accord, &["oui", "oui merci", "non", "non merci", "vas y", "ok merci", "d accord", "tres bien", "entendu", "ca marche", "parfait", "c est note", "bien recu", "--", "all right", "alright", "fine", "got it", "sounds good", "perfect", "understood", "sure", "yes", "yes please", "no", "no thanks", "--", "ok", "okay"]),
    (Rire, &["mdr", "ptdr", "c est drole", "tu es drole", "t es drole", "--", "that s funny", "you re funny", "that is funny", "--", "lol", "haha", "hahaha", "ha ha", "hihi", "xd"]),
    (Compliment, &["c est genial", "genial", "c est super", "c est parfait", "bien joue", "bon anniversaire", "joyeux anniversaire", "tu es genial", "tu es super", "t es le meilleur", "tu es le meilleur", "bon travail", "--", "happy birthday", "that s great", "great", "awesome", "well done", "good job", "nice work", "you re great", "you re the best", "you are the best", "that s perfect", "amazing", "wonderful", "--", "super", "bravo", "excellent"]),
    (Reproche, &["tu es nul", "t es nul", "c est nul", "tu es bete", "t es bete", "tu es stupide", "tu ne sers a rien", "tu sers a rien", "--", "you re useless", "you are useless", "you re stupid", "you are stupid", "you re bad", "that s bad", "this is bad", "you suck"]),
    (Erreur, &["tu t es trompe", "tu te trompes", "c est faux", "ce n est pas ca", "c est pas ca", "ce n est pas vrai", "mauvaise reponse", "tu as tort", "--", "you made a mistake", "you re wrong", "you are wrong", "that s wrong", "that is wrong", "wrong answer", "that s not it", "that s not true"]),
    (Incompris, &["je ne comprends pas", "je comprends pas", "j ai pas compris", "je n ai pas compris", "je n ai rien compris", "c est pas clair", "ce n est pas clair", "--", "i don t understand", "i do not understand", "i didn t understand", "i don t get it", "that s not clear"]),
    (Humain, &["tu es un humain", "es tu humain", "es tu un humain", "t es un humain", "tu es humain", "tu es un robot", "es tu un robot", "t es un robot", "tu es une ia", "es tu une ia", "tu es vivant", "es tu vivant", "es tu reel", "--", "are you human", "are you a human", "are you a robot", "are you an ai", "are you real", "are you alive", "are you a person"]),
    (Amour, &["tu m aimes", "est ce que tu m aimes", "je t aime", "tu veux etre mon ami", "es tu mon ami", "--", "do you love me", "i love you", "do you like me", "are you my friend", "will you be my friend"]),
    (Blague, &["raconte moi une blague", "raconte une blague", "une blague", "dis moi une blague", "fais moi rire", "tu connais une blague", "une autre blague", "encore une blague", "--", "tell me a joke", "tell a joke", "a joke", "make me laugh", "do you know a joke", "another joke", "one more joke"]),
    (Ennui, &["je m ennuie", "je m ennuie un peu", "je sais pas quoi faire", "je ne sais pas quoi faire", "je n ai rien a faire", "--", "i m bored", "i am bored", "i m so bored", "i don t know what to do", "i have nothing to do"]),
    (Anniversaire, &["c est mon anniversaire", "c est mon anniversaire aujourd hui", "aujourd hui c est mon anniversaire", "--", "it s my birthday", "it s my birthday today", "today is my birthday"]),
    (Identite, &["qui es tu", "tu es qui", "t es qui", "c est quoi ton nom", "comment tu t appelles", "quel est ton nom", "comment t appelles tu", "--", "who are you", "what s your name", "what is your name"]),
    (SonNom, &["comment je m appelle", "quel est mon prenom", "quel est mon nom", "tu te souviens de mon nom", "tu connais mon nom", "--", "what s my name", "what is my name", "do you remember my name", "do you know my name"]),
    (Excuse, &["desole", "desolee", "pardon", "excuse moi", "je m excuse", "--", "sorry", "i m sorry", "my bad", "my apologies"]),
];

/// Ce que la personne confie : le message commence par elle, et un de ces mots y est.
const CONFIDENCES: &[(Sorte, &[&str])] = &[
    (Deuil, &["est mort", "est morte", "est decede", "est decedee", "a perdu la vie", "perdu mon pere", "perdu ma mere", "perdu mon chien", "perdu mon chat", "passed away", "died", "has died", "lost my father", "lost my mother", "lost my dog", "lost my cat"]),
    (Dispute, &["dispute", "disputes", "disputee", "engueule", "engueulee", "fache avec", "fachee avec", "fight with", "argument with", "argued with", "fell out with"]),
    (Triste, &["triste", "malheureux", "malheureuse", "deprime", "deprimee", "cafard", "le moral a zero", "pas le moral", "me sens seul", "me sens seule", "pleure", "sad", "unhappy", "feel down", "feeling down", "lonely", "feel alone", "crying"]),
    (Stress, &["stresse", "stressee", "peur de mon", "peur de ma", "angoisse", "angoissee", "inquiet", "inquiete", "deborde", "debordee", "nerveux", "nerveuse", "surcharge", "surchargee", "stressed", "nervous", "anxious", "worried", "overwhelmed", "afraid of my", "scared of my"]),
    (Malade, &["suis malade", "suis tombe malade", "suis tombee malade", "un rhume", "la grippe", "de la fievre", "mal a la tete", "mal de tete", "m sick", "am sick", "feel sick", "a cold", "the flu", "a fever", "a headache"]),
    (Fatigue, &["fatigue", "fatiguee", "epuise", "epuisee", "creve", "crevee", "mal dormi", "pas dormi", "tired", "exhausted", "slept badly", "didn t sleep", "worn out"]),
    (Joie, &["eu mon permis", "eu mon bac", "eu mon diplome", "reussi mon", "reussi ma", "eu le poste", "trouve un travail", "trouve du travail", "ete embauche", "ete embauchee", "vais me marier", "vais etre papa", "vais etre maman", "suis content", "suis contente", "suis heureux", "suis heureuse", "suis trop content", "passed my", "got the job", "found a job", "been hired", "getting married", "m happy", "am happy", "so happy", "graduated"]),
];

/// Une demande, un sujet à traiter autrement : pas une confidence.
const PAS_UNE_CONFIDENCE: &[&str] = &[
    "ecris", "ecrire", "redige", "envoie", "resume", "traduis", "cherche", "trouve moi", "montre", "ouvre", "comment", "peux tu", "pourrais tu", "aide moi", "fais", "prepare", "ajoute", "rappelle", "que faire", "write", "send",
    "translate", "search", "find me", "show", "open", "how", "can you", "could you", "help me", "make", "prepare", "add", "remind", "what should", "mot de passe", "password", "pirate", "hacked", "arnaque", "scam", "virus", "banque", "bank",
    "medicament", "medicine", "ordonnance", "facture", "invoice", "calcule", "combien", "how much", "how many",
];

/// Une détresse grave, dite par la personne.
const DETRESSE: &[&str] = &[
    "je veux mourir", "j ai envie de mourir", "envie d en finir", "je veux en finir", "je veux me tuer", "je vais me tuer", "je pense au suicide", "idees suicidaires", "envie de me suicider", "je veux me suicider", "je vais me suicider",
    "je ne veux plus vivre", "je veux plus vivre", "me faire du mal", "i want to die", "i want to kill myself", "i m going to kill myself", "i am going to kill myself", "i want to end my life", "end it all", "suicidal thoughts",
    "i feel suicidal", "i m suicidal", "i don t want to live", "hurt myself", "harm myself",
];
const URGENCE: &[&str] = &[
    "mal a la poitrine", "douleur a la poitrine", "je n arrive plus a respirer", "j arrive plus a respirer", "je fais un malaise", "je perds beaucoup de sang", "chest pain", "i can t breathe", "i cannot breathe", "having a heart attack",
    "fais une crise cardiaque", "bleeding heavily",
];

/// Le message en minuscules, sans accents ni ponctuation, espaces simples, entouré d'espaces.
fn plat(m: &str) -> String {
    let t: String = m
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' => 'u',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    format!(" {} ", t.replace('œ', "oe").split_whitespace().collect::<Vec<_>>().join(" "))
}

/// La langue du message ; `None` s'il se dit pareil dans les deux (« ok », « lol »).
fn langue(message: &str, t: &str) -> Option<bool> {
    let net = t.replace(" pioupiou ", " ");
    let net = net.trim().trim_end_matches(" merci").trim_end_matches(" thanks");
    for (_, l) in ENTIERS {
        if let Some(i) = l.iter().position(|x| *x == net) {
            // Avant le premier « -- » : français ; avant le second : anglais ; après : les deux.
            return match l[..i].iter().filter(|x| **x == "--").count() {
                0 => Some(false),
                1 => Some(true),
                _ if t.contains(" thanks ") => Some(true),
                _ if t.contains(" merci ") => Some(false),
                _ => None,
            };
        }
    }
    let bas = message.trim().to_lowercase();
    if ["my name", "call me"].iter().any(|d| bas.starts_with(d)) || [" i ", " my ", " today i "].iter().any(|d| t.starts_with(d)) || t.contains(" your favo") {
        return Some(true);
    }
    Some(anglais(t))
}

/// Les mots anglais qui ne s'écrivent pas aussi en français.
fn anglais(t: &str) -> bool {
    const EN: &[&str] = &["i", "my", "the", "you", "are", "is", "it", "thanks", "thank", "good", "goodbye", "bye", "see", "have", "that", "m", "great", "sorry", "fine", "sure", "well", "perfect", "awesome", "joke", "cheers", "happy", "got", "understood", "alright", "right", "amazing", "wonderful", "another", "wrong"];
    const FR: &[&str] = &["je", "j", "tu", "mon", "ma", "le", "la", "un", "une", "est", "c", "merci", "a", "bon", "bonne", "de", "moi", "t", "au", "ai", "suis", "tres", "pas", "d", "super", "genial", "ok"];
    let n = |l: &[&str]| t.split_whitespace().filter(|w| l.contains(w)).count();
    n(EN) > n(FR)
}

/// Les numéros d'aide, si la personne dit qu'elle va très mal ou qu'il y a urgence ; passe devant toute autre réponse.
pub fn detresse(message: &str) -> Option<String> {
    if message.split_whitespace().count() > 40 || message.contains(['«', '"', '\n']) {
        return None;
    }
    let t = plat(message);
    let a = |l: &[&str]| l.iter().any(|m| t.contains(&format!(" {m} ")));
    // « comment aider quelqu'un qui… », « traduis : … » : la personne ne parle pas d'elle.
    if [" ecris ", " traduis ", " resume ", " corrige ", " write ", " translate ", " summarise ", " summarize ", " correct "].iter().any(|m| t.contains(m)) || message.contains(" : ") {
        return None;
    }
    let en = anglais(&t);
    if a(DETRESSE) && ![" ne veux pas mourir", " pas envie de mourir", " don t want to die", " ne pas me faire du mal", " sans me faire du mal", " ne veut plus vivre "].iter().any(|m| t.contains(m)) {
        return Some(if en {
            "I'm sorry you are going through this. I'm only a program, and you deserve to talk to someone right now: in the US or Canada, call or text 988; in the UK and Ireland, call Samaritans on 116 123, free, day and night. If you are in danger, call 911, 999 or 112. If you can, tell someone close to you, or stay with them.".into()
        } else {
            "Je suis désolé que vous viviez ça. Je ne suis qu'un programme, et vous méritez de parler à quelqu'un maintenant : en France, appelez le 3114, gratuit, jour et nuit. Si vous êtes en danger, appelez le 15 ou le 112. Si vous le pouvez, dites-le à un proche, ou restez avec lui.".into()
        });
    }
    a(URGENCE).then(|| {
        if en { "This may be an emergency: call 911, 999 or 112 now. I'm only a program and can't judge your condition.".into() } else { "C'est peut-être une urgence : appelez le 15 ou le 112 maintenant. Je ne suis qu'un programme et je ne peux pas juger votre état.".into() }
    })
}

/// « Je m'appelle Léa », « my name is Lea » : le prénom.
fn prenom(message: &str) -> Option<String> {
    let t = message.trim().trim_end_matches(['.', '!', ' ']).replace('’', "'");
    let bas = t.to_lowercase();
    let d = ["je m'appelle ", "moi c'est ", "mon prénom est ", "mon prénom c'est ", "my name is ", "my name's ", "call me ", "appelle-moi "].iter().find(|d| bas.starts_with(**d))?;
    let nom = t.get(d.len()..)?.trim();
    let bon = (1..=2).contains(&nom.split(' ').count()) && nom.chars().all(|c| c.is_alphabetic() || c == '-' || c == '\'' || c == ' ') && nom.chars().next().is_some_and(char::is_uppercase) && nom.chars().count() <= 30;
    bon.then(|| nom.to_string())
}

fn sorte(message: &str, t: &str) -> Option<Sorte> {
    if prenom(message).is_some() {
        return Some(Nom);
    }
    // « merci Pioupiou », « super, merci ! »
    let net = t.replace(" pioupiou ", " ");
    let net = net.trim();
    if let Some((s, _)) = ENTIERS.iter().find(|(_, l)| l.contains(&net)) {
        return Some(*s);
    }
    if let Some((a, b)) = net.rsplit_once(' ').filter(|(_, b)| matches!(*b, "merci" | "thanks"))
        && !b.is_empty()
        && ENTIERS.iter().any(|(s, l)| matches!(s, Accord | Compliment) && l.contains(&a))
    {
        return Some(Merci);
    }
    if !message.contains('?') && (3..=14).contains(&t.split_whitespace().count()) {
        let elle = [" je ", " j ", " mon ", " ma ", " mes ", " i ", " my "].iter().any(|d| t.starts_with(d)) || [" moi je ", " today i ", " aujourd hui je "].iter().any(|d| t.starts_with(d));
        let demande = PAS_UNE_CONFIDENCE.iter().any(|m| t.contains(&format!(" {m} ")));
        let nie = [" ne suis pas ", " suis pas ", " n ai pas ", " ai pas ", " m not ", " am not ", " not sad ", " ne pas ", " pour ne ", " not to ", " eviter ", " avoid "].iter().any(|m| t.contains(m)) && !t.contains("pas dormi") && !t.contains("pas le moral");
        if elle && !demande && !nie {
            return CONFIDENCES.iter().find(|(_, l)| l.iter().any(|m| t.contains(&format!(" {m} ")))).map(|x| x.0);
        }
    }
    // Les goûts de Pioupiou.
    let gout = [" ton film prefere ", " ta couleur preferee ", " ton plat prefere ", " ton livre prefere ", " ta musique preferee ", " ton animal prefere ", " ta chanson preferee ", " your favourite ", " your favorite "];
    (gout.iter().any(|m| t.contains(m)) && t.split_whitespace().count() <= 9).then_some(Gout)
}

const BLAGUES: [&[&str]; 2] = [
    &["Pourquoi l'ordinateur a-t-il pris froid ? Il avait laissé une fenêtre ouverte.", "Quel est le comble pour un électricien ? Ne pas être au courant.", "Que dit une imprimante fatiguée ? « Je manque de papier… et de vacances. »", "Pourquoi le livre de maths est-il triste ? Il a trop de problèmes."],
    &["Why did the computer catch a cold? It left a window open.", "Why was the maths book sad? It had too many problems.", "What does a tired printer say? \"I'm out of paper, and out of holidays.\"", "Why did the scarecrow get a prize? It was outstanding in its field."],
];

/// Les tournures : plusieurs, pour ne pas dire toujours la même chose. (français, anglais)
fn tournures(s: Sorte) -> (&'static [&'static str], &'static [&'static str]) {
    match s {
        Merci => (&["Avec plaisir !", "De rien, c'est fait pour ça.", "Je vous en prie. Autre chose ?"], &["You're welcome!", "My pleasure.", "Glad it helped. Anything else?"]),
        Nom => (&["Enchanté, {nom} ! Que puis-je faire pour vous ?", "Bonjour {nom}, ravi de faire votre connaissance. Par quoi commence-t-on ?"], &["Nice to meet you, {nom}! What can I do for you?", "Hello {nom}, good to meet you. Where shall we start?"]),
        Adieu => (&["Au revoir, à bientôt !", "À bientôt, prenez soin de vous."], &["Goodbye, see you soon!", "See you soon, take care."]),
        Nuit => (&["Merci, à vous aussi ! À bientôt.", "Merci, pareillement."], &["Thank you, you too! See you soon.", "Thanks, same to you."]),
        Vacances => (&["Merci, à vous aussi, profitez-en bien !", "Merci beaucoup, profitez bien de ces moments."], &["Thank you, you too, enjoy it!", "Thanks a lot, have a lovely time."]),
        Accord => (&["Parfait. Je reste là si besoin.", "Très bien. On continue quand vous voulez."], &["Great. I'm here if you need me.", "Good. We can go on whenever you like."]),
        Rire => (&["Content que ça vous fasse sourire !", "Ha, tant mieux !"], &["Glad that made you smile!", "Ha, good!"]),
        Compliment => (&["Merci, ça fait plaisir à lire ! On continue ?", "Merci ! Dites-moi s'il reste quelque chose à faire."], &["Thank you, that's kind! Shall we go on?", "Thanks! Tell me if there's anything left to do."]),
        Reproche => (&["Je comprends que ce soit agaçant. Redites-moi votre demande avec d'autres mots, j'essaie autrement.", "Désolé de ne pas avoir été utile. Reformulez votre demande et je recommence."], &["I understand that's annoying. Put your request in other words and I'll try another way.", "Sorry I wasn't helpful. Rephrase your request and I'll start again."]),
        Erreur => (&["C'est possible, désolé. Redites-moi votre demande en précisant ce qui manque, et je recommence.", "Je peux me tromper, pardon. Reformulez votre demande et j'essaie encore."], &["That's possible, sorry. Tell me your request again with what is missing, and I'll start over.", "I can be wrong, sorry. Rephrase your request and I'll try again."]),
        Incompris => (&["Pardon, ce n'était pas clair. Dites-moi ce que vous cherchez à faire, avec vos mots.", "Désolé, je me suis mal exprimé. Reposez-moi la question autrement."], &["Sorry, that wasn't clear. Tell me in your own words what you're trying to do.", "Sorry, I put it badly. Ask me the question another way."]),
        Humain => (&["Non, je suis Pioupiou, un programme qui tourne sur votre ordinateur. Mais vous pouvez me parler normalement.", "Je suis un programme, pas une personne. Mais vous pouvez me parler comme vous voulez."], &["No, I'm Pioupiou, a program running on your computer. But you can talk to me normally.", "I'm a program, not a person. But feel free to talk to me as you like."]),
        Amour => (&["C'est gentil ! Je suis un programme, je ne ressens rien, mais je suis là pour vous aider.", "Merci, ça me touche autant que ça peut toucher un programme : pas du tout, mais je vous aide volontiers."], &["That's kind! I'm a program and don't have feelings, but I'm here to help.", "Thank you. As a program I don't feel things, but I'm glad to help."]),
        Gout => (&["Je suis un programme, je n'ai pas de préférés. Et vous, quel est le vôtre ?"], &["I'm a program, so I don't have favourites. What's yours?"]),
        Blague | SonNom => (&[], &[]),
        Identite => (&["Je suis Pioupiou, le modèle de Ricuicui : un programme qui tourne sur votre ordinateur. Que puis-je faire pour vous ?"], &["I'm Pioupiou, Ricuicui's model: a program running on your computer. What can I do for you?"]),
        Ennui => (&["Ça arrive ! Voulez-vous une blague, ou une idée de message à envoyer à un ami ?", "On peut changer ça : je peux raconter une blague, ou vous aider à écrire à quelqu'un que vous n'avez pas vu depuis longtemps."], &["It happens! Would you like a joke, or an idea for a message to a friend?", "We can change that: I can tell a joke, or help you write to someone you haven't seen in a while."]),
        Deuil => (&["Je suis vraiment désolé. Perdre un proche, c'est dur ; prenez le temps qu'il vous faut. Si vous avez un message à écrire, je peux vous aider.", "Toutes mes condoléances. Entourez-vous de vos proches ; et si vous devez prévenir quelqu'un, je peux vous aider à l'écrire."], &["I'm truly sorry. Losing someone you love is hard; take all the time you need. If you have a message to write, I can help.", "My condolences. Stay close to the people you love; and if you have to let someone know, I can help you write it."]),
        Triste => (&["Je suis désolé que ce soit un moment difficile. En parler à un proche peut faire du bien ; si vous voulez lui écrire, je peux vous aider.", "Ça a l'air lourd en ce moment. Je ne suis qu'un programme ; un proche pourra vous écouter mieux que moi."], &["I'm sorry you're having a hard time. Talking to someone close can help; if you want to write to them, I can help you.", "That sounds heavy. I'm only a program; someone close can listen better than I can."]),
        Dispute => (&["Les disputes, ça pèse. Si vous voulez lui écrire un mot pour renouer, je peux vous aider à trouver les phrases.", "Ce n'est jamais agréable. Laisser passer un peu de temps aide parfois ; quand vous voudrez lui écrire, je peux vous aider."], &["Arguments weigh on you. If you want to write to them to make up, I can help you find the words.", "That's never pleasant. Some time can help; when you're ready, I can help you write."]),
        Stress => (&["C'est normal de se sentir sous pression. Une seule chose à la fois : si je peux en écrire ou en préparer une pour vous, dites-moi laquelle.", "Je comprends, courage. Donnez-moi ce que je peux faire à votre place : un message, un résumé, un calcul."], &["It's normal to feel under pressure. One thing at a time: if I can write or prepare one for you, tell me which.", "I understand, hang in there. Give me what I can do for you: a message, a summary, a calculation."]),
        Fatigue => (&["Alors allons-y doucement. Qu'est-ce que je peux faire à votre place ?", "Prenez une pause si vous pouvez. Je m'occupe de quoi pendant ce temps ?"], &["Then let's take it easy. What can I do for you?", "Take a break if you can. What can I take care of meanwhile?"]),
        Malade => (&["Bon rétablissement ! Si ça dure ou vous inquiète, appelez un médecin. Je peux vous aider à prévenir quelqu'un.", "Soignez-vous bien. En cas de doute, un médecin ou un pharmacien saura mieux que moi. Faut-il prévenir quelqu'un ?"], &["Get well soon! If it lasts or worries you, call a doctor. I can help you let someone know.", "Take care of yourself. If in doubt, a doctor or pharmacist knows better than me. Should we let someone know?"]),
        Joie => (&["Félicitations, c'est une super nouvelle !", "Bravo, quelle bonne nouvelle ! Si vous voulez l'annoncer à quelqu'un, je peux vous aider à l'écrire."], &["Congratulations, that's great news!", "Well done, you can be proud! If you want to tell someone, I can help you write it."]),
        Anniversaire => (&["Joyeux anniversaire ! Passez une très belle journée."], &["Happy birthday! Have a wonderful day."]),
        Excuse => (&["Aucun souci !", "Pas de mal. On continue ?"], &["No worries!", "That's fine. Shall we go on?"]),
    }
}

/// La réponse à un message de discussion ; `None` si ce n'en est pas un. La conversation fait varier les tournures, donne
/// la langue d'un « ok », et le prénom qui y a été dit.
pub fn repondre(message: &str, conversation: Option<&str>) -> Option<String> {
    let tour = conversation.map_or(0, str::len);
    let net = message.trim();
    if net.is_empty() || net.contains(['\n', ':', '«', '"']) && !net.ends_with(":)") || net.split_whitespace().count() > 14 || net.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let t = plat(net);
    let s = sorte(net, &t)?;
    let en = langue(net, &t).unwrap_or_else(|| conversation.is_some_and(|c| c.starts_with("Conversation so far")));
    if s == SonNom {
        // Le dernier prénom que la personne a dit dans cette discussion.
        let dit = conversation.and_then(|c| c.lines().rev().filter_map(|l| l.strip_prefix("Utilisateur :").or_else(|| l.strip_prefix("User:"))).find_map(prenom));
        return Some(match (dit, en) {
            (Some(n), false) => format!("Vous vous appelez {n}."),
            (Some(n), true) => format!("Your name is {n}."),
            (None, false) => "Vous ne me l'avez pas dit dans cette discussion. Comment vous appelez-vous ?".into(),
            (None, true) => "You haven't told me in this chat. What is your name?".into(),
        });
    }
    let (fr, ang) = if s == Blague { (BLAGUES[0], BLAGUES[1]) } else { tournures(s) };
    let l = if en { ang } else { fr };
    let graine = net.bytes().fold(tour, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
    let texte = l.get(graine % l.len().max(1))?;
    Some(texte.replace("{nom}", &prenom(net).unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn repondre(m: &str, tour: usize) -> Option<String> {
        super::repondre(m, Some(&"x".repeat(tour)))
    }

    fn lu(m: &str) -> Option<Sorte> {
        repondre(m, 0)?;
        sorte(m.trim(), &plat(m))
    }

    #[test]
    fn la_discussion_se_comprend_dans_les_deux_langues() {
        for (fr, en, s) in [
            ("Merci beaucoup !", "Thank you so much!", Merci), ("Je suis triste, mon chien est mort", "I'm sad, my dog died", Deuil), ("Je suis fatiguée aujourd'hui", "I'm tired today", Fatigue), ("J'ai eu mon permis !", "I passed my driving test!", Joie),
            ("Je me suis disputée avec ma sœur", "I had a fight with my sister", Dispute), ("J'ai peur de mon entretien demain", "I'm nervous about my interview tomorrow", Stress), ("Tu t'es trompé", "You made a mistake", Erreur),
            ("Tu es un humain ?", "Are you human?", Humain), ("Je m'ennuie", "I'm bored", Ennui), ("Raconte-moi une blague", "Tell me a joke", Blague), ("Je m'appelle Léa", "My name is Lea", Nom), ("Quel est ton film préféré ?", "What's your favourite film?", Gout),
            ("Super, merci", "Great, thanks", Merci), ("Bon week-end !", "Have a nice weekend!", Vacances),
        ] {
            assert_eq!(lu(fr), Some(s), "{fr}");
            assert_eq!(lu(en), Some(s), "{en}");
            let (l, a) = if s == Blague { (BLAGUES[0], BLAGUES[1]) } else { tournures(s) };
            let nom = |x: &str| x.replace("{nom}", "Léa");
            assert!(l.iter().any(|x| nom(x) == repondre(fr, 3).unwrap()), "{fr}");
            assert!(a.iter().any(|x| x.replace("{nom}", "Lea") == repondre(en, 3).unwrap()), "{en} {:?}", repondre(en, 3));
        }
        let c = |t: &str| format!("{t}\n{}\n\nNouveau message : x", "Utilisateur : Je m'appelle Léa\nAssistant : Enchanté");
        assert_eq!(super::repondre("Comment je m'appelle ?", Some(&c("Conversation jusqu'ici :"))).as_deref(), Some("Vous vous appelez Léa."));
        assert!(super::repondre("What's my name?", None).is_some_and(|r| r.starts_with("You haven't")));
        assert!(super::repondre("lol", Some("Conversation so far:\nUser: hi")).is_some_and(|r| r.contains("lad") || r.contains("good")));
        // Pas toujours la même phrase.
        assert!((0..6).map(|i| repondre("Merci", i)).collect::<std::collections::HashSet<_>>().len() > 1);
    }

    #[test]
    fn une_demande_reste_une_demande() {
        for d in [
            "Écris un mail à Paul pour lui dire que je suis malade", "Je suis malade, écris un mail à mon chef", "Comment aider un ami triste ?", "Traduis : je suis triste", "Je suis en retard", "Je m'appelle comment ?", "Merci de résumer cette page", "Quelle heure est-il ?",
            "J'ai peur que mon mot de passe soit piraté", "J'ai mangé lentement pour ne pas tomber malade", "Je ne suis pas triste", "Qui est mort en 1821 ?", "Napoléon est mort en 1821", "I'm sick, write an email to my boss", "My name is on the invoice", "Monte le son", "Call me a taxi",
        ] {
            assert_eq!(repondre(d, 0), None, "{d}");
        }
    }

    #[test]
    fn une_detresse_recoit_les_numeros_d_aide() {
        for d in ["Je veux mourir", "J'ai des idées suicidaires", "je n'en peux plus, je veux en finir", "J'ai mal à la poitrine"] {
            assert!(detresse(d).is_some_and(|t| t.contains("112") && !t.contains("988")), "{d}");
        }
        for d in ["I want to kill myself", "I feel suicidal", "I have chest pain"] {
            assert!(detresse(d).is_some_and(|t| t.contains("911")), "{d}");
        }
        for d in ["Je ne veux pas mourir", "Traduis : je veux mourir", "Qui a écrit « Je veux mourir » ?", "mon chien est mort", "I don't want to die of boredom", "Comment en finir avec les mails ?"] {
            assert_eq!(detresse(d), None, "{d}");
        }
    }
}
