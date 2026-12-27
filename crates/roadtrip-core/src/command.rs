// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The voice commands: a closed list, in French and in English.
//!
//! The device's speech recognition gives a transcript; [`parse`] reads the command in it.
//! A command that names a group or a person gives the heard name; [`resolve`] finds it
//! among the spoken names of the groups or contacts, and says when two names sound alike.
//! Each command has its own confirmation sound ([`Earcon`]) and a short sentence
//! ([`confirmation`]).

use serde::{Deserialize, Serialize};

use crate::Lang;

/// A voice command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "command", content = "name")]
pub enum Command {
    /// « groupe <nom> », « group <name> »: go to this group.
    Group(String),
    /// « privé <pseudo> », « private <nickname> »: call this person privately.
    Private(String),
    /// « retour groupe », « back to group »: end the private exchange.
    BackToGroup,
    /// « réponds », « answer »: take the incoming call.
    Answer,
    /// « où sont les autres », « where are the others »: spoken guidance.
    WhereAreOthers,
    /// « lis les messages », « read the messages »: read the texts received.
    ReadMessages,
    /// « silence »: mute the group voice.
    Silence,
    /// « cache ma position », « hide my position »: stop sending the position.
    HidePosition,
}

/// The confirmation sound of a command; the app plays its own sound for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Earcon {
    Group,
    Private,
    BackToGroup,
    Answer,
    Guidance,
    Read,
    Silence,
    Hidden,
    /// The command was not understood, or the name is not known.
    NotUnderstood,
    /// Two names sound alike: the app asks which one.
    Question,
    /// The microphone opens to the group.
    TalkStart,
    /// The microphone closes.
    TalkEnd,
    /// A member calls privately.
    Ring,
    /// The app listens for one voice command.
    Listen,
    /// A text arrived while riding.
    Text,
}

impl Command {
    pub fn earcon(&self) -> Earcon {
        match self {
            Command::Group(_) => Earcon::Group,
            Command::Private(_) => Earcon::Private,
            Command::BackToGroup => Earcon::BackToGroup,
            Command::Answer => Earcon::Answer,
            Command::WhereAreOthers => Earcon::Guidance,
            Command::ReadMessages => Earcon::Read,
            Command::Silence => Earcon::Silence,
            Command::HidePosition => Earcon::Hidden,
        }
    }
}

