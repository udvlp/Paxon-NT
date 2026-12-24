//! The messages between two FlexNet nodes: each is one I frame with PID 0xCE, a digit for the
//! type, then text, mostly with a CR at the end. Read generously, written as PC/FlexNet does.

use ax25::Callsign;

/// Records of one frame, with everything around them.
pub(super) const MAX_RECORDS: usize = 200;
/// The hop counter of a query before it is sent.
pub(super) const FIRST_HOP: u8 = 0x20;
/// Queries and answers with more hops have gone round in circles.
pub(super) const LAST_HOP: u8 = 0x50;
/// The longest query sent on.
pub(super) const MAX_QUERY: usize = 240;

/// The length of a poll, that of a large frame.
const POLL: usize = 201;
/// Header compression in the flags of the init.
const COMPRESSION: u8 = 0x01;
/// Added to the first digit of the number: the answer is to name costs.
const COSTS: u8 = 0x40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Message {
    /// Type 0: the exchange starts (again). The node answers for the SSIDs of its call up to
    /// `high`.
    Init { high: u8, compression: bool },
    /// Type 1, the answer to a poll: the round trip time its sender measures (100 ms).
    Time(u32),
    /// Type 2.
    Poll,
    /// Type 3.
    Routes(Vec<Item>),
    /// Type 4: the sender wants no destination of this cost or a higher one. `lost`: its table
    /// was full, everything is to be told again.
    Limit { cost: u32, lost: bool },
    /// Types 6 and 7.
    Query(Query),
}

/// What a message of type 3 is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Record(Record),
    /// `+`: asks for the right to send records.
    Ask,
    /// `-`: hands it over.
    Give,
    /// `;`: no new destinations for now, `:`: again.
    Choke(bool),
}

/// A destination: a call with SSIDs from its own up to `high`; cost 0: not reached any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Record {
    pub call: Callsign,
    pub high: u8,
    pub cost: u32,
}

impl Record {
    /// Its length in a message.
    pub fn len(&self) -> usize {
        10 + self.cost.checked_ilog10().unwrap_or(0) as usize
    }
}

/// The search for the way to a station, and its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Query {
    /// Type 7.
    pub answer: bool,
    pub hop: u8,
    /// Of the asking node, up to 5 digits.
    pub number: u32,
    pub costs: bool,
    /// The asking node, the nodes so far, the station wanted; costs in brackets between them.
    pub chain: Vec<String>,
}

impl Message {
    /// None: it is none, or of an unknown type.
    pub fn read(data: &[u8]) -> Option<Message> {
        let (kind, rest) = data.split_first()?;
        Some(match kind {
            b'0' => Message::Init {
                high: ssid(*rest.first()?)?,
                // (X)NET sends one character less: its CR in this place says nothing
                compression: rest.get(3).is_some_and(|f| *f >= 0x20 && f & COMPRESSION != 0),
            },
            b'1' => {
                let (time, rest) = number(rest)?;
                matches!(rest.first(), None | Some(b'\r' | b' ')).then_some(Message::Time(time))?
            }
            b'2' => Message::Poll,
            b'3' => Message::Routes(items(rest)),
            b'4' => {
                let (cost, rest) = number(rest)?;
                Message::Limit { cost, lost: rest.first() == Some(&b'!') }
            }
            b'6' | b'7' => Message::Query(query(*kind == b'7', rest)?),
            _ => return None,
        })
    }

