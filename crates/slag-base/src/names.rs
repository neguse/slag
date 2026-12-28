use crate::map::hash_of;
use crate::{List, Text, id};

id!(
    /// An interned string. Two names are equal exactly when their text is equal.
    Name
);

impl Name {
    /// The empty string, used where a declaration has no name.
    pub const NONE: Name = Name(0);
    pub fn is_none(self) -> bool {
        self == Name::NONE
    }
}

impl Default for Name {
    fn default() -> Self {
        Name::NONE
    }
}

/// Strings that were stored before any session started.
///
/// All sessions read the same ones, so a session that starts with them has nothing to do.
/// The numbers in the tables are little-endian, because the bytes are the same for every machine.
#[derive(Clone, Copy, Debug)]
pub struct FixedNames {
    text: &'static str,
    ends: &'static [[u8; 4]],
    slots: &'static [[u8; 4]],
}

impl FixedNames {
    const NONE: FixedNames = FixedNames {
        text: "",
        ends: &[],
        slots: &[],
    };
    /// Reads what [`Names::write`] wrote. `None` when the bytes are something else.
    pub fn read(bytes: &'static [u8]) -> Option<FixedNames> {
        let (count, rest) = bytes.split_first_chunk::<4>()?;
        let (slots, rest) = rest.split_first_chunk::<4>()?;
        let [count, slots] = [count, slots].map(|n| u32::from_le_bytes(*n) as usize);
        if count == 0 || !slots.is_power_of_two() || slots <= count {
            return None;
        }
        let (ends, rest) = rest.split_at_checked(count.checked_mul(4)?)?;
        let (slots, text) = rest.split_at_checked(slots.checked_mul(4)?)?;
        let names = FixedNames {
            text: core::str::from_utf8(text).ok()?,
            ends: ends.as_chunks().0,
            slots: slots.as_chunks().0,
        };
        // The first name is the empty one.
        (names.ends[0] == [0; 4]).then_some(names)
    }
    pub fn len(&self) -> usize {
        self.ends.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }
    fn get(&self, i: usize) -> &'static str {
        let end = |i: usize| self.ends.get(i).map_or(0, |&n| u32::from_le_bytes(n));
        let start = i.checked_sub(1).map_or(0, end);
        let text = self.text.get(start as usize..end(i) as usize);
        text.unwrap_or("")
    }
    fn find(&self, s: &str, hash: u32) -> Option<Name> {
        let mask = self.slots.len().checked_sub(1)?;
        // Damaged bytes may have no free slot.
        for step in 0..self.slots.len() {
            let i = u32::from_le_bytes(self.slots[(hash as usize + step) & mask]);
            if i == u32::MAX {
                return None;
            }
            if self.get(i as usize) == s {
                return Some(Name(i));
            }
        }
        None
    }
}

/// The strings of a session, each stored once.
#[derive(Clone)]
pub struct Names {
    /// These have the first numbers.
    fixed: FixedNames,
    text: Text,
    ends: List<u32>,
    /// Positions in `ends`.
    slots: List<u32>,
}