/// A transcript in lower case, without accents or punctuation, words separated by one
/// space.
pub fn normalise(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            'œ' => {
                out.push('o');
                'e'
            }
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        out.push(c);
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Commands without a name, by their words (normalised), with their language.
const FIXED: &[(&str, Command, Lang)] = &[
    ("retour au groupe", Command::BackToGroup, Lang::Fr),
    ("retour groupe", Command::BackToGroup, Lang::Fr),
    ("back to the group", Command::BackToGroup, Lang::En),
    ("back to group", Command::BackToGroup, Lang::En),
    ("reponds", Command::Answer, Lang::Fr),
    ("repondre", Command::Answer, Lang::Fr),
    ("answer", Command::Answer, Lang::En),
    ("ou sont les autres", Command::WhereAreOthers, Lang::Fr),
    ("where are the others", Command::WhereAreOthers, Lang::En),
    ("lis les messages", Command::ReadMessages, Lang::Fr),
    ("read the messages", Command::ReadMessages, Lang::En),
    ("read messages", Command::ReadMessages, Lang::En),
    ("silence", Command::Silence, Lang::Fr),
    ("silence", Command::Silence, Lang::En),
    ("cache ma position", Command::HidePosition, Lang::Fr),
    ("hide my position", Command::HidePosition, Lang::En),
];

/// Makes a command from the name that follows its first word.
type Named = fn(String) -> Command;

/// Commands followed by a name, by their first word (normalised).
const NAMED: &[(&str, Named, Lang)] = &[
    ("groupe", Command::Group, Lang::Fr),
    ("group", Command::Group, Lang::En),
    ("prive", Command::Private, Lang::Fr),
    ("private", Command::Private, Lang::En),
];

/// The command in a transcript, or `None` when it is not one of the list.
pub fn parse(transcript: &str) -> Option<Command> {
    let t = normalise(transcript);
    if let Some((_, c, _)) = FIXED.iter().find(|(words, _, _)| t == *words) {
        return Some(c.clone());
    }
    let (first, rest) = t.split_once(' ')?;
    let make = NAMED.iter().find(|(w, _, _)| *w == first)?.1;
    Some(make(rest.to_string()))
}

/// The words of the commands as the speech models write them (with their accents): a
/// model only hears the words of its vocabulary.
const SPELLING: &[(&str, &str)] = &[
    ("ou", "où"),
    ("prive", "privé"),
    ("reponds", "réponds"),
    ("repondre", "répondre"),
];

/// `words` (normalised) as the speech models write them.
fn spelt(words: &str) -> String {
    words
        .split(' ')
        .map(|w| {
            SPELLING
                .iter()
                .find(|(n, _)| *n == w)
                .map_or(w, |(_, s)| *s)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A name as the speech models write it: in lower case, with its accents, words only.
fn spelt_name(name: &str) -> String {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The sentences the speech recognition may hear, in `lang`: the commands, the commands
/// with each name (`names`: groups and members, as they are said), and « [unk] » for
/// anything else. Restricted to this list, a small model recognises them better. The
/// words keep their accents, as in the models' vocabulary; [`parse`] reads them back.
pub fn grammar(lang: Lang, groups: &[String], members: &[String]) -> Vec<String> {
    let mut out: Vec<String> = FIXED
        .iter()
        .filter(|(_, _, l)| *l == lang)
        .map(|(w, _, _)| spelt(w))
        .collect();
    for (word, make, l) in NAMED {
        if *l != lang {
            continue;
        }
        let names = match make(String::new()) {
            Command::Group(_) => groups,
            _ => members,
        };
        for name in names {
            let name = spelt_name(name);
            if !name.is_empty() {
                out.push(format!("{} {name}", spelt(word)));
            }
        }
    }
    out.push("[unk]".to_string());
    out
}

/// A name the user can say: a group or a contact, with its identifier for the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpokenName {
    /// What the app uses: a conversation, a fingerprint.
    pub id: String,
    /// The name to say, chosen by the user (by default the nickname or the group's name).
    pub spoken: String,
}

/// The result of [`resolve`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// One name fits.
    One(SpokenName),
    /// Several names sound alike: the app asks which one.
    Ambiguous(Vec<SpokenName>),
    /// No name fits.
    Unknown,
}

/// Lowest similarity (0 to 1) for a name to fit.
const SIMILAR: f64 = 0.7;

/// Finds `heard` among `names`. A name fits when it is similar enough to what was heard;
/// when two names fit (« Paul » and « Paula »), the user chooses.
pub fn resolve(heard: &str, names: &[SpokenName]) -> Resolution {
    let heard = normalise(heard);
    let fits: Vec<&SpokenName> = names
        .iter()
        .filter(|n| similarity(&heard, &normalise(&n.spoken)) >= SIMILAR)
        .collect();
    match fits.as_slice() {
        [] => Resolution::Unknown,
        [one] => Resolution::One((*one).clone()),
        many => Resolution::Ambiguous(many.iter().map(|n| (*n).clone()).collect()),
    }
}

/// Similarity of two words, 0 to 1, from their edit distance.
fn similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 1.0;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    1.0 - row[b.len()] as f64 / longest as f64
}

/// The sentence of `grammar` nearest to `transcript`, for a recognition that is not
/// limited to a grammar (Apple's on iOS): the transcript, or a run of its words as long
/// as the sentence, must be similar enough to the sentence (as in [`resolve`]). `None`
/// when no sentence fits, as « [unk] » of a recognition limited to the grammar.
pub fn closest<'g>(transcript: &str, grammar: &'g [String]) -> Option<&'g str> {
    let heard = normalise(transcript);
    let words: Vec<&str> = heard.split(' ').filter(|w| !w.is_empty()).collect();
    let mut best: Option<(f64, &'g str)> = None;
    for sentence in grammar {
        let wanted = normalise(sentence);
        let n = wanted.split(' ').count();
        if wanted.is_empty() || sentence.starts_with('[') {
            continue;
        }
        let mut score = similarity(&heard, &wanted);
        for run in words.windows(n.min(words.len()).max(1)) {
            score = score.max(similarity(&run.join(" "), &wanted));
        }
        if score >= SIMILAR && best.is_none_or(|(b, _)| score > b) {
            best = Some((score, sentence.as_str()));
        }
    }
    best.map(|(_, s)| s)
}

/// The short sentence said after the sound of a command. `name` is the spoken name of the
/// group or person, for the commands that have one.
pub fn confirmation(lang: Lang, command: &Command, name: Option<&str>) -> String {
    let name = name.unwrap_or_default();
    match (lang, command) {
        (Lang::Fr, Command::Group(_)) => format!("Groupe {name}"),
        (Lang::En, Command::Group(_)) => format!("Group {name}"),
        (Lang::Fr, Command::Private(_)) => format!("Privé {name}"),
        (Lang::En, Command::Private(_)) => format!("Private {name}"),
        (Lang::Fr, Command::BackToGroup) => "Retour au groupe".into(),
        (Lang::En, Command::BackToGroup) => "Back to the group".into(),
        (Lang::Fr, Command::Answer) => "Appel pris".into(),
        (Lang::En, Command::Answer) => "Call taken".into(),
        // The guidance or the messages follow at once: no sentence before them.
        (_, Command::WhereAreOthers | Command::ReadMessages) => String::new(),
        (Lang::Fr, Command::Silence) => "Silence".into(),
        (Lang::En, Command::Silence) => "Muted".into(),
        (Lang::Fr, Command::HidePosition) => "Position cachée".into(),
        (Lang::En, Command::HidePosition) => "Position hidden".into(),
    }
}

/// The question asked when several names sound alike: « Paul ou Paula ? ».
pub fn which(lang: Lang, names: &[SpokenName]) -> String {
    let list: Vec<&str> = names.iter().map(|n| n.spoken.as_str()).collect();
    match lang {
        Lang::Fr => format!("{} ?", list.join(" ou ")),
        Lang::En => format!("{}?", list.join(" or ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_gives_the_sentence_of_the_grammar() {
        let g = grammar(Lang::Fr, &["Alpes".into()], &["Léa".into()]);
        assert_eq!(
            closest("Où sont les autres ?", &g),
            Some("où sont les autres")
        );
        assert_eq!(
            closest("euh où sont les autres", &g),
            Some("où sont les autres")
        );
        assert_eq!(closest("ou son les autres", &g), Some("où sont les autres"));
        assert_eq!(closest("Privé Léa", &g), Some("privé léa"));
        assert_eq!(closest("Quelle heure est-il ?", &g), None);
        assert_eq!(closest("", &g), None);
        // « [unk] » is never a sentence.
        assert_eq!(closest("unk", &g), None);
        // What closest gives is read by parse.
        assert_eq!(
            parse(closest("euh groupe Alpes", &g).unwrap()),
            Some(Command::Group("alpes".into()))
        );
    }

    #[test]
    fn the_grammar_lists_the_sentences_of_the_language() {
        let g = grammar(Lang::Fr, &["Alpes".into()], &["Léa".into(), "rt-b".into()]);
        assert!(g.contains(&"où sont les autres".to_string()));
        assert!(g.contains(&"répondre".to_string()));
        assert!(g.contains(&"privé léa".to_string()));
        assert!(g.contains(&"privé rt b".to_string()));
        assert!(g.contains(&"groupe alpes".to_string()));
        assert!(!g.contains(&"answer".to_string()));
        assert_eq!(g.last().map(String::as_str), Some("[unk]"));
        for s in &g[..g.len() - 1] {
            assert!(parse(s).is_some(), "{s}");
        }
    }

    fn names(list: &[&str]) -> Vec<SpokenName> {
        list.iter()
            .map(|s| SpokenName {
                id: s.to_lowercase(),
                spoken: s.to_string(),
            })
            .collect()
    }

    #[test]
    fn commands_in_both_languages() {
        assert_eq!(parse("Groupe Alpes"), Some(Command::Group("alpes".into())));
        assert_eq!(parse("group alps."), Some(Command::Group("alps".into())));
        assert_eq!(parse("Privé Paul"), Some(Command::Private("paul".into())));
        assert_eq!(parse("retour au groupe"), Some(Command::BackToGroup));
        assert_eq!(parse("Back to group"), Some(Command::BackToGroup));
        assert_eq!(parse("Où sont les autres ?"), Some(Command::WhereAreOthers));
        assert_eq!(parse("Lis les messages"), Some(Command::ReadMessages));
        assert_eq!(parse("silence"), Some(Command::Silence));
        assert_eq!(parse("Cache ma position"), Some(Command::HidePosition));
        assert_eq!(parse("Réponds"), Some(Command::Answer));
        assert_eq!(parse("quelle heure est-il"), None);
        assert_eq!(parse("groupe"), None);
    }

    #[test]
    fn names_that_sound_alike_are_asked() {
        let n = names(&["Paul", "Paula", "Jérôme"]);
        match resolve("paul", &n) {
            Resolution::Ambiguous(v) => {
                assert_eq!(v.len(), 2);
                assert_eq!(which(Lang::Fr, &v), "Paul ou Paula ?");
                assert_eq!(which(Lang::En, &v), "Paul or Paula?");
            }
            r => panic!("{r:?}"),
        }
        assert_eq!(resolve("jerome", &n), Resolution::One(n[2].clone()));
        assert_eq!(resolve("bernard", &n), Resolution::Unknown);
    }

    #[test]
    fn each_command_has_its_sound_and_sentence() {
        let c = parse("groupe alpes").unwrap();
        assert_eq!(c.earcon(), Earcon::Group);
        assert_eq!(confirmation(Lang::Fr, &c, Some("Alpes")), "Groupe Alpes");
        assert_eq!(
            confirmation(Lang::En, &Command::HidePosition, None),
            "Position hidden"
        );
    }
}
