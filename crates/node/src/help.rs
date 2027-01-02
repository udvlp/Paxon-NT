//! HELP: the list of the commands, and with a command what it does in detail. English, as all the
//! node says; no line longer than [`WIDTH`]. No line begins with `***` or tells of a station
//! connected: a terminal would take that for a message of the node.

use crate::commands::{Command, WORDS};
use crate::{LinkId, Node};

/// A line on the screen of a visitor at most.
#[cfg(test)]
const WIDTH: usize = 78;

/// The answer to HELP begins with it if the sysop has not written one.
const HEAD: &str = "Commands, the capitals are enough:\r";

/// The list of the commands for everybody, without LOGIN and those of the mailbox.
fn list() -> String {
    HEAD.to_string() + &airtext::help(&WORDS, |c| !matches!(c, Command::Mail | Command::Login))
}

/// ... with a port whose stations log in.
fn login() -> String {
    airtext::help(&WORDS, |c| c == Command::Login)
}

/// ... with a mailbox.
fn mail() -> String {
    airtext::help(&WORDS, |c| c == Command::Mail)
}

/// What HELP says besides to a sysop.
fn sysop_list() -> String {
    WORDS.iter().fold("Sysop:\r".to_string(), |s, w| s + w.sysop)
}

/// What a change over the air has in common with others.
const TRIAL: &str = "Over the air a change is on trial for 10 minutes, see HELP COMMIT.\r";

