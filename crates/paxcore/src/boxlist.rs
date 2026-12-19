//! Lines of a mailbox's message lists: the expression that recognises them, both when they
//! arrive and when the marked lines are turned into commands.

use std::sync::OnceLock;

use regex_lite::Regex;

/// The expression for a line of a list. Groups: 1 the number in the list, 5 the board (CHECK,
/// DIR NEWS), 8 the number after the board (CHECK).
pub const BOX_LIST_EXPRESSION: &str = concat!(
    r"^ *([0-9]+)[^ ]? +([0-9A-Z]+[0-9][A-Z]+) +((> )([0-9A-Za-z_\-][0-9A-Za-z_\-]?[0-9A-Za-z_\-]?[0-9A-Za-z_\-]?[0-9A-Za-z_\-]?",
    r"[0-9A-Za-z_\-]?[0-9A-Za-z_\-]?[0-9A-Za-z_\-]?)((\.*)([0-9]+))? +)?",
    r"([0-9][0-9]\.[0-9][0-9](\.[0-9][0-9])? +)?([0-9][0-9]:[0-9][0-9] +)?([A-Z0-9]* +)?([0-9]* +)?([0-9]* +)?(.*)$",
);

/// The groups of a line of a list used for box commands; empty if not matched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxListLine {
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

/// The line as a line of a mailbox list, if it is one; the input ends at the first NUL.
pub fn box_list_line(line: &str) -> Option<BoxListLine> {
    let line = line.split('\0').next().unwrap_or_default();
    let c = expression().captures(line)?;
    let group = |i: usize| c.get(i).map(|m| m.as_str().to_string()).unwrap_or_default();
    Some(BoxListLine { number: group(1), board: group(5), board_number: group(8) })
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

    #[test]
    fn a_trailing_cr_is_part_of_the_rest() {
        let l = box_list_line("3 DL1ABC Betreff\r").unwrap();
        assert_eq!(l.number, "3");
    }
}
