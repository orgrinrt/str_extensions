//! A slug, written into storage the caller lends.
//!
//! A slug is a separated case over the words of a text, where a word is a run of ASCII
//! letters and digits and everything else separates. Letters are lowercased, a run of
//! anything else is one separator, the ends carry none, a slug longer than its limit is cut
//! at a word, a prefix goes in front of one that would not start with a letter, and a text
//! with nothing to slug is refused.
//!
//! What a character outside ASCII becomes is the caller's call, through a
//! [`Transliteration`] it lends: a table of what each character is written as, looked up
//! lowercased. A character with no entry separates.
//!
//! No segmentation into words the way the case conversions do it. A slug of `someHTTPCall`
//! is `somehttpcall`, because the only boundary a slug knows is a character that cannot be
//! in it. Neither std nor alloc.

use core::marker::PhantomData;

use notko::lend::{Exhausted, Lend};
use notko::maybe::Maybe;
use notko::outcome::Outcome;

use crate::casing::Separated;

/// What a character is written as in a slug, where it is not an ASCII letter or digit.
///
/// A character with no entry separates, and that includes a combining mark: decomposed text
/// such as `e` followed by U+0301, and what lowercasing makes of some letters, `İ` becoming
/// `i` and U+0307. An entry writing nothing drops its character, so a table that maps the
/// marks it expects to `""` keeps those words whole.
pub trait Transliteration {
    /// What `c` is written as, or `Isnt` where it has no entry and separates.
    ///
    /// Asked with `c` already lowercased, so a table holds one form of each letter.
    fn transliterate(&self, c: char) -> Maybe<&str>;
}

/// No table: every character that is not an ASCII letter or digit separates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoTable;

impl Transliteration for NoTable {
    #[inline]
    fn transliterate(&self, _: char) -> Maybe<&str> {
        Maybe::Isnt
    }
}

/// A table of what each character is written as, lent by the caller.
///
/// Looked up in order, so the first entry for a character wins. What an entry writes goes
/// through the same rule as the text: a character in it that is not an ASCII letter or
/// digit separates, so a table cannot put a character in a slug that the slug does not
/// allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table<'t> {
    entries: &'t [(char, &'t str)],
}

impl<'t> Table<'t> {
    /// A table over `entries`, each a lowercase character and what it is written as.
    pub const fn new(entries: &'t [(char, &'t str)]) -> Self {
        Self { entries }
    }
}

impl Transliteration for Table<'_> {
    fn transliterate(&self, c: char) -> Maybe<&str> {
        for (from, to) in self.entries {
            if *from == c {
                return Maybe::Is(to);
            }
        }
        Maybe::Isnt
    }
}

/// What goes in front of a slug that would not start with a letter.
///
/// One word: ASCII lowercase letters and digits, a letter first, so a prefixed slug starts
/// with a letter by construction. The slug writes its own separator after it, so `t` in
/// front of `2 tests` is `t_2_tests` in snake case and `t-2-tests` in kebab, and a prefix
/// cannot take a slug out of its case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefix<'p> {
    text: &'p str,
}

impl<'p> Prefix<'p> {
    /// `text` as a prefix, or `Isnt` where it does not start with an ASCII lowercase letter
    /// or holds anything but those and digits.
    pub const fn new(text: &'p str) -> Maybe<Self> {
        let bytes = text.as_bytes();
        if bytes.is_empty() || !bytes[0].is_ascii_lowercase() {
            return Maybe::Isnt;
        }
        let mut i = 1;
        while i < bytes.len() {
            let b = bytes[i];
            if !(b.is_ascii_lowercase() || b.is_ascii_digit()) {
                return Maybe::Isnt;
            }
            i += 1;
        }
        Maybe::Is(Self { text })
    }

    /// The prefix.
    pub const fn as_str(&self) -> &'p str {
        self.text
    }
}

/// Why a slug was not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The text holds no character that is, or is written as, an ASCII letter or digit.
    Empty,
    /// The lend is too small for the slug. `wanted` is a lower bound, found partway.
    Exhausted(Exhausted),
}

