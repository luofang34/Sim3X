//! The file of checklists, read and written.

use alloc::vec;

use super::*;

/// A file set down byte by byte, so that the reader is held to the form and not to the writer.
/// The checksum was worked out by another program.
const OURS: &[u8] = b"\xf0\xf0\xf0\xf0\x00\x01\x01\x00\r\n\
    Ours\r\nModel\r\nN1\r\n \r\n\xa9 us\r\n\
    <0Normal\r\n\
    (0Before Start\r\n\
    t0Cabin\r\n\
    r0Belts~ON\r\n\
    r2Trim~5\xb0 ~ UP\r\n\
    c1Doors\r\n\
    \r\n\
    ncBoth \x96 of them\r\n\
    )\r\n>\r\n\
    <0Emergency\r\n\
    (0Fire\r\n\
    w0Get out\r\n\
    a3Wind\r\n\
    p4Then wait\r\n\
    )\r\n>\r\n\
    END\r\n\
    \xec\xb8\x14\x6a";

fn words(tone: Tone, placing: Placing, words: &str) -> CheckItem {
    CheckItem::Words {
        placing,
        tone,
        words: words.to_owned(),
    }
}

fn check(steps: u8, challenge: &str, response: Option<&str>) -> CheckItem {
    CheckItem::Check {
        placing: Placing::In(steps),
        challenge: challenge.to_owned(),
        response: response.map(ToOwned::to_owned),
    }
}

fn group(name: &str, title: &str, items: Vec<CheckItem>) -> ListGroup {
    let title = title.to_owned();
    ListGroup {
        name: name.to_owned(),
        lists: vec![Checklist { title, items }],
    }
}

fn ours() -> Checklists {
    let before = vec![
        words(Tone::Heading, Placing::In(0), "Cabin"),
        check(0, "Belts", Some("ON")),
        check(2, "Trim", Some("5° ~ UP")),
        check(1, "Doors", None),
        CheckItem::Blank,
        words(Tone::Note, Placing::Centred, "Both – of them"),
    ];
    let fire = vec![
        words(Tone::Warning, Placing::In(0), "Get out"),
        words(Tone::Caution, Placing::In(3), "Wind"),
        words(Tone::Plain, Placing::In(4), "Then wait"),
    ];
    Checklists {
        name: "Ours".to_owned(),
        model: "Model".to_owned(),
        aircraft: "N1".to_owned(),
        manufacturer: String::new(),
        copyright: "© us".to_owned(),
        first: ListAt { group: 1, list: 0 },
        groups: vec![
            group("Normal", "Before Start", before),
            group("Emergency", "Fire", fire),
        ],
    }
}

/// A file with these `lines` after those that describe it, all of them in order but for the
/// lines themselves.
fn sealed(first: [u8; 2], lines: &str) -> Vec<u8> {
    let mut bytes = form::BEGIN.to_vec();
    bytes.extend(first);
    bytes.extend(b"\r\n1\r\n2\r\n3\r\n4\r\n5\r\n");
    bytes.extend(lines.replace('\n', "\r\n").bytes());
    let seal = form::seal(&bytes);
    bytes.extend(seal);
    bytes
}

#[test]
fn the_checksum_is_the_complement_of_the_common_one() {
    // The value every description of this checksum gives to try it with.
    assert_eq!(form::checksum(b"123456789"), 0xcbf4_3926);
    assert_eq!(form::seal(b"123456789"), (!0xcbf4_3926_u32).to_le_bytes());
}

#[test]
fn a_file_is_read_and_written_byte_for_byte() {
    assert_eq!(read(OURS), Ok(ours()));
    assert_eq!(write(&ours()).unwrap(), OURS);
}

#[test]
fn every_letter_of_the_character_set_comes_back() {
    let letters: Vec<char> = (0..=u8::MAX).filter_map(form::letter).collect();
    assert_eq!(letters.len(), 95 + 27 + 96);
    for letter in letters {
        let byte = form::byte(letter);
        assert_eq!(byte.and_then(form::letter), Some(letter));
    }
    for none in ['\n', '\t', '\u{7f}', '\u{81}', '\u{fffd}', 'Ω'] {
        assert_eq!(form::byte(none), None, "{none:?}");
    }
}

#[test]
fn a_file_that_is_damaged_anywhere_is_refused() {
    // One wrong bit in any byte.
    for place in 0..OURS.len() {
        let mut bytes = OURS.to_vec();
        bytes[place] ^= 0x04;
        let fault = read(&bytes).unwrap_err();
        let wanted = if place < form::BEGIN.len() {
            ChecklistFault::OtherForm
        } else {
            ChecklistFault::Damaged
        };
        assert_eq!(fault, wanted, "{place}");
    }
    // Cut off at any place, as when the card was taken out while it was written.
    for length in 0..OURS.len() {
        assert!(read(&OURS[..length]).is_err(), "{length}");
    }
    let longer = [OURS, b"\r\n"].concat();
    assert_eq!(read(&longer), Err(ChecklistFault::Damaged));
    assert_eq!(read(b"# Normal"), Err(ChecklistFault::OtherForm));
}

