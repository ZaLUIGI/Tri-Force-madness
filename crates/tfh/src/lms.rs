//! the game's message files: MSBT (the text, a message per label) and MSBF (the flow a talk follows thru them)
//! both are a header and sections, each section padded to 16 bytes, little endian only
//! only what adding choices to a talk needs is read: messages, labels, and the flow's nodes and branches

/// a file's header (its first 0x20 bytes) and its sections, as magic and body
struct Sections {
    header: Vec<u8>,
    list: Vec<([u8; 4], Vec<u8>)>,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

impl Sections {
    fn read(bytes: &[u8], magic: &[u8; 8]) -> Option<Sections> {
        if bytes.get(..8)? != magic || bytes.get(8..10)? != [0xFF, 0xFE] {
            return None;
        }
        let count = u16_at(bytes, 0x0E)?;
        let mut list = Vec::new();
        let mut at = 0x20;
        for _ in 0..count {
            let name: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
            let size = u32_at(bytes, at + 4)? as usize;
            list.push((name, bytes.get(at + 0x10..at + 0x10 + size)?.to_vec()));
            at = (at + 0x10 + size).next_multiple_of(16);
        }
        Some(Sections { header: bytes.get(..0x20)?.to_vec(), list })
    }

    fn get(&self, name: &[u8; 4]) -> Option<&[u8]> {
        self.list.iter().find(|(magic, _)| magic == name).map(|(_, body)| body.as_slice())
    }

    fn set(&mut self, name: &[u8; 4], body: Vec<u8>) {
        if let Some(entry) = self.list.iter_mut().find(|(magic, _)| magic == name) {
            entry.1 = body;
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = self.header.clone();
        for (name, body) in &self.list {
            out.extend_from_slice(name);
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&[0; 8]);
            out.extend_from_slice(body);
            out.resize(out.len().next_multiple_of(16), 0xAB);
        }
        let size = out.len() as u32;
        out[0x12..0x16].copy_from_slice(&size.to_le_bytes());
        out
    }
}

/// the slot a label is kept in
fn slot(label: &str, slots: u32) -> u32 {
    label.bytes().fold(0u32, |hash, byte| hash.wrapping_mul(0x492).wrapping_add(byte as u32)) % slots
}

/// a label table (LBL1, FEN1): how many slots, and each label w/ the number it stands for
fn read_labels(body: &[u8]) -> Option<(u32, Vec<(String, u32)>)> {
    let slots = u32_at(body, 0)?;
    let mut labels = Vec::new();
    for index in 0..slots as usize {
        let (count, mut at) = (u32_at(body, 4 + index * 8)?, u32_at(body, 8 + index * 8)? as usize);
        for _ in 0..count {
            let length = *body.get(at)? as usize;
            let name = String::from_utf8(body.get(at + 1..at + 1 + length)?.to_vec()).ok()?;
            labels.push((name, u32_at(body, at + 1 + length)?));
            at += 1 + length + 4;
        }
    }
    Some((slots, labels))
}

fn write_labels(slots: u32, labels: &[(String, u32)]) -> Vec<u8> {
    let mut table = vec![0u8; 4 + slots as usize * 8];
    table[..4].copy_from_slice(&slots.to_le_bytes());
    for index in 0..slots {
        let start = table.len() as u32;
        let mine: Vec<&(String, u32)> = labels.iter().filter(|(name, _)| slot(name, slots) == index).collect();
        for (name, number) in &mine {
            table.push(name.len() as u8);
            table.extend_from_slice(name.as_bytes());
            table.extend_from_slice(&number.to_le_bytes());
        }
        let at = 4 + index as usize * 8;
        table[at..at + 4].copy_from_slice(&(mine.len() as u32).to_le_bytes());
        table[at + 4..at + 8].copy_from_slice(&start.to_le_bytes());
    }
    table
}

/// a text file: messages in order, each w/ a label
pub struct Msbt {
    sections: Sections,
    slots: u32,
    labels: Vec<(String, u32)>,
    texts: Vec<Vec<u8>>,
}

impl Msbt {
    /// none for a file this can't safely add messages to (another layout, sections it doesn't know)
    pub fn read(bytes: &[u8]) -> Option<Msbt> {
        let sections = Sections::read(bytes, b"MsgStdBn")?;
        if sections.list.iter().any(|(name, _)| !matches!(name, b"LBL1" | b"ATR1" | b"TXT2")) {
            return None;
        }
        // attributes would need an entry per message added, these files have none
        if sections.get(b"ATR1").is_some_and(|body| u32_at(body, 4) != Some(0)) {
            return None;
        }
        let (slots, labels) = read_labels(sections.get(b"LBL1")?)?;
        let body = sections.get(b"TXT2")?;
        let count = u32_at(body, 0)? as usize;
        let starts: Vec<usize> = (0..count).map(|index| u32_at(body, 4 + index * 4).map(|at| at as usize)).collect::<Option<_>>()?;
        let ends = starts.iter().skip(1).copied().chain([body.len()]);
        let texts = starts.iter().zip(ends).map(|(&start, end)| body.get(start..end).map(<[u8]>::to_vec)).collect::<Option<_>>()?;
        Some(Msbt { sections, slots, labels, texts })
    }

