use std::io::{self, Cursor, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use browser_launcher_core::layout::{Count, Item, Move};

use crate::ask::{Terminal, answer, asked, question};

#[derive(Clone, Default)]
struct Screen(Arc<Mutex<Vec<u8>>>);

impl Write for Screen {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn typed(text: &str) -> (Terminal, Screen) {
    let screen = Screen::default();
    let terminal = Terminal {
        input: Box::new(Cursor::new(text.as_bytes().to_vec())),
        output: Box::new(screen.clone()),
    };
    (terminal, screen)
}

fn shown(screen: &Screen) -> String {
    String::from_utf8(screen.0.lock().unwrap().clone()).unwrap()
}

#[test]
fn the_question_names_the_move_and_each_kind_kept_with_what_is_carried_and_lost() {
    let moving = Move {
        from: PathBuf::from("/srv/heron-data"),
        to: PathBuf::from("/srv/heron-moved"),
        profiles: Vec::new(),
    };
    let counts = [
        Count {
            item: Item::Pin,
            stored: 1,
            carried: 1,
        },
        Count {
            item: Item::Rule,
            stored: 3,
            carried: 0,
        },
        Count {
            item: Item::Use,
            stored: 2,
            carried: 2,
        },
    ];

    assert_eq!(
        question("added.4", &moving, &counts),
        "The data folder of added.4 changes from /srv/heron-data to /srv/heron-moved. The launcher keeps, for this browser's profiles:\n\
         \x20 1 pin, 1 with the same profile in the new folder\n\
         \x20 3 site rules, 0 with the same profile in the new folder\n\
         \x20 2 counts of uses, 2 with the same profile in the new folder\n\
         3 of these 6 can be carried over to the new folder; the other 3 are lost either way.\n\
         Carry them over? Yes carries them over; no drops them all. [yes/no] "
    );
}

#[test]
fn yes_and_no_are_read_in_any_case_whole_or_by_their_first_letter() {
    assert_eq!(
        ["yes", "Y", " YES \n", "no", "n\r\n", "maybe", "", "yesno"].map(answer),
        [
            Some(true),
            Some(true),
            Some(true),
            Some(false),
            Some(false),
            None,
            None,
            None
        ]
    );
}

#[test]
fn an_answer_that_is_not_understood_is_asked_for_again_until_one_is() {
    let (mut terminal, screen) = typed("later\n\nno\n");

    let answered = asked(&mut terminal, "Carry them over? ").unwrap();

    assert_eq!(
        (answered, shown(&screen)),
        (
            Some(false),
            "Carry them over? Answer yes or no. [yes/no] Answer yes or no. [yes/no] ".to_owned()
        )
    );
}

#[test]
fn the_end_of_input_gives_no_answer() {
    let (mut terminal, screen) = typed("perhaps\n");

    let answered = asked(&mut terminal, "Carry them over? ").unwrap();

    assert_eq!(
        (answered, shown(&screen)),
        (
            None,
            "Carry them over? Answer yes or no. [yes/no] \n".to_owned()
        )
    );
}
