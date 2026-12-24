//! The format of `printf`: what of it is text, and what stands for a value.

/// A part of a format.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece<'a> {
    /// Text that is printed as it is, except that `%%` stands for one `%`.
    Text(&'a str),
    Value(Conversion<'a>),
}

/// What stands for a value, for example `%-4.2v3hlf`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Conversion<'a> {
    /// All of it.
    pub word: &'a str,
    /// The flags, the width, the precision and the number of components, which is everything before the size.
    pub head: &'a str,
    /// The number of components that a vector has, behind `v`.
    pub lanes: Option<u32>,
    /// How many of the width and the precision are values as well, which `*` stands for.
    pub stars: u32,
    /// What decides how the value is printed. `None` where the format ends too early.
    pub letter: Option<char>,
}

/// The parts of a format, from left to right.
pub fn pieces(format: &str) -> Pieces<'_> {
    Pieces { rest: format }
}

pub struct Pieces<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;
    fn next(&mut self) -> Option<Piece<'a>> {
        let mut from = 0;
        loop {
            match self.rest[from..].find('%') {
                Some(at) if self.rest[from + at + 1..].starts_with('%') => from += at + 2,
                Some(0) if from == 0 => return Some(Piece::Value(self.conversion())),
                Some(at) => return Some(Piece::Text(self.take(from + at))),
                None if self.rest.is_empty() => return None,
                None => return Some(Piece::Text(self.take(self.rest.len()))),
            }
        }
    }
}

impl<'a> Pieces<'a> {
    fn take(&mut self, len: usize) -> &'a str {
        let (piece, rest) = self.rest.split_at(len);
        self.rest = rest;
        piece
    }
    /// Reads what begins with the `%` at the front.
    fn conversion(&mut self) -> Conversion<'a> {
        let all = self.rest;
        let count = |from: usize, is_part: fn(char) -> bool| {
            all[from..]
                .find(|c| !is_part(c))
                .unwrap_or(all.len() - from)
        };
        let mut end = 1 + count(1, |c| {
            matches!(c, '-' | '+' | ' ' | '#' | '.' | '*' | '0'..='9')
        });
        let stars = all[..end].matches('*').count() as u32;
        let mut lanes = None;
        if all[end..].starts_with('v') {
            let digits = count(end + 1, |c| c.is_ascii_digit());
            lanes = all[end + 1..end + 1 + digits].parse().ok();
            end += 1 + digits;
        }
        let head = &all[..end];
        end += count(end, |c| matches!(c, 'h' | 'l'));
        let letter = all[end..].chars().next();
        end += letter.map_or(0, char::len_utf8);
        Conversion {
            word: self.take(end),
            head,
            lanes,
            stars,
            letter,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_falls_into_texts_and_values() {
        let value = |word, head, lanes, stars, letter| {
            Piece::Value(Conversion {
                word,
                head,
                lanes,
                stars,
                letter,
            })
        };
        let read = |format| slag_base::List::from_iter(pieces(format));
        assert_eq!(
            read("all %% ll %-4lld, %x")[..],
            [
                Piece::Text("all %% ll "),
                value("%-4lld", "%-4", None, 0, Some('d')),
                Piece::Text(", "),
                value("%x", "%", None, 0, Some('x')),
            ]
        );
        assert_eq!(
            read("%1.2v4f%*.*u%%v2é%")[..],
            [
                value("%1.2v4f", "%1.2v4", Some(4), 0, Some('f')),
                value("%*.*u", "%*.*", None, 2, Some('u')),
                Piece::Text("%%v2é"),
                value("%", "%", None, 0, None),
            ]
        );
        assert_eq!(read("")[..], []);
        assert_eq!(read("%%")[..], [Piece::Text("%%")]);
        assert_eq!(read("%é")[..], [value("%é", "%", None, 0, Some('é'))]);
    }
}