    /// the message's number
    pub fn index(&self, label: &str) -> Option<usize> {
        self.labels.iter().find(|(name, _)| name == label).map(|(_, index)| *index as usize)
    }

    /// the label of the message w/ this number
    pub fn label(&self, index: usize) -> Option<&str> {
        self.labels.iter().find(|(_, at)| *at as usize == index).map(|(name, _)| name.as_str())
    }

    /// the message's UTF-16 bytes, its closing zero too
    pub fn text(&self, index: usize) -> Option<&[u8]> {
        self.texts.get(index).map(Vec::as_slice)
    }

    pub fn len(&self) -> usize {
        self.texts.len()
    }

    /// puts other words in the message w/ this number
    pub fn set(&mut self, index: usize, text: Vec<u8>) {
        if let Some(message) = self.texts.get_mut(index) {
            *message = text;
        }
    }

    /// adds a message at the end, returns its number
    pub fn push(&mut self, label: &str, text: Vec<u8>) -> usize {
        self.labels.push((label.to_owned(), self.texts.len() as u32));
        self.texts.push(text);
        self.texts.len() - 1
    }

    pub fn bytes(&mut self) -> Vec<u8> {
        let mut text = Vec::new();
        text.extend_from_slice(&(self.texts.len() as u32).to_le_bytes());
        let mut at = 4 + self.texts.len() * 4;
        for message in &self.texts {
            text.extend_from_slice(&(at as u32).to_le_bytes());
            at += message.len();
        }
        self.texts.iter().for_each(|message| text.extend_from_slice(message));
        let attributes = [(self.texts.len() as u32).to_le_bytes(), 0u32.to_le_bytes()].concat();
        self.sections.set(b"LBL1", write_labels(self.slots, &self.labels));
        self.sections.set(b"ATR1", attributes);
        self.sections.set(b"TXT2", text);
        self.sections.bytes()
    }
}

/// a message's UTF-16 bytes, w/ the closing zero
pub fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// a message's UTF-16 bytes w/ the closing zero, each part between stars in the red the game marks words w/
pub fn marked(text: &str) -> Vec<u8> {
    let mut units = Vec::new();
    for (index, part) in text.split('*').enumerate() {
        if index > 0 {
            let colour = if index % 2 == 1 { RED } else { NO_COLOUR };
            units.extend_from_slice(&[0x0E, 0, COLOUR_TAG, 2, colour]);
        }
        units.extend(part.encode_utf16());
    }
    units.push(0);
    units.into_iter().flat_map(u16::to_le_bytes).collect()
}

/// the colour tag, its group 0 and type 3, and the colours it takes: red, and none to end it
const COLOUR_TAG: u16 = 3;
const RED: u16 = 1;
const NO_COLOUR: u16 = 0xFFFF;

/// a message as plain text, its tags (colours, pauses, names) left out
pub fn plain(text: &[u8]) -> String {
    let units: Vec<u16> = text.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
    let mut kept = Vec::new();
    let mut at = 0;
    while let Some(&unit) = units.get(at) {
        match unit {
            0 => break,
            // a tag: its group, type and the size in bytes of what follows
            0x0E => at += 4 + units.get(at + 3).map_or(0, |&size| size as usize).div_ceil(2),
            0x0F => at += 3,
            _ => {
                kept.push(unit);
                at += 1;
            }
        }
    }
    String::from_utf16_lossy(&kept)
}

/// the tag a message ends its question w/: how many choices follow it, the next messages in order
const CHOICES_TAG: [u8; 8] = [0x0E, 0, 2, 0, 4, 0, 2, 0];

/// the number of choices a message offers, and where that count sits in its bytes
pub fn choices(text: &[u8]) -> Option<(u8, usize)> {
    let at = text.windows(CHOICES_TAG.len()).position(|window| window == CHOICES_TAG)? + CHOICES_TAG.len();
    Some((*text.get(at)?, at))
}

/// what a node in a flow does
pub const MESSAGE: u8 = 1;
pub const BRANCH: u8 = 2;
/// a branch on the choice made in a menu of 2, 3 or 4 choices
pub const CHOICE_QUERY: [u16; 3] = [3, 4, 5];
/// a node whose param counts from the start of the flow section, into its strings
const NAMED: u8 = 5;

/// one step of a flow: what it does, where it goes next, and its numbers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    pub kind: u8,
    pub subtype: u8,
    pub param: u32,
    pub next: u16,
    /// for a message, the file its text is in; for a branch, what it asks
    pub id: u16,
    /// for a message, its number; for a branch, how many ways it goes
    pub a: u16,
    /// for a branch, where its ways start in the branch table
    pub c: u16,
}