    pub fn write(&self) -> Vec<u8> {
        let mut out = match self {
            Message::Init { high, compression } => {
                let flags = 0x20 + if *compression { COMPRESSION } else { 0 };
                vec![b'0', b'0' + high, b' ', b' ', flags]
            }
            Message::Time(t) => format!("1{t}").into_bytes(),
            Message::Poll => {
                let mut out = vec![b' '; POLL - 1];
                out[0] = b'2';
                out
            }
            Message::Routes(items) => {
                let mut out = vec![b'3'];
                for i in items {
                    match i {
                        Item::Record(r) => {
                            let ssid = |s: u8| char::from(b'0' + s);
                            let (low, high) = (ssid(r.call.ssid()), ssid(r.high));
                            let record = format!("{:<6}{low}{high}{} ", r.call.call(), r.cost);
                            out.extend_from_slice(record.as_bytes());
                        }
                        Item::Ask => out.push(b'+'),
                        Item::Give => out.push(b'-'),
                        Item::Choke(on) => out.push(if *on { b';' } else { b':' }),
                    }
                }
                out
            }
            Message::Limit { cost, lost } => {
                format!("4{cost}{}", if *lost { '!' } else { ' ' }).into_bytes()
            }
            Message::Query(q) => {
                let mut out = vec![if q.answer { b'7' } else { b'6' }, q.hop];
                out.extend_from_slice(format!("{:>5}", q.number).as_bytes());
                if q.costs {
                    out[2] |= COSTS;
                }
                out.extend_from_slice(q.chain.join(" ").as_bytes());
                // without a CR
                return out;
            }
        };
        out.push(b'\r');
        out
    }
}

/// The callsign of a word of a chain, None for a cost.
pub(super) fn call_of(word: &str) -> Option<Callsign> {
    Callsign::parse(word.split('(').next()?)
}

fn ssid(c: u8) -> Option<u8> {
    c.checked_sub(b'0').filter(|s| *s <= 15)
}

/// The number at the start, and what follows it.
fn number(s: &[u8]) -> Option<(u32, &[u8])> {
    let digits = s.iter().take_while(|b| b.is_ascii_digit()).count();
    let (digits, rest) = s.split_at(digits);
    let add = |n: u32, d: &u8| n.saturating_mul(10).saturating_add(u32::from(d - b'0'));
    (!digits.is_empty()).then(|| (digits.iter().fold(0, add), rest))
}

/// Up to the end or to something that is no record.
fn items(mut s: &[u8]) -> Vec<Item> {
    let mut items = Vec::new();
    while let Some((c, rest)) = s.split_first() {
        let control = match c {
            b'+' => Item::Ask,
            b'-' => Item::Give,
            b':' => Item::Choke(false),
            b';' => Item::Choke(true),
            _ => {
                let Some((head, rest)) = s.split_at_checked(8) else { break };
                let Some((cost, rest)) = number(rest) else { break };
                items.extend(record(head, cost).map(Item::Record));
                s = rest.strip_prefix(b" ").unwrap_or(rest);
                continue;
            }
        };
        items.push(control);
        s = rest;
    }
    items
}

fn record(head: &[u8], cost: u32) -> Option<Record> {
    let (low, high) = (ssid(head[6])?, ssid(head[7])?);
    let call = std::str::from_utf8(&head[..6]).ok()?.trim_end_matches(' ');
    let valid = low <= high && !call.contains('-');
    let call = Callsign::parse(&format!("{call}-{low}")).filter(|_| valid)?;
    Some(Record { call, high, cost })
}

fn query(answer: bool, s: &[u8]) -> Option<Query> {
    let (&hop, s) = s.split_first()?;
    let (digits, chain) = s.split_at_checked(5)?;
    let costs = digits[0] & COSTS != 0;
    let mut digits = digits.to_vec();
    digits[0] &= !COSTS;
    let (number, rest) = number(digits.trim_ascii())?;
    let chain = std::str::from_utf8(chain).ok()?;
    let words = chain.split([' ', '\r']).filter(|w| !w.is_empty());
    let chain: Vec<String> = words.map(String::from).collect();
    let valid = rest.is_empty()
        && hop >= FIRST_HOP
        && chain.len() >= 2
        && chain.iter().all(|w| w.bytes().all(|b| b.is_ascii_graphic()));
    valid.then_some(Query { answer, hop, number, costs, chain })
}