#[test]
fn a_line_that_none_can_be_is_told_with_its_number() {
    let list = |line: &str| std::format!("<0N\n(0L\n{line}\n)\n>\nEND\n");
    assert!(read(&sealed([0, 0], &list("r0A~B"))).is_ok());
    for (lines, line) in [
        // The end comes too early, or not at all.
        ("", 7),
        ("<0N\n(0L\n", 9),
        ("<0N\n(0L\nr0A~B\n)\n>\n", 12),
        ("<0N\nEND\n", 8),
        ("<0N\n(0L\nr0A~B\n)\n>\nEND\nEND\n", 13),
        // Things out of their place.
        ("(0L\n)\nEND\n", 7),
        ("<0N\nr0A~B\n>\nEND\n", 8),
        ("<0N\n(0L\n>\nEND\n", 9),
        ("<N\n>\nEND\n", 7),
        ("\nEND\n", 7),
        // Items that are none.
        (&list("x0A"), 9),
        (&list("n5A"), 9),
        (&list("n"), 9),
        (&list("r0A"), 9),
        (&list("n0A\tB"), 9),
        (&list("n0A\u{1}"), 9),
        // In UTF-8 it has a byte that is no letter of the character set.
        (&list("n0\u{81}"), 9),
    ] {
        let read = read(&sealed([0, 0], lines));
        assert_eq!(read, Err(ChecklistFault::Line(line)), "{lines:?}");
    }
    // As whoever opens the file in an editor counts them.
    let bytes = sealed([0, 0], &list("x0 here"));
    let lines = bytes.split(|byte| *byte == b'\n');
    let here = lines.into_iter().position(|line| line == b"x0 here\r");
    let line = here.unwrap() + 1;
    let told = read(&bytes).unwrap_err().message();
    assert!(told.ends_with(&std::format!(" {line}")), "{told}");
}

#[test]
fn what_has_nothing_in_it_is_left_out() {
    let lines = "<0A\n>\n<0B\n(0Bare\n)\n(0First\nn01\n)\n(0Second\nn02\n)\n>\nEND\n";
    for (first, list) in [([1, 2], 1), ([1, 1], 0), ([1, 0], 0), ([9, 9], 0)] {
        let read = read(&sealed(first, lines)).unwrap();
        assert_eq!(read.groups.len(), 1);
        assert_eq!(read.groups[0].name, "B");
        assert_eq!(read.first, ListAt { group: 0, list }, "{first:?}");
        assert!(read.list(read.first).is_some());
    }
    let none = read(&sealed([0, 0], "<0A\n>\nEND\n")).unwrap();
    assert_eq!(none.groups, []);
}

#[test]
fn there_is_an_end_to_what_a_file_may_hold() {
    let file = |groups: usize, lists: usize, items: usize| {
        let items = "n0A\n".repeat(items);
        let lists = std::format!("(0L\n{items})\n").repeat(lists);
        let groups = std::format!("<0G\n{lists}>\n").repeat(groups);
        read(&sealed([0, 0], &(groups + "END\n"))).map(|read| read.groups.len())
    };
    assert_eq!(file(255, 1, 1), Ok(255));
    assert_eq!(file(1, 255, 1), Ok(1));
    assert_eq!(file(1, 1, 500), Ok(1));
    for (groups, lists, items) in [(256, 1, 1), (1, 256, 1), (1, 1, 501)] {
        let read = file(groups, lists, items);
        assert_eq!(read, Err(ChecklistFault::TooLarge));
    }
    let long = |letters: usize| {
        let words = "x".repeat(letters);
        read(&sealed([0, 0], &std::format!("<0{words}\n>\nEND\n")))
    };
    assert!(long(998).is_ok());
    assert_eq!(long(999), Err(ChecklistFault::TooLarge));
    let endless = [OURS, &vec![0; LONGEST]].concat();
    assert_eq!(read(&endless), Err(ChecklistFault::TooLarge));
}

#[test]
fn what_no_file_can_hold_is_not_written() {
    let with = |item: CheckItem| {
        let groups = vec![group("N", "L", vec![item])];
        write(&Checklists {
            groups,
            ..Checklists::default()
        })
    };
    assert!(with(check(4, "A", Some("B ~ C"))).is_ok());
    for item in [
        check(5, "A", None),
        check(0, "A ~ B", Some("C")),
        check(0, "A\r\n)", None),
        words(Tone::Note, Placing::In(0), "Ω"),
    ] {
        let fault = Err(ChecklistFault::Line(9));
        assert_eq!(with(item.clone()), fault, "{item:?}");
    }
    let long = "x".repeat(LONGEST_LINE);
    assert_eq!(with(check(0, &long, None)), Err(ChecklistFault::TooLarge));
}

#[test]
fn the_lists_of_the_aircraft_can_be_put_on_a_card() {
    let lists = crate::aircraft::c172s("N642SP").checklists;
    assert_eq!(read(&write(&lists).unwrap()), Ok(lists));
}