impl Command {
    /// What the command does, for everybody; for those of the sysop only what they do for him.
    fn detail(self) -> &'static str {
        match self {
            Command::Connect => {
                "\
C call                       the node chooses the way\r\
C port:call [digipeaters]    on this port, PARMS has the numbers\r\
C alias                      a node of NET/ROM by its alias\r\
C -ssid                      the callsign of this node with this SSID\r\
Without a port the node looks among the destinations of FlexNet, the nodes of\r\
NET/ROM and the stations heard, in this order. Any input during the setup ends\r\
it. When the other station disconnects you are back at this prompt.\r"
            }
            Command::Convers => {
                "\
CONVERS [channel]            channel 0 to 32767, without a number 0\r\
A conference with the users of this and other nodes. What you type goes to\r\
everybody on the channel, lines that begin with / are commands: /help lists\r\
them, /who shows who is there, /quit brings you back to this prompt.\r"
            }
            Command::Mail => {
                "\
MAILBOX                      the mailbox of this node\r\
Messages for a station or for everybody stay there until they are read. HELP\r\
lists its commands, QUIT brings you back to this prompt.\r"
            }
            Command::Destinations => {
                "\
DEST                         all destinations of FlexNet\r\
DEST pattern                 some of them: * any characters, ? one\r\
DEST [pattern] < call        those the neighbour call leads to\r\
DEST call                    the time to one and the way there\r\
DEST call *                  also the time over each neighbour\r\
DEST > call                  the way with the time of each hop\r\
Each has its callsign, the SSIDs from-to and the time in 1/10 s. The way comes\r\
a moment later, as the nodes on it complete it.\r"
            }
            Command::Nodes => {
                "\
NODES                        all nodes of NET/ROM, alias:call\r\
NODES pattern                some of them, with a * for any characters\r\
NODES * [pattern]            with neighbour, quality, hops and time in s\r\
NODES node                   one by its call or alias, the way there and back\r"
            }
            Command::Links => {
                "\
LINKS                        the links to other nodes, by port\r\
Dest  how many destinations or nodes the neighbour brings\r\
Cost  the time of the link in 1/10 s; NET/ROM without INP3: its quality\r\
RTT   the round trip in 1/10 s as measured here/by the neighbour\r\
Behind the call: a for a neighbour that was found, not entered; other signs\r\
say what is told of the neighbour, or to it.\r\
LINKS *                      how long each link is up and the last 16 round\r\
\x20                            trips in 1/10 s; NET/ROM has them with INP3 only\r"
            }
            Command::Find => {
                "\
FIND call [digipeaters]      without SSID any SSID of the call\r\
The node looks among its connections, in the convers, among the destinations,\r\
the nodes and its neighbours. Then it calls the station for up to 35 seconds;\r\
an empty line ends that. SETSEARCH shows on which ports.\r\
FIND call digipeaters calls it over these only, routed as by CONNECT.\r"
            }
            Command::SetSearch => {
                "\
SETSEARCH                    the ways on which FIND calls a station\r\
Each is a port with the digipeaters or nodes behind it; the way to the first\r\
of them is found as by CONNECT. If the sysop has set none, FIND calls on\r\
every port that users may connect on.\r"
            }
            Command::Heard => {
                "\
MHEARD                       the stations heard last, 25 at most\r\
MHEARD port                  on this port only\r\
MHEARD [port] pattern        some of them: * any characters, ? one\r\
Via is the digipeater the station was heard over. A pattern without SSID fits\r\
every SSID.\r"
            }
            Command::Users => {
                "\
USERS                        the stations that use this node\r\
Since is how long a station has been here, To where it is: at the prompt, in\r\
the convers or at another station with its port. (setup): not there yet.\r"
            }
            Command::Parms => {
                "\
PARMS                        the ports of this node\r\
Each with its number, name, type and links, and the frames and kBytes received\r\
and sent. The number is the one for C port:call and MHEARD. Instead of the\r\
links down stands for a port that does not work now.\r\
PARMS *                      how well the links of each port run\r\
TX I   I frames sent, Again: those of them that were repeated\r\
OK     the share of the frames sent that was not repeated\r\
RX I   I frames received, Again: others that had come before\r\
Lost   links that ended without an answer\r"
            }
            Command::Talk => {
                "\
TALK call text               a line for somebody at the prompt of this node or\r\
\x20                            in its convers, see USERS\r\
A call without SSID means every SSID. Who is connected onwards gets nothing.\r"
            }
            Command::Stat => {
                "\
STAT                         state of the node\r\
Version and uptime; the stations at the prompt and those passing through; the\r\
connects taken and turned away; how many stations, destinations and nodes of\r\
NET/ROM the node knows.\r"
            }
            Command::Info => {
                "\
INFO                         what the sysop tells about this node\r"
            }
            Command::News => {
                "\
AKTUELL                      the news of the sysop\r"
            }
            Command::Beacons => {
                "\
BEACONS                      the beacons this node sends\r\
Port (*: all), minutes from one to the next, destination and text.\r"
            }
            Command::MyCall => {
                "\
MYCALL                       the callsigns of this node, one for each SSID\r"
            }
            Command::Version => {
                "\
VERSION                      version, system, copyright and website\r"
            }
            Command::Help => {
                "\
HELP                         the commands\r\
HELP command                 more about one, which may be shortened\r"
            }
            Command::Quit => {
                "\
QUIT                         ends your connection to this node\r"
            }
            Command::Width => {
                "\
WIDTH [n]                    the columns of your screen, 0: no line is broken\r\
On a screen of less than 80 columns the answers are broken at blanks. It holds\r\
for the convers (/width there) and the lists of the mailbox as well, and for\r\
your next visits. SET shows both, the width and the character set.\r"
            }
            Command::Charset => {
                "\
CHARSET [name]               iso, ibm, utf8 or ascii: the characters you see\r\
For the lines others send you with TALK, and for the convers (/charset there).\r"
            }
            Command::Login => {
                "\
LOGIN                        login on a port that asks for it\r\
Before it a station has this prompt alone there: no connects, no convers, no\r\
mailbox, and nothing is repeated for it. The sysop registers the callsigns,\r\
each with a password. The node names five places in yours, counted from 1;\r\
answer as HELP SYSOP says. The login holds for your callsign with every SSID\r\
at the address you come from, until an hour without a sign of life.\r"
            }
            Command::Sysop => {
                "\
SYSOP                        login of the sysop\r\
The node names five places in the password, counted from 1. Answer with the\r\
characters there, in this order and without blanks; other text may stand\r\
before and behind them, 80 characters in all. A wrong answer only brings the\r\
prompt. After three of them the station has to wait for 60 minutes.\r"
            }
            Command::Kill => {
                "\
KILL number                  ends a connection, USERS has the numbers\r"
            }
            Command::Calibrate => {
                "\
CAL port [minutes]           a test signal to set the deviation by, 1 to 60\r\
\x20                            minutes, without a number 1\r\
CAL port 0                   ends it\r\
6PACK, SRP and PR430 calibrate by themselves, the soundmodem sends mark and\r\
space in turn. The port carries no traffic meanwhile: do not calibrate the one\r\
you came over for long.\r"
            }
            Command::Reset => {
                "\
RESET port call              sets up the link to a neighbour anew\r\
RESET port                   closes the port and opens it anew, for a TNC that\r\
\x20                            hangs or is down; one that works 20 seconds\r\
\x20                            later, and its links end, yours too\r"
            }
            Command::Attach => {
                "\
ATTACH                       the ports that came so, as they are typed here\r\
ATTACH ?                     the serial ports of the computer\r\
ATTACH port AXUDP host [Lport] [Dport] [name]\r\
ATTACH port AXIP host [name]\r\
ATTACH port IPKISS host [Lport] [Dport] [AXIP] [NOCRC|CRC] [name]\r\
ATTACH port 6PACK|SRP serial [baud] [Kn] [name]\r\
ATTACH port KISS serial [baud] [Kn] [SMACK|RMNC|NOCRC] [name]\r\
ATTACH port TNC7MULTI serial [baud] [Rrate] [name]\r\
ATTACH port PR430 serial [name]\r\
ATTACH port AATIS [AS296|AS607] [baud] [name]\r\
ATTACH port DIREWOLF|AGWPE host [Dport] [Kn] [name]\r\
Port is the number in PARMS, 0 to 99. If a port of this kind has it already,\r\
it gets what you type and keeps the rest, and the neighbours entered for the\r\
number stay. Host is the name or address of the other station or the TNC,\r\
serial a serial port: COM3, /dev/ttyUSB0.\r\
L  the own UDP port             D  the UDP or TCP port there\r\
K  which radio port of the TNC  R  the speed on the air\r\
AXIP   IPKISS straight over IP  NOCRC  no checksum\r\
A new port works at once, one that works starts anew 20 seconds later and its\r\
links end. MODE port shows whether it works.\r"
            }
            Command::Detach => {
                "\
DETACH port                  takes a port of ATTACH away\r\
It goes 20 seconds later and its links end, yours too. The neighbours entered\r\
for its number stay, for a port attached with it later; L - removes them.\r"
            }
            Command::Mode => {
                "\
MODE                         the ports with their letters, TX delay (TXD),\r\
\x20                            persistence (P), slot time and state\r\
MODE port                    one port\r\
MODE port letters            sets all letters anew, what is not named is off\r\
+  the node works on the port       m  it is DAMA master there\r\
-  it does not                      n  sends and takes NODES of NET/ROM\r\
a  FlexNet neighbours find          k  only nodes may connect, no users\r\
\x20  each other                       p  the program takes no connects there\r"
            }
            Command::Monitor => {
                "\
MONITOR                      frames of all ports, an empty line ends it\r\
MONITOR ports                of these ports only, as in MONITOR 1 3\r\
MONITOR [ports] pattern      from or to these calls: * any characters, ? one\r\
Any other line ends it too and is carried out. The frames of your own\r\
connection are not shown, nor those of other sysops who monitor.\r"
            }
            Command::Ping => {
                "\
PING [port:]call [digipeaters]\r\
\x20                            five TEST frames, which the station sends back\r\
Without a port the node chooses the way as by CONNECT. Each line has the time\r\
from the frame to its answer, with the wait for the channel; the last one the\r\
shortest, the mean and the longest. Not every station knows TEST: one that is\r\
silent may be reachable all the same. Any line ends it.\r"
            }
            Command::Set => {
                "\
SET                          the values\r\
SET ALIAS name               name in NET/ROM, 6 characters; none: no NET/ROM\r\
SET NODES minutes            from one NODES broadcast to the next, 0 = never\r\
SET HORIZON time             farther destinations are left out, 16 to 5000\r\
\x20                            in 1/10 s\r\
SET CONNECTS number          connects of one station at a time, 0 = any number\r\
SET TIMEOUT minutes          until idle visitors are disconnected, 0 = never;\r\
\x20                            kept at once\r"
            }
            Command::Read => {
                "\
READ letter                  shows a text or list\r\
The letters are those of WRITE, see HELP WRITE.\r"
            }
            Command::Write => {
                "\
WRITE letter                 a new text or list instead of the old one\r\
Type its lines, then /EX to keep it or /AB to leave the old one. Texts:\r\
c  greeting     i  INFO     a  AKTUELL     h  HELP, empty: the commands\r\
Lists, a line for each entry:\r\
b  beacons               minutes port destination [digipeaters] :text\r\
m  own commands          name [port:]call [digipeaters]\r\
s  ways of FIND          port [digipeaters]\r\
t  one transmitter       port port ... [baud]\r\
v  convers servers       [port:]call [digipeaters] or host[:port]\r\
x  blocked               [port:]pattern [connects allowed]\r\
Over the air t and x are on trial for 10 minutes, see HELP COMMIT.\r"
            }
            Command::Keep => {
                "\
COMMIT                       keeps what is on trial\r\
What could shut you out is on trial for 10 minutes if changed over the air.\r\
To keep it, disconnect, connect anew, log in with SYSOP and enter COMMIT.\r\
Else the node goes back to what was before, with ROLLBACK at once.\r"
            }
            Command::Pending => {
                "\
PENDING                      shows what is on trial, and how long\r\
Each change as it is typed, with the callsign of who has made it, and the time\r\
left until the node goes back. See HELP COMMIT.\r"
            }
            Command::Back => {
                "\
ROLLBACK                     takes back what is on trial\r\
All changes that are not kept yet go, without waiting for the 10 minutes. If\r\
ports have to start anew for it, they do so after 20 s. See HELP COMMIT.\r"
            }
        }
    }

    /// What the command does besides for a sysop.
    fn sysop_detail(self) -> Option<&'static str> {
        Some(match self {
            Command::MyCall => {
                "\
MY call [low [high]]         other calls: MY DB0ABC 0 9 for DB0ABC-0 to -9\r"
            }
            Command::Links => {
                "\
L port call [digipeaters] [kind] [number] [sign]\r\
\x20                            a neighbour, or other values for one there is\r\
L - [port] call              a neighbour less\r\
Kinds: FLEXNET (if none is named), NETROM and INP3 with the quality as number,\r\
LOCAL for a station without a protocol, with its highest SSID as number.\r\
Signs, not for NET/ROM:\r\
-  the neighbour is not told to others   +  its cost is 2000 higher\r\
!  what is behind it is not              =  as !, and it is told nothing\r\
>  neither is                            <  it is told nothing\r\
)  as >, and users do not see it         $  LOCAL\r\
#  LOCAL, and users do not see it        @  LOCAL, tested by a connect\r"
            }
            Command::Parms => {
                "\
P N number port              another number for a port, 0 to 99\r\
P T txdelay port             TX delay in 10 ms, 0 to 255\r\
P P persistence port         0 to 255, 63 sends in every fourth free slot\r\
P W slottime port            in 10 ms, 0 to 255\r\
\x20                            TNCs and soundmodems take these three at once;\r\
\x20                            AATiS and IPKISS start anew 20 seconds later.\r\
P I minutes                  as SET TIMEOUT\r"
            }
            Command::Users => "No is the number for KILL.\r",
            Command::Talk => {
                "\
TALK * text                  to everybody at the prompt or in the convers\r"
            }
            Command::Stat => {
                "\
STAT R                       the counters of STAT and PARMS begin anew\r"
            }
            Command::SetSearch => "WRITE S changes them.\r",
            Command::Beacons => "WRITE B changes them.\r",
            Command::Info => "WRITE I changes it.\r",
            Command::News => "WRITE A changes it.\r",
            _ => return None,
        })
    }

    /// Whether the command changes what is on trial first.
    fn is_tried(self) -> bool {
        use Command::{Attach, Detach, Links, Mode, MyCall, Parms, Set};
        matches!(self, MyCall | Links | Parms | Mode | Set | Attach | Detach)
    }
}

