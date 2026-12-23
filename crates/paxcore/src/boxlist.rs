//! Lines of a mailbox's message lists: the expressions that recognise them, both when they
//! arrive and when the marked lines are turned into commands.
//!
//! DieBox and OpenBCM number the messages of each board, BPQMail and FBB all messages of the
//! mailbox.

use std::sync::OnceLock;

use regex_lite::Regex;

/// The expression for a line of a list. Groups: 1 the number in the list, 5 the board (CHECK,
/// DIR NEWS), 8 the number after the board (CHECK).
pub const BOX_LIST_EXPRESSION: &str = concat!(
    r"^ *([0-9]+)[^ ]? +([0-9A-Z]+[0-9][A-Z]+) +((> )([0-9A-Za-z_\-][0-9A-Za-z_\-]?[0-9A-Za-z_\-]?[0-9A-Za-z_\-]?[0-9A-Za-z_\-]?",
    r"[0-9A-Za-z_\-]?[0-9A-Za-z_\-]?[0-9A-Za-z_\-]?)((\.*)([0-9]+))? +)?",
    r"([0-9][0-9]\.[0-9][0-9](\.[0-9][0-9])? +)?([0-9][0-9]:[0-9][0-9] +)?([A-Z0-9]* +)?([0-9]* +)?([0-9]* +)?(.*)$",
);

/// What may stand before the first line of a further page: the prompt of the pause, which has
/// no CR ("<A>bort, <R Msg(s)>, <CR> = Continue..>", "... # ->").
const PAUSE: &str = r"^(?:<A>bort, .*\.\.>|ENTER = .*->)? *";

/// The rest of a line of BPQMail: number, day and month, type and status, size, to, "@" and the
/// mailbox (or blanks), from, title.
const BPQ_LINE: &str = concat!(
    r"([0-9]+) +[0-3][0-9]-(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) ",
    r"[PBT][NYF$HKD] +[0-9]+ +[^ ]",
);

/// The rest of a line of FBB: number, type and status with the marks for "local" and "binary",
/// size, to, "@" and the route (or blanks), from, month and day "/" time, title.
const FBB_LINE: &str = concat!(
    r"([0-9]+) +[A-Z][A-Z$][L ][D ] +[0-9]+ +[^ ]+ *(?:@[^ ]*)? +[^ ]+ +",
    r"[01][0-9][0-3][0-9]/[0-2][0-9][0-5][0-9](?:\s|$)",
);

/// What the number of a line of a list counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Numbering {
    /// The messages of a board (DieBox, OpenBCM): "R BOARD 12", "E BOARD 12".
    #[default]
    Board,
    /// All messages of the mailbox (BPQMail, FBB): "R 12 13", "K 12 13".
    Mailbox,
}

/// The groups of a line of a list used for box commands; empty if not matched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxListLine {
    pub numbering: Numbering,
    /// Group 1: the number at the start of the line.
    pub number: String,
    /// Group 5: the board, in lists that name it in each line.
    pub board: String,
    /// Group 8: the number after the board.
    pub board_number: String,
}

fn expression() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // "." matches line breaks too, "^" and "$" are the ends of the input
    RE.get_or_init(|| Regex::new(&format!("(?s){BOX_LIST_EXPRESSION}")).expect("BoxListExpression"))
}

/// The expression for the lines of the mailboxes that number all their messages.
fn mailbox_expression() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!("{PAUSE}(?:{BPQ_LINE}|{FBB_LINE})")).expect("lines of BPQMail and FBB")
    })
}

