//! HELP, English as all the mailbox says. No line is longer than [`WIDTH`], none begins with `***`.

use crate::commands::Command;

/// A line on the screen of a visitor at most.
#[cfg(test)]
pub(crate) const WIDTH: usize = 78;

pub(crate) const LIST: &str = "\
The capitals of a command are enough, several stand in a line: R ALL 3;L\r\
CHECK [range] [< text]       what is new\r\
LIST [board] [range]         the messages of a board, also with < text\r\
READ [board] [range]         read them\r\
SEND call|board [title]      write one\r\
REPLY [board number]         answer the one read last, or this one\r\
ERASE [board] [range]        erase what is from or to you\r\
UNERASE                      bring back what you have erased\r\
DIR [INFO|ALL]               the boards\r\
NAME [name]                  your name\r\
TRANSFER board number > board  move a message\r\
USERS [call|*]               who is here; *: at the whole node\r\
MSG call text                a line to somebody who is here now\r\
INFO                         about this mailbox\r\
VERSION                      the version of the node\r\
WIDTH [n], CHARSET [name]    your screen, for the convers as well\r\
CONVERS [channel]            leave for the convers of the node\r\
QUIT                         leave, all is seen\r\
BYE                          leave, what is new stays new\r\
HELP command                 more about a command\r\
SYSOP                        for the sysop: KILL, SETLIFETIME\r\
A range is 7, 3-9, 20- or -5. An empty line ends a long output.\r";

/// The answer to HELP with what follows it.
pub(crate) fn text(args: &str) -> String {
    let word = args.split_whitespace().next().unwrap_or_default();
    if word.is_empty() {
        return capitals(LIST);
    }
    match Command::find(word) {
        Some(c) => airtext::page(&capitals(c.detail())),
        None => airtext::unknown(&word.to_ascii_uppercase(), "H"),
    }
}

/// The letters of `word` that are enough for its command.
pub(crate) fn enough(word: &str) -> Option<usize> {
    let command = Command::find(word)?;
    (1..=word.len()).find(|n| Command::find(&word[..*n]) == Some(command))
}

/// The text with the letters that are enough for each command in capitals.
fn capitals(help: &str) -> String {
    let written = |word: &str| word.bytes().all(|b| b.is_ascii_uppercase());
    airtext::capitals(help, |word| enough(word).filter(|_| written(word)))
}

impl Command {
    pub(crate) fn detail(self) -> &'static str {
        match self {
            Command::Check => {
                "\
CHECK                        new since your last QUIT, else the last one\r\
CHECK 10                     the last 10 messages\r\
CHECK 2-, -5, 3-7            counted from the newest, which is 1\r\
CHECK [range] < text         those with the text in sender, board or title\r\
50 lines at most. The board and the number behind > are those for READ.\r"
            }
            Command::List => {
                "\
LIST                         the messages to you, or of the current board\r\
LIST board [range]           those of a board: L ALL, L ALL 20-\r\
LIST call                    those to a station, as far as they are from you\r\
LIST [board] [range] < text  those with the text in sender or title\r\
LIST [board] [range] + < text  those with it in the message itself\r\
The board becomes the current one and stands in the prompt.\r"
            }
            Command::Read => {
                "\
READ [board] [range]         R ALL 12, on the current board R 3-5\r\
READ                         all messages to you, or of the current board\r\
READ [board] number +        with all that is known of the message\r\
READ [board] number &2000    from byte 2000 on\r\
A file (AutoBIN) follows once your program answers #OK#.\r\
An empty line ends it.\r"
            }
            Command::Send => {
                "\
SEND call [title]            a message to a station\r\
SEND board [title]           one for everybody\r\
SEND board #days [title]     it lives so many days at most\r\
The text ends with Ctrl-Z or a line with ***END alone. It is stored once you\r\
are told so. Others do not see a message to a callsign in the mailbox, but\r\
everybody can read it on the air.\r\
Instead of a text a file can come with AutoBIN.\r"
            }
            Command::Reply => {
                "\
REPLY                        answers the sender of the message read last\r\
REPLY board number           ... of this one: REP ALL 12\r\
The answer goes to the callsign, not to the board.\r"
            }
            Command::Erase => {
                "\
ERASE                        all to you, or yours on the current board\r\
ERASE board [range]          those of a board that are from you: E ALL 12\r\
The numbers of the others stay. UNERASE brings them back.\r"
            }
            Command::Unerase => {
                "\
UNERASE                      brings back all that you have erased\r"
            }
            Command::Dir => {
                "\
DIR                          the boards and how long a message lives there\r\
DIR INFO                     what they are for\r\
DIR ALL                      how many messages they have\r"
            }
            Command::Name => {
                "\
NAME                         your name here\r\
NAME name                    sets it\r"
            }
            Command::Users => {
                "\
USERS                        who is in the mailbox\r\
USERS call                   when a station was here last\r\
USERS *                      who is connected to the node, as at its prompt\r"
            }
            Command::Info => {
                "\
INFO                         about this mailbox\r"
            }
            Command::Transfer => {
                "\
TRANSFER board number > board   moves a message: T ALL 12 > SALE\r\
TRANSFER board number > call    ... to a station\r\
Those from or to you. A personal message never goes to a board.\r"
            }
            Command::Msg => {
                "\
MSG call text                a line to a station that is in the mailbox or at\r\
\x20                            the prompt of the node now\r"
            }
            Command::Sysop => {
                "\
SYSOP                        the sysop logs in, with the password of the node\r"
            }
            Command::Lifetime => {
                "\
SETLIFETIME [board] range #days   messages live so long, #0 for ever (sysop)\r"
            }
            Command::Kill => {
                "\
KILL call                    a station goes with all messages from and to it\r\
\x20                            (sysop)\r"
            }
            Command::Quit => {
                "\
QUIT                         leaves the mailbox; what was there is not new\r\
\x20                            any more when you come again\r"
            }
            Command::Bye => {
                "\
BYE                          leaves the mailbox; what is new stays new\r"
            }
            Command::Help => {
                "\
HELP                         the commands\r\
HELP command                 more about one\r"
            }
            Command::Width => {
                "\
WIDTH [n]                    the columns of your screen, 0: no line is cut\r\
The lists are cut to it. It holds for the prompt of the node and for its\r\
convers as well (/width there), and for your next visits.\r"
            }
            Command::Charset => {
                "\
CHARSET [name]               iso, ibm, utf8 or ascii: the characters you see\r\
For the lines others send you with MSG or TALK, and for the convers. Messages\r\
are kept and shown as they were written.\r"
            }
            Command::Version => {
                "\
VERSION                      what the node says of itself\r"
            }
            Command::Convers => {
                "\
CONVERS [channel]            leaves the mailbox as QUIT does and enters the\r\
\x20                            convers of the node\r"
            }
            Command::Elsewhere => {
                "\
This is a local mailbox: messages stay here and are not forwarded.\r"
            }
        }
    }
}