/// a flow file (FLW3): nodes, the table branches go thru, then the strings the nodes name
pub struct Flow {
    sections: Sections,
    head: Vec<u8>,
    pub nodes: Vec<Node>,
    pub branches: Vec<u16>,
    strings: Vec<u8>,
    added: usize,
}

impl Flow {
    pub fn read(bytes: &[u8]) -> Option<Flow> {
        let sections = Sections::read(bytes, b"MsgFlwBn")?;
        let body = sections.get(b"FLW3")?;
        let (count, branch_count) = (u16_at(body, 0)? as usize, u16_at(body, 2)? as usize);
        let node = |index: usize| {
            let at = 0x10 + index * 16;
            Some(Node {
                kind: *body.get(at)?,
                subtype: *body.get(at + 1)?,
                param: u32_at(body, at + 4)?,
                next: u16_at(body, at + 8)?,
                id: u16_at(body, at + 10)?,
                a: u16_at(body, at + 12)?,
                c: u16_at(body, at + 14)?,
            })
        };
        let nodes = (0..count).map(node).collect::<Option<Vec<_>>>()?;
        let table = 0x10 + count * 16;
        let branches = (0..branch_count).map(|index| u16_at(body, table + index * 2)).collect::<Option<Vec<_>>>()?;
        let strings = body.get(table + branch_count * 2..)?.to_vec();
        Some(Flow { head: body.get(..0x10)?.to_vec(), sections, nodes, branches, strings, added: 0 })
    }

    /// adds a node at the end, returns its number
    pub fn push(&mut self, node: Node) -> u16 {
        self.nodes.push(node);
        self.added += 16;
        (self.nodes.len() - 1) as u16
    }

    /// adds ways to the branch table, returns where they start
    pub fn push_branches(&mut self, ways: &[u16]) -> u16 {
        self.branches.extend_from_slice(ways);
        self.added += ways.len() * 2;
        (self.branches.len() - ways.len()) as u16
    }