/// The text with the letters that are enough for each command in capitals.
fn capitals(help: &str) -> String {
    airtext::capitals(help, |word| {
        let written = word.bytes().all(|b| b.is_ascii_uppercase());
        let command = Command::find(word).filter(|_| written)?;
        (1..=word.len()).find(|n| Command::find(&word[..*n]) == Some(command))
    })
}

impl Node {
    /// `HELP [command]`
    pub(crate) fn help(&mut self, link: LinkId, args: &[&str]) {
        if let Some(word) = args.first() {
            let text = self.help_for(word, self.is_sysop(link));
            return self.say(link, &text);
        }
        match self.config.help.clone() {
            // the commands, and a sysop's own
            text if text.is_empty() => {
                let own = self.config.commands.iter();
                let own = own.map(|c| format!("{:<28} connect to {}\r", c.name, c.station));
                let own: String = own.collect();
                self.say(link, &capitals(&list()));
                if self.config.ports.iter().any(|p| p.login.is_some()) {
                    self.say(link, &capitals(&login()));
                }
                if self.has_mailbox() {
                    self.say(link, &capitals(&mail()));
                }
                self.say(link, &own);
            }
            text => self.text(link, &text),
        }
        if self.is_sysop(link) {
            self.say(link, "\r");
            self.say(link, &capitals(&sysop_list()));
        }
    }

