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

/// The strings of a session, each stored once.
#[derive(Clone)]
pub struct Names {
    text: Text,
    ends: List<u32>,
    slots: List<u32>,
}

impl Names {
    pub fn new() -> Self {
        let mut n = Names {
            text: Text::new(),
            ends: List::new(),
            slots: List::new(),
        };
        n.add("");
        n
    }
    pub fn get(&self, name: Name) -> &str {
        let i = name.0 as usize;
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.text[start..self.ends[i] as usize]
    }
    fn find(&self, s: &str) -> Result<Name, usize> {
        if self.slots.is_empty() {
            return Err(0);
        }
        let mask = self.slots.len() - 1;
        let mut at = hash_of(s) as usize & mask;
        loop {
            match self.slots[at] {
                u32::MAX => return Err(at),
                i if self.get(Name(i)) == s => return Ok(Name(i)),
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
                let mut at = hash_of(self.get(Name(i))) as usize & (size - 1);
                while self.slots[at] != u32::MAX {
                    at = (at + 1) & (size - 1);
                }
                self.slots[at] = i;
            }
        }
        let at = self.find(s).err().unwrap_or(0);
        let name = Name(self.ends.len() as u32);
        self.text.push_str(s);
        self.ends.push(self.text.len() as u32);
        self.slots[at] = name.0;
        name
    }
    pub fn len(&self) -> usize {
        self.ends.len()
    }
    pub fn is_empty(&self) -> bool {
        false
    }
    pub fn bytes(&self) -> usize {
        self.text.bytes() + self.ends.bytes() + self.slots.bytes()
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
}