/// How a slug is written: its case, the table its caller lends, its limit and its prefix.
///
/// Made once and written with many times.
///
/// ```
/// use str_extensions::casing::Snake;
/// use str_extensions::slug::{NoTable, Prefix, Slug};
/// use str_extensions::Maybe;
///
/// let id = Slug::<Snake, _>::new(NoTable, 60, Prefix::new("t")).unwrap();
/// let mut out = [0u8; 60];
///
/// assert_eq!(id.write("Hello, World!", &mut out).unwrap(), "hello_world");
/// assert_eq!(id.write("2 tests time out", &mut out).unwrap(), "t_2_tests_time_out");
/// ```
pub struct Slug<'p, C: Separated, T: Transliteration> {
    table: T,
    limit: usize,
    prefix: Maybe<Prefix<'p>>,
    // `fn() -> C` rather than `C`, so the case is a parameter and not something held: the
    // slug is `Copy`, `Send` and `Sync` by its table alone, whatever the case type derives.
    case: PhantomData<fn() -> C>,
}

// By hand, so the case type, which is only a parameter, adds no bound.
impl<C: Separated, T: Transliteration + Clone> Clone for Slug<'_, C, T> {
    fn clone(&self) -> Self {
        Self {
            table: self.table.clone(),
            limit: self.limit,
            prefix: self.prefix,
            case: PhantomData,
        }
    }
}

impl<C: Separated, T: Transliteration + Copy> Copy for Slug<'_, C, T> {}

impl<C: Separated, T: Transliteration + core::fmt::Debug> core::fmt::Debug for Slug<'_, C, T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Slug")
            .field("case", &core::any::type_name::<C>())
            .field("table", &self.table)
            .field("limit", &self.limit)
            .field("prefix", &self.prefix.as_ref().map_or("", |p| p.text))
            .finish()
    }
}

/// The separator of the case `C` as the byte a slug writes, settled when the slug is built.
struct Between<C>(PhantomData<C>);

impl<C: Separated> Between<C> {
    const BYTE: u8 = match C::SEPARATOR {
        Some(c) if c.is_ascii() && !c.is_ascii_alphanumeric() => c as u8,
        _ => panic!(
            "a slug's case separates its words with one ASCII character that is not a letter \
             or a digit, and this case's `Casing::SEPARATOR` is not one"
        ),
    };
}

impl<'p, C: Separated, T: Transliteration> Slug<'p, C, T> {
    /// A slug of at most `limit` bytes, or `Isnt` where the prefix, its separator and one
    /// character after them do not fit in that.
    ///
    /// A case whose separator a slug could not be told from, one missing, outside ASCII, or a
    /// letter or a digit, does not build.
    pub const fn new(table: T, limit: usize, prefix: Maybe<Prefix<'p>>) -> Maybe<Self> {
        // Named here so a case that cannot separate a slug fails the build at this call.
        let _ = Between::<C>::BYTE;
        let least = match prefix {
            Maybe::Is(p) => p.text.len() + 2,
            Maybe::Isnt => 1,
        };
        if limit < least {
            // `T` may own something with a destructor, and a `const fn` cannot drop it.
            core::mem::forget(table);
            return Maybe::Isnt;
        }
        Maybe::Is(Self {
            table,
            limit,
            prefix,
            case: PhantomData,
        })
    }