    /// More about the command `word` stands for at the prompt, the sysop's own ones as well.
    fn help_for(&self, word: &str, sysop: bool) -> String {
        let command = self.find_command(word);
        if let Some(own) = self.config.command(word, command.is_none()) {
            return format!("{:<28} connect to {}\r", own.name, own.station);
        }
        let Some(command) = command else {
            return airtext::unknown(&word.to_ascii_uppercase(), "H");
        };
        if command.is_locked() && !sysop {
            return "*** sysop only\r".into();
        }
        let mut s = self.names(command) + &airtext::page(&capitals(command.detail()));
        if let Some(more) = command.sysop_detail().filter(|_| sysop) {
            s.push_str("\rSysop:\r");
            s.push_str(&capitals(more));
        }
        if command.is_tried() && sysop {
            s.push_str(TRIAL);
        }
        s
    }

    /// The words for a command and the shortest one: "MONITOR or TRACE, short MO".
    fn names(&self, command: Command) -> String {
        let words = || WORDS.iter().filter(|w| w.command == command).map(|w| w.word);
        let stands =
            |w: &&str| Command::find(w) == Some(command) && self.config.command(w, false).is_none();
        let short = words().flat_map(|w| (1..w.len()).map(move |n| &w[..n])).filter(stands);
        let short = short.min_by_key(|w| w.len()).map(|w| format!(", short {w}"));
        format!("{}{}\r", words().collect::<Vec<_>>().join(" or "), short.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_fits_a_terminal() {
        let commands = || WORDS.iter().map(|w| w.command);
        let texts = commands().map(Command::detail);
        let texts = texts.chain(commands().filter_map(Command::sysop_detail));
        let texts = texts.chain([TRIAL]).map(str::to_string);
        for text in texts.chain([list(), login(), mail(), sysop_list()]) {
            assert!(text.ends_with('\r') && !text.contains("\r\r"), "{text}");
            for line in text.split_terminator('\r') {
                assert!(line.len() <= WIDTH, "{} characters: {line}", line.len());
                assert!(line.bytes().all(|b| matches!(b, b' '..=b'~')), "{line}");
                assert!(!line.starts_with("***") && !line.ends_with("=>"), "{line}");
                assert!(!line.contains("connected to "), "{line}");
            }
        }
    }

    /// Every command stands in the list, that of the sysop included: a line begins with it, or
    /// it follows a comma.
    #[test]
    fn the_list_has_every_command() {
        let all = [list(), login(), mail(), sysop_list()].concat();
        let words = all.split('\r').flat_map(|line| {
            let syntax = line.split("  ").next().unwrap_or_default();
            let behind = syntax.split(", ").skip(1);
            let first = syntax.split(' ').next().into_iter();
            first.chain(behind.filter_map(|part| part.split(' ').next())).collect::<Vec<_>>()
        });
        let listed: Vec<Command> = words.filter_map(Command::find).collect();
        for w in WORDS {
            assert!(listed.contains(&w.command), "{}", w.word);
        }
    }

    /// The capitals of the list are what is enough: typed alone they mean the command.
    #[test]
    fn the_capitals_are_enough() {
        let list = capitals(&[list(), login(), mail(), sysop_list()].concat());
        assert!(list.contains("\rMHeard [port] [pattern]  ") && list.contains("\rSETSearch  "));
        for line in list.split('\r').filter(|l| l.contains("  ") && !l.starts_with(' ')) {
            let word = line.split(' ').next().unwrap();
            let short: String = word.chars().take_while(char::is_ascii_uppercase).collect();
            assert_eq!(Command::find(&short), Command::find(word), "{line}");
        }
    }

    /// The blanks a line begins with stay (a string continued with `\` loses them).
    #[test]
    fn lines_that_go_on_are_set_in() {
        let indent = format!("\r{}", " ".repeat(29));
        let set_in = |text: &str| text.contains(&indent);
        assert!(set_in(Command::Set.detail()) && set_in(&sysop_list()));
        assert!(Command::Mode.detail().contains("\r   each other"));
    }

    /// What the texts name is there: the letters of WRITE and MODE, the values of SET.
    #[test]
    fn the_texts_name_what_there_is() {
        for (name, _) in crate::remote::Item::ALL {
            assert!(Command::Set.detail().contains(&format!("SET {name} ")), "{name}");
        }
        for letter in "abchimstvx".chars() {
            let text = Command::Write.detail();
            assert!(text.contains(&format!("{letter}  ")), "{letter}");
        }
    }
}
