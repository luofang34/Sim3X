//! Reading the file of checklists.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::form::{self, letter, placing, within};
use super::{
    CheckItem, Checklist, ChecklistFault, Checklists, LONGEST, LONGEST_LINE, ListAt, ListGroup,
    MOST_LINES, MOST_LISTS,
};

type Read<T> = Result<T, ChecklistFault>;

/// The checklists in the `bytes` of a file. Groups without a list and lists without a line are
/// left out.
///
/// # Errors
///
/// When the bytes are not such a file from the first to the last.
pub fn read(bytes: &[u8]) -> Read<Checklists> {
    within(bytes.len(), LONGEST)?;
    if !bytes.starts_with(&form::BEGIN) {
        return Err(ChecklistFault::OtherForm);
    }
    let sealed = bytes.split_last_chunk();
    let (whole, seal) = sealed.ok_or(ChecklistFault::Damaged)?;
    if *seal != form::seal(whole) {
        return Err(ChecklistFault::Damaged);
    }
    let opened = whole.strip_prefix(&form::BEGIN);
    let Some([group, list, b'\r', b'\n', lines @ ..]) = opened else {
        return Err(ChecklistFault::Damaged);
    };
    let first = ListAt {
        group: usize::from(*group),
        list: usize::from(*list),
    };
    let mut reader = Reader {
        rest: lines,
        line: 1,
    };
    let lists = reader.file(first)?;
    if reader.rest.is_empty() {
        Ok(lists)
    } else {
        reader.line = reader.line.wrapping_add(1);
        Err(reader.fault())
    }
}

/// What of the lines is still to be read, and the number of the last that was.
struct Reader<'a> {
    rest: &'a [u8],
    line: u32,
}

impl<'a> Reader<'a> {
    const fn fault(&self) -> ChecklistFault {
        ChecklistFault::Line(self.line)
    }

    /// The next line, without its end.
    fn next(&mut self) -> Read<&'a [u8]> {
        self.line = self.line.wrapping_add(1);
        let mut ends = self.rest.windows(form::LINE_END.len());
        let end = ends.position(|end| end == form::LINE_END);
        let (line, rest) = end
            .and_then(|end| self.rest.split_at_checked(end))
            .ok_or(self.fault())?;
        within(line.len(), LONGEST_LINE)?;
        self.rest = rest.strip_prefix(&form::LINE_END).unwrap_or(rest);
        Ok(line)
    }

    /// The words of the last line that was read.
    fn words(&self, bytes: &[u8]) -> Read<String> {
        let letters = bytes.iter().map(|byte| letter(*byte));
        letters.collect::<Option<_>>().ok_or(self.fault())
    }

    /// The next line, which is one of those that describe the file. An empty one has a space.
    fn described(&mut self) -> Read<String> {
        let line = self.next()?;
        self.words(line.trim_ascii())
    }

    fn file(&mut self, first: ListAt) -> Read<Checklists> {
        let mut file = Checklists {
            name: self.described()?,
            model: self.described()?,
            aircraft: self.described()?,
            manufacturer: self.described()?,
            copyright: self.described()?,
            ..Checklists::default()
        };
        let mut groups: usize = 0;
        loop {
            let line = self.next()?;
            if line == form::END {
                return Ok(file);
            }
            let name = self.named(line, form::GROUP)?;
            let wanted = (groups == first.group).then_some(first.list);
            let (lists, open) = self.lists(wanted)?;
            if let Some(list) = open {
                file.first = ListAt {
                    group: file.groups.len(),
                    list,
                };
            }
            if !lists.is_empty() {
                file.groups.push(ListGroup { name, lists });
            }
            groups = groups.wrapping_add(1);
            within(groups, MOST_LISTS)?;
        }
    }

    /// The name in a `line` that `begins` a group or a list.
    fn named(&self, line: &[u8], begins: u8) -> Read<String> {
        match line {
            [sign, place, name @ ..] if *sign == begins && placing(*place).is_some() => {
                self.words(name)
            }
            _ => Err(self.fault()),
        }
    }

    /// The lists up to the end of a group, and where among them the `wanted` one is.
    fn lists(&mut self, wanted: Option<usize>) -> Read<(Vec<Checklist>, Option<usize>)> {
        let mut lists = Vec::new();
        let mut open = None;
        let mut count: usize = 0;
        loop {
            let line = self.next()?;
            if line == form::GROUP_END {
                return Ok((lists, open));
            }
            let title = self.named(line, form::LIST)?;
            let items = self.items()?;
            if !items.is_empty() {
                if wanted == Some(count) {
                    open = Some(lists.len());
                }
                lists.push(Checklist { title, items });
            }
            count = count.wrapping_add(1);
            within(count, MOST_LISTS)?;
        }
    }

    /// The lines up to the end of a list.
    fn items(&mut self) -> Read<Vec<CheckItem>> {
        let mut items = Vec::new();
        loop {
            let line = self.next()?;
            if line == form::LIST_END {
                return Ok(items);
            }
            items.push(self.item(line)?);
            within(items.len(), MOST_LINES)?;
        }
    }

    fn item(&self, line: &[u8]) -> Read<CheckItem> {
        let (kind, place, words) = match line {
            [] => return Ok(CheckItem::Blank),
            [kind, place, words @ ..] => (*kind, *place, words),
            [_] => return Err(self.fault()),
        };
        let placing = placing(place).ok_or(self.fault())?;
        if kind == form::CHECK {
            return Ok(CheckItem::Check {
                placing,
                challenge: self.words(words)?,
                response: None,
            });
        }
        if kind == form::ANSWERED {
            let words = self.words(words)?;
            let parts = words.split_once(form::BETWEEN);
            let (challenge, response) = parts.ok_or(self.fault())?;
            return Ok(CheckItem::Check {
                placing,
                challenge: challenge.to_owned(),
                response: Some(response.to_owned()),
            });
        }
        let mut tones = form::TONES.iter();
        let tone = tones.find(|(letter, _)| *letter == kind);
        Ok(CheckItem::Words {
            placing,
            tone: tone.ok_or(self.fault())?.1,
            words: self.words(words)?,
        })
    }
}