impl Names {
    pub fn new() -> Self {
        let mut n = Names::with(FixedNames::NONE);
        n.add("");
        n
    }
    /// Starts with strings that are there already.
    pub fn with(fixed: FixedNames) -> Self {
        Names {
            fixed,
            text: Text::new(),
            ends: List::new(),
            slots: List::new(),
        }
    }
    /// Writes all strings in the form that [`FixedNames::read`] reads.
    pub fn write(&self) -> List<u8> {
        let size = (self.len() * 2).next_power_of_two();
        let mut slots: List<u32> = List::new();
        slots.resize(size, u32::MAX);
        let mut text = Text::new();
        let mut ends = List::new();
        for i in 0..self.len() as u32 {
            let s = self.get(Name(i));
            text.push_str(s);
            ends.push(text.len() as u32);
            let mut at = hash_of(s) as usize & (size - 1);
            while slots[at] != u32::MAX {
                at = (at + 1) & (size - 1);
            }
            slots[at] = i;
        }
        let head = [ends.len() as u32, size as u32];
        let numbers = head.iter().chain(&ends).chain(&slots);
        numbers
            .flat_map(|n| n.to_le_bytes())
            .chain(text.as_bytes().iter().copied())
            .collect()
    }
    pub fn get(&self, name: Name) -> &str {
        let i = name.0 as usize;
        let Some(i) = i.checked_sub(self.fixed.len()) else {
            return self.fixed.get(i);
        };
        self.own(i)
    }
    fn own(&self, i: usize) -> &str {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.text[start..self.ends[i] as usize]
    }
    fn find(&self, s: &str) -> Result<Name, usize> {
        let hash = hash_of(s);
        if let Some(n) = self.fixed.find(s, hash) {
            return Ok(n);
        }
        if self.slots.is_empty() {
            return Err(0);
        }
        let mask = self.slots.len() - 1;
        let mut at = hash as usize & mask;
        loop {
            match self.slots[at] {
                u32::MAX => return Err(at),
                i if self.own(i as usize) == s => {
                    return Ok(Name(self.fixed.len() as u32 + i));
                }
                _ => at = (at + 1) & mask,
            }
        }
    }
    /// Finds a string without adding it.
    pub fn lookup(&self, s: &str) -> Option<Name> {
        self.find(s).ok()
    }
    pub fn add(&mut self, s: &str) -> Name {
        if let Ok(n) = self.find(s) {
            return n;
        }
        if (self.ends.len() + 1) * 4 > self.slots.len() * 3 {
            let size = (self.slots.len() * 2).max(64);
            self.slots.clear();
            self.slots.resize(size, u32::MAX);
            for i in 0..self.ends.len() as u32 {
                let mut at = hash_of(self.own(i as usize)) as usize & (size - 1);
                while self.slots[at] != u32::MAX {
                    at = (at + 1) & (size - 1);
                }
                self.slots[at] = i;
            }
        }
        let at = self.find(s).err().unwrap_or(0);
        let own = self.ends.len() as u32;
        self.text.push_str(s);
        self.ends.push(self.text.len() as u32);
        self.slots[at] = own;
        Name(self.fixed.len() as u32 + own)
    }
    pub fn len(&self) -> usize {
        self.fixed.len() + self.ends.len()
    }
    pub fn is_empty(&self) -> bool {
        false
    }
    pub fn bytes(&self) -> usize {
        let Names {
            fixed: _,
            text,
            ends,
            slots,
        } = self;
        text.bytes() + ends.bytes() + slots.bytes()
    }
}

impl Default for Names {
    fn default() -> Self {
        Names::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text;

    #[test]
    fn equal_text_gives_equal_names() {
        let mut n = Names::new();
        let a = n.add("a");
        for i in 0..500 {
            n.add(&text!("x{i}"));
        }
        assert_eq!(n.add("a"), a);
        assert_eq!(n.get(a), "a");
        assert_eq!(n.lookup("x499").map(|x| n.get(x)), Some("x499"));
        assert_eq!(n.lookup("missing"), None);
        assert_eq!(n.add(""), Name::NONE);
    }

    #[test]
    fn fixed_names_keep_their_numbers() {
        let mut n = Names::new();
        let old: List<Name> = (0..300).map(|i| n.add(&text!("x{i}"))).collect();
        let bytes: &'static [u8] = alloc::vec::Vec::leak(n.write().iter().copied().collect());
        let mut m = Names::with(FixedNames::read(bytes).unwrap());
        assert_eq!(m.len(), n.len());
        assert_eq!(m.bytes(), 0);
        let new = m.add("new");
        assert_eq!(new.0 as usize, n.len());
        for (i, &name) in old.iter().enumerate() {
            assert_eq!(m.add(&text!("x{i}")), name);
            assert_eq!(m.get(name), &*text!("x{i}"));
        }
        assert_eq!((m.add("new"), m.get(new)), (new, "new"));
        assert_eq!(m.add(""), Name::NONE);
        assert_eq!(m.lookup("missing"), None);
    }

    #[test]
    fn damaged_names_are_refused_or_read_without_a_panic() {
        let mut n = Names::new();
        n.add("a");
        n.add("bc");
        let good: alloc::vec::Vec<u8> = n.write().iter().copied().collect();
        for at in 0..good.len() {
            for value in [0, 1, 0x7f, 0xff] {
                let mut bad = good.clone();
                bad[at] = value;
                let names = FixedNames::read(bad.leak()).map(Names::with);
                let _ = names.map(|mut n| (n.add("a"), n.add("zz"), n.get(Name(2)).len()));
            }
            assert!(FixedNames::read(good[..at].to_vec().leak()).is_none_or(|n| n.len() == 3));
        }
    }
}
