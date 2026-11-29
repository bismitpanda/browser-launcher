use std::fmt::Write as _;
use std::io::{self, BufRead, Write};

use browser_launcher_core::layout::{Count, Item, Move};

pub struct Terminal {
    pub input: Box<dyn BufRead>,
    pub output: Box<dyn Write>,
}

const ASKED: &str = "Carry them over? Yes carries them over; no drops them all. [yes/no] ";

const AGAIN: &str = "Answer yes or no. [yes/no] ";

#[must_use]
pub fn question(reference: &str, moving: &Move, counts: &[Count]) -> String {
    let mut text = format!(
        "The data folder of {reference} changes from {} to {}. The launcher keeps, for this browser's profiles:\n",
        moving.from.display(),
        moving.to.display()
    );
    for count in counts {
        let (one, several) = words(count.item);
        let named = if count.stored == 1 { one } else { several };
        writeln!(
            text,
            "  {} {named}, {} with the same profile in the new folder",
            count.stored, count.carried
        )
        .ok();
    }
    let stored: usize = counts.iter().map(|count| count.stored).sum();
    let carried: usize = counts.iter().map(|count| count.carried).sum();
    writeln!(
        text,
        "{carried} of these {stored} can be carried over to the new folder; the other {} are lost either way.",
        stored - carried
    )
    .ok();
    text.push_str(ASKED);
    text
}

#[must_use]
pub fn answer(line: &str) -> Option<bool> {
    match line.trim().to_lowercase().as_str() {
        "yes" | "y" => Some(true),
        "no" | "n" => Some(false),
        _ => None,
    }
}

pub fn asked(terminal: &mut Terminal, question: &str) -> io::Result<Option<bool>> {
    let mut prompt = question;
    loop {
        terminal.output.write_all(prompt.as_bytes())?;
        terminal.output.flush()?;
        let mut line = String::new();
        if terminal.input.read_line(&mut line)? == 0 {
            writeln!(terminal.output)?;
            return Ok(None);
        }
        if let Some(yes) = answer(&line) {
            return Ok(Some(yes));
        }
        prompt = AGAIN;
    }
}

const fn words(item: Item) -> (&'static str, &'static str) {
    match item {
        Item::Pin => ("pin", "pins"),
        Item::Name => ("name of your own", "names of your own"),
        Item::Filing => ("profile filed in a folder", "profiles filed in a folder"),
        Item::Rule => ("site rule", "site rules"),
        Item::Use => ("count of uses", "counts of uses"),
        Item::LastOpened => (
            "profile last used for a site",
            "profiles last used for a site",
        ),
    }
}

#[cfg(test)]
mod tests;
