// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! Nothing to read while riding: what the rider hears when a text of the group arrives,
//! and the queue of what waits for the stop.

use crate::command::Earcon;
use crate::settings::TextWhileRiding;
use crate::Lang;

/// Longest part of a text read aloud, in characters: a long text is cut, and the rest
/// waits for the stop.
pub const READ_MAX: usize = 200;

/// What the rider hears.
#[derive(Clone, Debug, PartialEq)]
pub struct Announce {
    pub sound: Earcon,
    /// The sentence to read aloud, if the setting asks for it.
    pub speech: Option<String>,
}

/// A text of the group arrives. `None` when the screen shows it (stopped, or a
/// passenger).
pub fn announce(
    lang: Lang,
    setting: TextWhileRiding,
    sound_only: bool,
    author: &str,
    text: &str,
) -> Option<Announce> {
    if !sound_only {
        return None;
    }
    let speech = match setting {
        TextWhileRiding::Sound => None,
        TextWhileRiding::ReadAloud => Some(spoken(lang, author, text)),
    };
    Some(Announce {
        sound: Earcon::Text,
        speech,
    })
}

/// « Paul : on s'arrête au prochain village », the text as it is read: without the marks
/// of Markdown and without links, cut at [`READ_MAX`] characters.
pub fn spoken(lang: Lang, author: &str, text: &str) -> String {
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        if word.starts_with("http://") || word.starts_with("https://") {
            words.push(match lang {
                Lang::Fr => "(lien)",
                Lang::En => "(link)",
            });
            continue;
        }
        let w = word.trim_matches(|c| matches!(c, '*' | '_' | '`' | '#' | '>' | '~'));
        if !w.is_empty() {
            words.push(w);
        }
    }
    let mut said = words.join(" ");
    if said.chars().count() > READ_MAX {
        said = said.chars().take(READ_MAX).collect();
        said.push('…');
    }
    let author = author.split('#').next().unwrap_or(author);
    match lang {
        Lang::Fr => format!("{author} : {said}"),
        Lang::En => format!("{author}: {said}"),
    }
}

/// Texts received, kept for the stop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inbox {
    items: Vec<Received>,
    /// The rider has not seen them yet.
    unread: usize,
}

/// A text kept for the stop.
#[derive(Clone, Debug, PartialEq)]
pub struct Received {
    pub author: String,
    pub text: String,
    pub t_ms: u64,
}

/// Texts kept: the oldest go first.
pub const INBOX_MAX: usize = 50;

impl Inbox {
    pub fn push(&mut self, author: &str, text: &str, t_ms: u64) {
        self.items.push(Received {
            author: author.to_string(),
            text: text.to_string(),
            t_ms,
        });
        if self.items.len() > INBOX_MAX {
            self.items.remove(0);
        }
        self.unread = (self.unread + 1).min(self.items.len());
    }

    /// The texts, the latest last.
    pub fn items(&self) -> &[Received] {
        &self.items
    }

    pub fn unread(&self) -> usize {
        self.unread
    }

    /// The rider saw them (the stopped screen shows them).
    pub fn seen(&mut self) {
        self.unread = 0;
    }

    /// The unread texts as one text to read aloud (« read the messages »), then marked
    /// read.
    pub fn read_unread(&mut self, lang: Lang) -> Option<String> {
        if self.unread == 0 {
            return None;
        }
        let from = self.items.len() - self.unread;
        let text = self.items[from..]
            .iter()
            .map(|r| spoken(lang, &r.author, &r.text))
            .collect::<Vec<_>>()
            .join(". ");
        self.unread = 0;
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_while_riding_is_a_sound_or_is_read() {
        assert_eq!(
            announce(Lang::Fr, TextWhileRiding::Sound, true, "Paul", "salut"),
            Some(Announce {
                sound: Earcon::Text,
                speech: None
            })
        );
        let a = announce(
            Lang::Fr,
            TextWhileRiding::ReadAloud,
            true,
            "Paul#43eb",
            "**Pause** au col https://example.org",
        )
        .unwrap();
        assert_eq!(a.speech.as_deref(), Some("Paul : Pause au col (lien)"));
        assert_eq!(
            announce(Lang::Fr, TextWhileRiding::ReadAloud, false, "Paul", "x"),
            None,
            "the screen shows it"
        );
        let long = "mot ".repeat(100);
        assert!(spoken(Lang::En, "Léa", &long).ends_with('…'));
    }

    #[test]
    fn the_inbox_keeps_the_texts_for_the_stop() {
        let mut inbox = Inbox::default();
        assert_eq!(inbox.read_unread(Lang::Fr), None);
        inbox.push("Paul", "un", 1);
        inbox.push("Léa", "deux", 2);
        assert_eq!(inbox.unread(), 2);
        assert_eq!(
            inbox.read_unread(Lang::Fr).as_deref(),
            Some("Paul : un. Léa : deux")
        );
        assert_eq!(inbox.unread(), 0);
        for i in 0..60 {
            inbox.push("Paul", "x", i);
        }
        assert_eq!(inbox.items().len(), INBOX_MAX);
        inbox.seen();
        assert_eq!(inbox.unread(), 0);
    }
}
