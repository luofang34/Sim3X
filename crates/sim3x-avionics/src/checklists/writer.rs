//! Writing the file of checklists.

use alloc::vec::Vec;

use super::form::{self, byte, sign, within};
use super::{
    CheckItem, Checklist, ChecklistFault, Checklists, LONGEST, LONGEST_LINE, ListGroup, MOST_LINES,
    MOST_LISTS, Placing,
};

type Written = Result<(), ChecklistFault>;

/// The bytes of the file that has these `lists`.
///
/// # Errors
///
/// When they have something that no file can hold, with the line it would be in: a letter
/// that the character set lacks, or the sign that parts an item from its response.
pub fn write(lists: &Checklists) -> Result<Vec<u8>, ChecklistFault> {
    let mut writer = Writer {
        bytes: form::BEGIN.to_vec(),
        line: 1,
    };
    for place in [lists.first.group, lists.first.list] {
        let place = u8::try_from(place).map_err(|_| ChecklistFault::TooLarge)?;
        writer.bytes.push(place);
    }
    writer.bytes.extend(form::LINE_END);
    for words in [
        &lists.name,
        &lists.model,
        &lists.aircraft,
        &lists.manufacturer,
        &lists.copyright,
    ] {
        // The editor of the original displays takes a file with an empty one for damaged.
        writer.line(&[], if words.is_empty() { " " } else { words })?;
    }
    within(lists.groups.len(), MOST_LISTS)?;
    for group in &lists.groups {
        writer.group(group)?;
    }
    writer.line(form::END, "")?;
    let seal = form::seal(&writer.bytes);
    writer.bytes.extend(seal);
    within(writer.bytes.len(), LONGEST)?;
    Ok(writer.bytes)
}

/// The file as far as it is written, and the number of its last line.
struct Writer {
    bytes: Vec<u8>,
    line: u32,
}

impl Writer {
    const fn fault(&self) -> ChecklistFault {
        ChecklistFault::Line(self.line)
    }

    /// Writes a line of `signs` and `words`.
    fn line(&mut self, signs: &[u8], words: &str) -> Written {
        self.line = self.line.wrapping_add(1);
        let letters: Option<Vec<u8>> = words.chars().map(byte).collect();
        let letters = letters.ok_or(self.fault())?;
        within(signs.len().saturating_add(letters.len()), LONGEST_LINE)?;
        self.bytes.extend_from_slice(signs);
        self.bytes.extend(letters);
        self.bytes.extend(form::LINE_END);
        Ok(())
    }

    fn group(&mut self, group: &ListGroup) -> Written {
        within(group.lists.len(), MOST_LISTS)?;
        self.line(&[form::GROUP, b'0'], &group.name)?;
        for list in &group.lists {
            self.list(list)?;
        }
        self.line(form::GROUP_END, "")
    }

    fn list(&mut self, list: &Checklist) -> Written {
        within(list.items.len(), MOST_LINES)?;
        self.line(&[form::LIST, b'0'], &list.title)?;
        for item in &list.items {
            self.item(item)?;
        }
        self.line(form::LIST_END, "")
    }

    fn item(&mut self, item: &CheckItem) -> Written {
        match item {
            CheckItem::Blank => self.line(&[], ""),
            CheckItem::Words {
                placing,
                tone,
                words,
            } => {
                let mut tones = form::TONES.iter();
                let kind = tones.find(|(_, other)| other == tone);
                let (kind, _) = *kind.ok_or(self.next())?;
                self.placed(kind, *placing, words)
            }
            CheckItem::Check {
                placing,
                challenge,
                response: None,
            } => self.placed(form::CHECK, *placing, challenge),
            CheckItem::Check {
                placing,
                challenge,
                response: Some(response),
            } => {
                if challenge.contains(form::BETWEEN) {
                    return Err(self.next());
                }
                let words = [challenge.as_str(), response].join(form::BETWEEN);
                self.placed(form::ANSWERED, *placing, &words)
            }
        }
    }

    fn placed(&mut self, kind: u8, placing: Placing, words: &str) -> Written {
        let place = sign(placing).ok_or(self.next())?;
        self.line(&[kind, place], words)
    }

    /// What is wrong with the line that would come next.
    const fn next(&self) -> ChecklistFault {
        ChecklistFault::Line(self.line.wrapping_add(1))
    }
}
