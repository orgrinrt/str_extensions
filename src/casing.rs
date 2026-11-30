//! The cases, as types.
//!
//! A case is two answers: what goes between two words, and whether a word starts with a
//! capital. Both are known where the call is written, so a case is a type and the answers
//! are its constants. The lending conversion reads both from here, and the allocating ones
//! and the slug read the separator, which is what keeps `_` meaning snake case in one place.
//!
//! Neither std nor alloc.

/// A case: what goes between two words, and which words start with a capital.
pub trait Casing {
    /// What goes between two words, if anything.
    const SEPARATOR: Option<char>;
    /// Whether the first word starts with a capital.
    const CAPITALISES_FIRST: bool;
    /// Whether every word after the first starts with a capital.
    const CAPITALISES_REST: bool;

    /// Whether the word at `index` starts with a capital.
    #[inline]
    fn capitalises(index: usize) -> bool {
        if index == 0 {
            Self::CAPITALISES_FIRST
        } else {
            Self::CAPITALISES_REST
        }
    }
}

/// A case of lowercase words with one separator between each two, which is the shape a slug
/// is written in.
///
/// The separator is [`Casing::SEPARATOR`], said once. A slug writes it as one byte, so a
/// slug over a case whose separator is missing, outside ASCII, or a letter or digit does not
/// build.
pub trait Separated: Casing {}

/// What the cases written as prose put between their words.
const SPACE: char = ' ';

/// `this_is_an_example`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Snake;

/// `thisIsAnExample`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Camel;

/// `ThisIsAnExample`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pascal;

/// `this-is-an-example`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Kebab;

/// `this is an example`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HumanReadable;

/// `This Is An Example`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Title;

impl Separated for Snake {}

impl Separated for Kebab {}

impl Casing for Snake {
    const SEPARATOR: Option<char> = Some('_');
    const CAPITALISES_FIRST: bool = false;
    const CAPITALISES_REST: bool = false;
}

impl Casing for Kebab {
    const SEPARATOR: Option<char> = Some('-');
    const CAPITALISES_FIRST: bool = false;
    const CAPITALISES_REST: bool = false;
}

impl Casing for Camel {
    const SEPARATOR: Option<char> = None;
    // The leading word stays lowercase, which is the only thing separating camel from
    // pascal.
    const CAPITALISES_FIRST: bool = false;
    const CAPITALISES_REST: bool = true;
}

impl Casing for Pascal {
    const SEPARATOR: Option<char> = None;
    const CAPITALISES_FIRST: bool = true;
    const CAPITALISES_REST: bool = true;
}

impl Casing for HumanReadable {
    const SEPARATOR: Option<char> = Some(SPACE);
    const CAPITALISES_FIRST: bool = false;
    const CAPITALISES_REST: bool = false;
}

impl Casing for Title {
    const SEPARATOR: Option<char> = Some(SPACE);
    const CAPITALISES_FIRST: bool = true;
    const CAPITALISES_REST: bool = true;
}