    /// Writes the slug of `text` into `out`, and returns it borrowed from there.
    ///
    /// A lend of `limit` bytes is never too small. A shorter one can be refused with
    /// `Exhausted` even where the slug cut to its length would fit, since the cut is at the
    /// limit and not at the lend.
    pub fn write<'o, L>(&self, text: &str, out: &'o mut L) -> Outcome<&'o str, Refused>
    where
        L: Lend<u8> + ?Sized,
    {
        let mut writer = Writer {
            slots: out.lend(),
            used: 0,
            limit: self.limit,
            owed: false,
            word_end: 0,
            between: Between::<C>::BYTE,
            prefix: self.prefix,
        };

        'text: for c in text.chars() {
            for lower in c.to_lowercase() {
                let step = if lower.is_ascii_alphanumeric() {
                    writer.push(lower)
                } else {
                    match self.table.transliterate(lower) {
                        Maybe::Is(written) => {
                            let mut step = Step::Going;
                            for w in written.chars() {
                                step = writer.push(w.to_ascii_lowercase());
                                if !matches!(step, Step::Going) {
                                    break;
                                }
                            }
                            step
                        },
                        Maybe::Isnt => writer.separate(),
                    }
                };
                match step {
                    Step::Going => {},
                    Step::Full => break 'text,
                    Step::Short(e) => return Outcome::Err(Refused::Exhausted(e)),
                }
            }
        }

        if writer.used == 0 {
            return Outcome::Err(Refused::Empty);
        }
        let used = writer.used;
        // Every byte written is ASCII: a letter or digit tested as one, the separator
        // `Between` checked when the slug was built, and the prefix `Prefix::new` checked. A
        // failure here would be a broken invariant, never a refusal to report.
        match core::str::from_utf8(&writer.slots[..used]) {
            Ok(slug) => Outcome::Ok(slug),
            Err(e) => unreachable!("a slug wrote a byte that is not ASCII: {e}"),
        }
    }
}

/// What writing one character came to.
enum Step {
    /// Written, or owed as a separator; go on.
    Going,
    /// The limit is reached and the slug is cut; stop reading the text.
    Full,
    /// The lend ran out first.
    Short(Exhausted),
}

/// The slug being written.
struct Writer<'o, 'p> {
    slots: &'o mut [u8],
    used: usize,
    limit: usize,
    /// Whether a separator is owed before the next letter or digit.
    owed: bool,
    /// Where the last whole word ended, which is where a cut goes.
    word_end: usize,
    between: u8,
    prefix: Maybe<Prefix<'p>>,
}

impl Writer<'_, '_> {
    /// Owes a separator, which is written only if a letter or digit comes after it.
    fn separate(&mut self) -> Step {
        if self.used > 0 {
            self.owed = true;
        }
        Step::Going
    }

    /// Writes one character, which is an ASCII letter or digit, or owes a separator for it.
    fn push(&mut self, c: char) -> Step {
        if !c.is_ascii_alphanumeric() {
            return self.separate();
        }
        let byte = c as u8;

        if self.used == 0 && !byte.is_ascii_lowercase() {
            if let Maybe::Is(p) = self.prefix {
                // `Slug::new` made sure the prefix, its separator and one character fit in
                // the limit.
                for &b in p.text.as_bytes() {
                    if let Some(e) = self.put(b) {
                        return Step::Short(e);
                    }
                }
                if let Some(e) = self.put(self.between) {
                    return Step::Short(e);
                }
            }
        }

        let separator = self.owed && self.used > 0;
        let needed = self.used + usize::from(separator) + 1;
        if needed > self.limit {
            // Cut at the last whole word. Where a separator is owed, the character that does
            // not fit starts a new word and the one written is whole, so the cut is where the
            // slug already ends. Otherwise the word in hand is cut short and goes, back to
            // where the last whole one ended, or stays cut at the limit where it is the first
            // and there is no word to cut at.
            if !separator && self.word_end > 0 {
                self.used = self.word_end;
            }
            return Step::Full;
        }

        if separator {
            self.word_end = self.used;
            if let Some(e) = self.put(self.between) {
                return Step::Short(e);
            }
            self.owed = false;
        }
        match self.put(byte) {
            Some(e) => Step::Short(e),
            None => Step::Going,
        }
    }

    /// Writes one byte, or says the lend ran out.
    fn put(&mut self, b: u8) -> Option<Exhausted> {
        if self.used >= self.slots.len() {
            return Some(Exhausted {
                // A lower bound: this byte is known to be needed, the rest is not.
                wanted: self.used + 1,
                had: self.slots.len(),
            });
        }
        self.slots[self.used] = b;
        self.used += 1;
        None
    }
}