/// The line as a line of a mailbox list, if it is one; the input ends at the first NUL.
pub fn box_list_line(line: &str) -> Option<BoxListLine> {
    let line = line.split('\0').next().unwrap_or_default();
    if let Some(c) = mailbox_expression().captures(line) {
        let number = c.get(1).or(c.get(2)).map(|m| m.as_str().to_string()).unwrap_or_default();
        return Some(BoxListLine { numbering: Numbering::Mailbox, number, ..Default::default() });
    }
    let c = expression().captures(line)?;
    let group = |i: usize| c.get(i).map(|m| m.as_str().to_string()).unwrap_or_default();
    Some(BoxListLine {
        numbering: Numbering::Board,
        number: group(1),
        board: group(5),
        board_number: group(8),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_lines_name_the_board() {
        let l =
            box_list_line("   1 DL1ABC > TEST....12 14.03.24 12:34 DB0FFM  1234 Betreff").unwrap();
        assert_eq!(l.number, "1");
        assert_eq!(l.board, "TEST");
        assert_eq!(l.board_number, "12");
        // DIR NEWS: the board without a number of its own
        let l = box_list_line("7 DG1FAZ > ALL 01.02.24 Hallo").unwrap();
        assert_eq!(
            (l.number.as_str(), l.board.as_str(), l.board_number.as_str()),
            ("7", "ALL", "")
        );
    }

    #[test]
    fn list_lines_have_no_board() {
        let l = box_list_line("12 DL1ABC 14.03.24 12:00 DB0FFM 1234 Betreff").unwrap();
        assert_eq!(l.number, "12");
        assert_eq!(l.board, "");
        // a number glued to a mark ("12*")
        assert_eq!(box_list_line("12* DL1ABC 14.03.24 Betreff").unwrap().number, "12");
    }

    #[test]
    fn other_lines_are_not_lists() {
        assert!(box_list_line("Hallo Welt").is_none());
        assert!(box_list_line("DB0FFM> ").is_none());
        // the call needs a digit followed by letters
        assert!(box_list_line("12 ABCDEF Betreff").is_none());
        assert!(box_list_line("").is_none());
    }

    /// Lines built after the formats of the two programs.
    #[test]
    fn lines_of_bpqmail_and_fbb_have_the_number_of_the_mailbox() {
        for (line, number) in [
            ("12345  09-Dec PN     512 DL2XYZ @DB0ABC DL1ABC Test\r", "12345"),
            ("12340  08-Dec B$    1024 ALL    @WW     N1ABC  Bulletin 1 2 3\r", "12340"),
            ("7      01-Jan TY      12 DL2XYZ         DL1ABC \r", "7"),
            ("8      01-Jan PF      12 smtp:a@example.org DL1ABC Mail\r", "8"),
            ("12345  PNL    345 DL2XYZ        DL1ABC 1209/1234 Hallo\r", "12345"),
            ("12344  B$    1204 ALL   @EU     F6ABC  1209/1130 Test bulletin\r", "12344"),
            ("12343  BF D 12040 ALLES1@EUROPE F6ABC  1209/1130\r", "12343"),
            // the first line after a pause
            ("<A>bort, <R Msg(s)>, <CR> = Continue..>12 09-Dec PN 5 A B C\r", "12"),
            (
                "ENTER = continue, A = Abort, R/V # = Read message # -> 12     PY       5 A B 1209/1130 C\r",
                "12",
            ),
        ] {
            // as it arrives and as the console has it
            for line in [line, line.trim_end()] {
                let l = box_list_line(line).unwrap_or_else(|| panic!("{line}"));
                assert_eq!((l.numbering, l.number.as_str()), (Numbering::Mailbox, number));
                assert!(l.board.is_empty() && l.board_number.is_empty());
            }
        }
        for line in [
            "Msg#   TSLD  Size To    @Route  From   Date/Time Subject  [LC-choice: *]",
            "You have 3 new (unread) message(s).",
            "Message #12345 Killed",
            "12345 09-Dec hat er 512 Mark gezahlt",
            "On 12345 09-Dec PN 512 DL2XYZ DL1ABC",
            "12345 PN 512 DL2XYZ DL1ABC 12/09 Hallo",
            "Date/Time: 09-Dec 17:42Z",
        ] {
            assert!(box_list_line(line).is_none(), "{line}");
        }
        assert_eq!(box_list_line("12 DL1ABC 14.03.24 x").unwrap().numbering, Numbering::Board);
    }

    #[test]
    fn a_trailing_cr_is_part_of_the_rest() {
        let l = box_list_line("3 DL1ABC Betreff\r").unwrap();
        assert_eq!(l.number, "3");
    }
}