    pub fn bytes(&mut self) -> Vec<u8> {
        let mut body = self.head.clone();
        body[0..2].copy_from_slice(&(self.nodes.len() as u16).to_le_bytes());
        body[2..4].copy_from_slice(&(self.branches.len() as u16).to_le_bytes());
        for node in &self.nodes {
            // what was added sits before the strings, which move on by that much
            let param = if node.subtype == NAMED { node.param + self.added as u32 } else { node.param };
            body.extend_from_slice(&[node.kind, node.subtype, 0, 0]);
            body.extend_from_slice(&param.to_le_bytes());
            for half in [node.next, node.id, node.a, node.c] {
                body.extend_from_slice(&half.to_le_bytes());
            }
        }
        self.branches.iter().for_each(|way| body.extend_from_slice(&way.to_le_bytes()));
        body.extend_from_slice(&self.strings);
        self.sections.set(b"FLW3", body);
        self.sections.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starred_words_are_red() {
        let text = marked("a *b* c");
        let units: Vec<u16> = text.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
        assert_eq!(units, [b'a' as u16, b' ' as u16, 0x0E, 0, 3, 2, 1, b'b' as u16, 0x0E, 0, 3, 2, 0xFFFF, b' ' as u16, b'c' as u16, 0]);
        assert_eq!(plain(&text), "a b c");
    }

    #[test]
    fn plain_text_leaves_tags_out() {
        let mut text = utf16("Red");
        text.truncate(text.len() - 2);
        text.extend_from_slice(&[0x0E, 0, 0, 0, 3, 0, 2, 0, 9, 9]);
        text.extend_from_slice(&utf16(" Gem"));
        assert_eq!(plain(&text), "Red Gem");
    }

    fn file(magic: &[u8; 8], sections: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut header = vec![0u8; 0x20];
        header[..8].copy_from_slice(magic);
        header[8..10].copy_from_slice(&[0xFF, 0xFE]);
        header[0x0E..0x10].copy_from_slice(&(sections.len() as u16).to_le_bytes());
        Sections { header, list: sections.iter().map(|(name, body)| (**name, body.clone())).collect() }.bytes()
    }

    fn text_body(texts: &[Vec<u8>]) -> Vec<u8> {
        let mut body = (texts.len() as u32).to_le_bytes().to_vec();
        let mut at = 4 + texts.len() * 4;
        for text in texts {
            body.extend_from_slice(&(at as u32).to_le_bytes());
            at += text.len();
        }
        texts.iter().for_each(|text| body.extend_from_slice(text));
        body
    }

    #[test]
    fn added_messages_read_back_under_their_labels() {
        let labels = [("hello".to_owned(), 0), ("bye".to_owned(), 1)];
        let bytes = file(
            b"MsgStdBn",
            &[(b"LBL1", write_labels(7, &labels)), (b"ATR1", [2u32.to_le_bytes(), [0; 4]].concat()), (b"TXT2", text_body(&[utf16("Hi"), utf16("Bye")]))],
        );
        let mut msbt = Msbt::read(&bytes).unwrap();
        assert_eq!((msbt.index("bye"), msbt.text(1)), (Some(1), Some(utf16("Bye").as_slice())));
        assert_eq!(msbt.push("added", utf16("New")), 2);
        let again = Msbt::read(&msbt.bytes()).unwrap();
        assert_eq!(again.len(), 3);
        assert_eq!(again.index("added"), Some(2));
        assert_eq!(again.text(2), Some(utf16("New").as_slice()));
        assert_eq!(again.index("hello"), Some(0));
    }

    #[test]
    fn a_label_hashes_into_its_slot() {
        assert_eq!(slot("", 101), 0);
        assert_eq!(slot("a", 101), 97);
        assert_eq!(slot("ab", 101), (97 * 0x492 + 98) % 101);
    }

    #[test]
    fn the_choice_count_is_found() {
        let text = [utf16("Pick?")[..10].to_vec(), CHOICES_TAG.to_vec(), vec![3, 0xCD, 0, 0]].concat();
        assert_eq!(choices(&text), Some((3, 10 + CHOICES_TAG.len())));
        assert_eq!(choices(&utf16("No choices")), None);
    }

    /// a node naming a string keeps pointing at it once nodes and branches are added before the strings
    #[test]
    fn strings_stay_found_after_adding() {
        let mut body = vec![0u8; 0x10];
        body[0..2].copy_from_slice(&1u16.to_le_bytes());
        body[2..4].copy_from_slice(&1u16.to_le_bytes());
        let string_at = 0x10 + 16 + 2;
        body.extend_from_slice(&[3, NAMED, 0, 0]);
        body.extend_from_slice(&(string_at as u32).to_le_bytes());
        body.extend_from_slice(&[0xFF; 8]);
        body.extend_from_slice(&7u16.to_le_bytes());
        body.extend_from_slice(b"sound\0");
        let mut flow = Flow::read(&file(b"MsgFlwBn", &[(b"FLW3", body)])).unwrap();
        let added = flow.push(Node { kind: MESSAGE, subtype: 0, param: 0, next: 0xFFFF, id: 1, a: 2, c: 0 });
        let start = flow.push_branches(&[0, added]);
        assert_eq!((added, start), (1, 1));
        let bytes = flow.bytes();
        let again = Flow::read(&bytes).unwrap();
        assert_eq!(again.nodes.len(), 2);
        assert_eq!(again.branches, vec![7, 0, 1]);
        let flw3 = Sections::read(&bytes, b"MsgFlwBn").unwrap();
        let body = flw3.get(b"FLW3").unwrap();
        let at = again.nodes[0].param as usize;
        assert_eq!(&body[at..at + 5], b"sound");
    }
}
