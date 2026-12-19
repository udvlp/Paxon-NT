//! The kinds of stored texts.

/// A stored text: the greeting, the end (`//quit`), the answers to `//info` and `//news` and
/// the ten text keys. The number (`id`) is the one of the earlier Paxon (`Texts\NN`) and of
/// the station database (stream `X` + two digits).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TextKind {
    Greeting,
    End,
    Info,
    News,
    /// The text keys 1 to 9, then 0.
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    Key6,
    Key7,
    Key8,
    Key9,
    Key0,
}

impl TextKind {
    /// All kinds in the order of their numbers.
    pub const ALL: [TextKind; 14] = [
        TextKind::Greeting,
        TextKind::End,
        TextKind::Info,
        TextKind::News,
        TextKind::Key1,
        TextKind::Key2,
        TextKind::Key3,
        TextKind::Key4,
        TextKind::Key5,
        TextKind::Key6,
        TextKind::Key7,
        TextKind::Key8,
        TextKind::Key9,
        TextKind::Key0,
    ];

    /// The number of the kind: 0 greeting, 1 end, 2 info, 3 news, 4 to 13 the text keys 1 to
    /// 9 and 0.
    pub fn id(self) -> u8 {
        self as u8
    }

    pub fn from_id(id: u8) -> Option<TextKind> {
        Self::ALL.get(usize::from(id)).copied()
    }

    /// The text key (1 to 9, 0) of a text block; none for the other kinds.
    pub fn key(self) -> Option<u8> {
        let id = self.id();
        (id >= 4).then(|| (id - 3) % 10)
    }
}
