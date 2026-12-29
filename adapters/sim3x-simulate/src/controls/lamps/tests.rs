use super::super::{LINES, mode};
use super::*;

/// A lamp shows what the key beside it selects.
#[test]
fn each_lamp_has_the_name_of_the_key_that_selects_what_it_shows() {
    for beside in MODE_LAMPS {
        let of_key = LAMPS.iter().filter(|(key, ..)| *key == beside);
        let parts: Vec<Part> = of_key.map(|(_, part, _)| *part).collect();
        let [part] = parts[..] else {
            panic!("{beside:?}: {parts:?}");
        };
        let is_it = |line: &&super::super::Line| line.1 == Control::Key(part);
        let line = LINES.iter().find(is_it).unwrap();
        // The key of the yaw damper is there without anything to work.
        let expected = mode(beside).filter(|_| beside != AfcsKey::YawDamper);
        assert_eq!(line.4, expected, "{beside:?}");
    }
}
