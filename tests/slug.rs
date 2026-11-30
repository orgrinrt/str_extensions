//! The slug: lowercase, one separator for any run of other characters, trimmed, cut at a
//! word to a length, a prefix where it would not start with a letter, and the empty case
//! refused. Written into storage the caller lends.

#![cfg(feature = "slug")]

use str_extensions::casing::{Kebab, Snake};
use str_extensions::slug::{NoTable, Prefix, Refused, Slug, Table};
use str_extensions::{Maybe, Outcome};

/// One slug at `limit`, with no table and no prefix, copied out so it can be compared.
fn snake(text: &str, limit: usize) -> String {
    let slug = Slug::<Snake, _>::new(NoTable, limit, Maybe::Isnt).expect("a limit above zero");
    let mut out = [0u8; 256];
    match slug.write(text, &mut out) {
        Outcome::Ok(s) => s.to_string(),
        Outcome::Err(e) => panic!("{text:?} was refused: {e:?}"),
    }
}

/// What a slug of `text` is refused with.
fn refusal<C: str_extensions::casing::Separated>(slug: &Slug<'_, C, NoTable>, text: &str) -> Refused {
    let mut out = [0u8; 256];
    match slug.write(text, &mut out) {
        Outcome::Ok(s) => panic!("{text:?} was not refused, it gave {s:?}"),
        Outcome::Err(e) => e,
    }
}

#[test]
fn every_run_of_other_characters_is_one_separator() {
    assert_eq!(snake("Hello, World!", 64), "hello_world");
    assert_eq!(snake("a  --  b", 64), "a_b");
    assert_eq!(snake("a_b", 64), "a_b");
    assert_eq!(snake("a__b", 64), "a_b");
    assert_eq!(snake("one.two/three", 64), "one_two_three");
}

#[test]
fn the_ends_carry_no_separator() {
    assert_eq!(snake("  a b  ", 64), "a_b");
    assert_eq!(snake("__x__", 64), "x");
    assert_eq!(snake("!a!", 64), "a");
}

#[test]
fn letters_are_lowercased_and_digits_kept() {
    assert_eq!(snake("HTTP Status 404", 64), "http_status_404");
    assert_eq!(snake("MiXeD", 64), "mixed");
}

#[test]
fn the_case_decides_the_separator() {
    let slug = Slug::<Kebab, _>::new(NoTable, 64, Maybe::Isnt).unwrap();
    let mut out = [0u8; 64];
    assert_eq!(slug.write("Hello, World!", &mut out).unwrap(), "hello-world");
}

#[test]
fn a_character_with_no_table_entry_and_no_ascii_form_is_a_separator() {
    assert_eq!(snake("Käyttäjä", 64), "k_ytt_j");
    assert_eq!(snake("日本 go", 64), "go");
}

#[test]
fn the_table_the_caller_lends_writes_what_a_character_becomes() {
    const FINNISH: Table<'static> = Table::new(&[('ä', "a"), ('ö', "o"), ('ß', "ss"), ('&', "and")]);
    let slug = Slug::<Snake, _>::new(FINNISH, 64, Maybe::Isnt).unwrap();
    let mut out = [0u8; 64];

    assert_eq!(slug.write("Käyttäjä", &mut out).unwrap(), "kayttaja");
    // Looked up lowercased, so the table holds one form of each letter.
    assert_eq!(slug.write("ÄLÄ", &mut out).unwrap(), "ala");
    // One character can become several.
    assert_eq!(slug.write("Straße", &mut out).unwrap(), "strasse");
    // A character that is not a letter can become a word.
    assert_eq!(slug.write("salt & pepper", &mut out).unwrap(), "salt_and_pepper");
}

#[test]
fn what_a_table_writes_goes_through_the_same_rule() {
    // A table mapping to characters that are not ASCII letters or digits gives separators
    // for them, the same as the input would have, and no character the slug does not allow.
    let odd = Table::new(&[('é', "e'"), ('ü', "u'e"), ('ö', "Ö")]);
    let slug = Slug::<Snake, _>::new(odd, 64, Maybe::Isnt).unwrap();
    let mut out = [0u8; 64];
    assert_eq!(slug.write("café au", &mut out).unwrap(), "cafe_au");
    // A separator inside what an entry writes is a separator in the slug.
    assert_eq!(slug.write("über", &mut out).unwrap(), "u_eber");
    // An entry writing only what a slug cannot hold is a separator, trimmed at an end.
    assert_eq!(slug.write("öl", &mut out).unwrap(), "l");
}

#[test]
fn a_slug_longer_than_the_limit_is_cut_at_a_word() {
    assert_eq!(snake("alpha beta gamma", 10), "alpha_beta");
    assert_eq!(snake("alpha beta gamma", 9), "alpha");
    assert_eq!(snake("alpha beta gamma", 15), "alpha_beta");
    assert_eq!(snake("alpha beta gamma", 16), "alpha_beta_gamma");
}

#[test]
fn a_slug_of_exactly_the_limit_keeps_its_last_word() {
    // The boundary the cut sits next to: one that cuts when the answer fits would lose a
    // word here, and no generous limit can see it.
    assert_eq!(snake("alpha beta", 10), "alpha_beta");
    // And its other side: a word that runs past the limit goes whole, not cut short.
    assert_eq!(snake("alpha betax", 10), "alpha");
    assert_eq!(snake("alpha beta gamma", 13), "alpha_beta");
}

#[test]
fn a_first_word_longer_than_the_limit_is_cut_at_the_limit() {
    // There is no word boundary to cut at, and an empty slug would be a refusal of
    // something that has words.
    assert_eq!(snake("abcdefgh ij", 5), "abcde");
}

#[test]
fn the_prefix_goes_in_front_of_a_slug_that_would_not_start_with_a_letter() {
    let t = Prefix::new("t").expect("a prefix starting with a letter");
    let slug = Slug::<Snake, _>::new(NoTable, 64, Maybe::Is(t)).unwrap();
    let mut out = [0u8; 64];

    assert_eq!(slug.write("2fa setup", &mut out).unwrap(), "t_2fa_setup");
    assert_eq!(slug.write("  9 lives", &mut out).unwrap(), "t_9_lives");
    // And only there.
    assert_eq!(slug.write("setup 2fa", &mut out).unwrap(), "setup_2fa");
}

#[test]
fn without_a_prefix_a_slug_may_start_with_a_digit() {
    assert_eq!(snake("2fa setup", 64), "2fa_setup");
}

#[test]
fn the_prefix_counts_toward_the_limit() {
    let t = Prefix::new("t").unwrap();
    let slug = Slug::<Snake, _>::new(NoTable, 6, Maybe::Is(t)).unwrap();
    let mut out = [0u8; 64];
    assert_eq!(slug.write("123 456", &mut out).unwrap(), "t_123");
}

#[test]
fn a_prefix_is_one_word_that_starts_with_a_letter() {
    for bad in ["", "_t", "T", "1t", "t 1", "tä", "t_", "id-", "t__"] {
        assert!(Prefix::new(bad).isnt(), "{bad:?} is not a prefix");
    }
    for good in ["t", "id", "x1"] {
        assert!(Prefix::new(good).is(), "{good:?} is a prefix");
    }
}

#[test]
fn a_limit_the_prefix_its_separator_and_one_character_do_not_fit_in_is_refused() {
    let t = Prefix::new("t").unwrap();
    assert!(Slug::<Snake, _>::new(NoTable, 2, Maybe::Is(t)).isnt());
    assert!(Slug::<Snake, _>::new(NoTable, 3, Maybe::Is(t)).is());
    assert!(Slug::<Snake, _>::new(NoTable, 0, Maybe::Isnt).isnt());
    assert!(Slug::<Snake, _>::new(NoTable, 1, Maybe::Isnt).is());
}

#[test]
fn a_text_with_nothing_to_slug_is_refused() {
    let slug = Slug::<Snake, _>::new(NoTable, 64, Maybe::Isnt).unwrap();
    for text in ["", "   ", "!!!", "___", "日本"] {
        assert_eq!(refusal(&slug, text), Refused::Empty, "{text:?}");
    }

    // A prefix does not make an empty slug into one.
    let t = Prefix::new("t").unwrap();
    let prefixed = Slug::<Snake, _>::new(NoTable, 64, Maybe::Is(t)).unwrap();
    assert_eq!(refusal(&prefixed, "..."), Refused::Empty);
}

#[test]
fn a_lend_too_small_refuses_with_both_numbers() {
    let slug = Slug::<Snake, _>::new(NoTable, 64, Maybe::Isnt).unwrap();
    let mut out = [0u8; 4];
    match slug.write("alpha beta", &mut out) {
        Outcome::Err(Refused::Exhausted(e)) => {
            assert_eq!(e.had, 4);
            assert!(e.wanted > e.had);
        },
        other => panic!("expected a refusal for the lend, got {other:?}"),
    }

    // The boundary: a lend of exactly the answer's length is enough.
    let mut exact = [0u8; 10];
    assert_eq!(slug.write("alpha beta", &mut exact).unwrap(), "alpha_beta");
}

#[test]
fn a_lend_at_least_the_limit_is_never_exhausted() {
    // The cut happens before the lend runs out, so a caller who lends the limit never
    // sees a refusal for the lend.
    let slug = Slug::<Snake, _>::new(NoTable, 8, Maybe::Isnt).unwrap();
    let mut out = [0u8; 8];
    assert_eq!(slug.write("alpha beta gamma delta", &mut out).unwrap(), "alpha");
}

#[test]
fn an_ascii_title_at_sixty_with_a_prefix_is_an_identifier() {
    // Titles of the shape an identifier is made from: ASCII prose, cut at a word at 60, a
    // prefix in front of a digit, punctuation and hyphens inside folded to one separator.
    let t = Prefix::new("t").unwrap();
    let slug = Slug::<Snake, _>::new(NoTable, 60, Maybe::Is(t)).unwrap();
    let mut out = [0u8; 64];
    for (title, id) in [
        (
            "Shared caches for compiled shaders and font atlases",
            "shared_caches_for_compiled_shaders_and_font_atlases",
        ),
        ("note: the read-only mount drops writes", "note_the_read_only_mount_drops_writes"),
        ("3 workers stall on start", "t_3_workers_stall_on_start"),
        (
            "parser takes the word 'value' out of a line that says '(key value, unless it is",
            "parser_takes_the_word_value_out_of_a_line_that_says_key",
        ),
    ] {
        assert_eq!(slug.write(title, &mut out).unwrap(), id, "{title:?}");
        assert!(id.len() <= 60, "{id:?} is within the limit");
    }
}

#[test]
fn a_prefixed_slug_stays_in_its_case() {
    // The slug writes the separator after the prefix, so kebab case stays kebab.
    let t = Prefix::new("t").unwrap();
    let slug = Slug::<Kebab, _>::new(NoTable, 64, Maybe::Is(t)).unwrap();
    let mut out = [0u8; 64];
    assert_eq!(slug.write("2 tests", &mut out).unwrap(), "t-2-tests");

    let snake = Slug::<Snake, _>::new(NoTable, 64, Maybe::Is(t)).unwrap();
    assert_eq!(snake.write("2 tests", &mut out).unwrap(), "t_2_tests");
}

#[test]
fn a_combining_mark_separates_unless_the_table_drops_it() {
    // `İ` lowercases to `i` and U+0307, and decomposed text carries its accents as marks of
    // their own. With no entry a mark is a character a slug cannot hold, so it separates.
    assert_eq!(snake("İstanbul", 64), "i_stanbul");
    assert_eq!(snake("re\u{301}sume\u{301}", 64), "re_sume");

    // An entry writing nothing drops the mark, and the word stays whole.
    let marks = Table::new(&[('\u{307}', ""), ('\u{301}', "")]);
    let slug = Slug::<Snake, _>::new(marks, 64, Maybe::Isnt).unwrap();
    let mut out = [0u8; 64];
    assert_eq!(slug.write("İstanbul", &mut out).unwrap(), "istanbul");
    assert_eq!(slug.write("re\u{301}sume\u{301}", &mut out).unwrap(), "resume");
}

/// The slug written the plain way, with allocation, as the oracle the writer is checked
/// against: lowercase, split on anything that is not an ASCII letter or digit, the prefix
/// in front of a first word that starts with a digit, then whole words up to the limit, or
/// the first word cut at it.
fn reference(text: &str, limit: usize, prefix: Option<&str>) -> Option<String> {
    let lowered = text.to_lowercase();
    let mut words: Vec<String> = lowered
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    if words.is_empty() {
        return None;
    }
    let mut prefixed = false;
    if let Some(p) = prefix {
        if words[0].as_bytes()[0].is_ascii_digit() {
            words.insert(0, p.to_string());
            prefixed = true;
        }
    }
    let mut out = String::new();
    for (i, word) in words.iter().enumerate() {
        let separator = usize::from(i > 0);
        if out.len() + separator + word.len() <= limit {
            if i > 0 {
                out.push('_');
            }
            out.push_str(word);
            continue;
        }
        // The first word the text gave, after the prefix where there is one, is cut at the
        // limit when nothing whole fits before it.
        let first_real = usize::from(prefixed);
        if i == first_real {
            if i > 0 {
                out.push('_');
            }
            let room = limit - out.len();
            out.push_str(&word[..room]);
        }
        break;
    }
    Some(out)
}

#[test]
fn the_writer_agrees_with_the_plain_reference_on_every_short_text() {
    // Every text over five characters that between them reach each rule (a letter, a digit,
    // a separator, an uppercase letter and one outside ASCII), up to six long, at every
    // limit from one to nine, with no prefix and with two.
    const ALPHABET: [char; 5] = ['a', '1', ' ', 'Z', 'é'];
    let mut texts = vec![String::new()];
    let mut frontier = vec![String::new()];
    for _ in 0..6 {
        let mut next = Vec::new();
        for text in &frontier {
            for c in ALPHABET {
                let mut longer = text.clone();
                longer.push(c);
                next.push(longer);
            }
        }
        texts.extend(next.iter().cloned());
        frontier = next;
    }

    let mut out = [0u8; 16];
    let mut checked = 0usize;
    for prefix in [None, Some("t"), Some("id")] {
        for limit in 1..=9 {
            let maybe_prefix = match prefix {
                Some(p) => Maybe::Is(Prefix::new(p).unwrap()),
                None => Maybe::Isnt,
            };
            let Maybe::Is(slug) = Slug::<Snake, _>::new(NoTable, limit, maybe_prefix) else {
                // The prefix, its separator and a character do not fit; refused, and
                // covered on its own above.
                continue;
            };
            for text in &texts {
                let got = match slug.write(text, &mut out) {
                    Outcome::Ok(s) => Some(s.to_string()),
                    Outcome::Err(Refused::Empty) => None,
                    Outcome::Err(e) => panic!("{text:?} at {limit}: {e:?}"),
                };
                assert_eq!(got, reference(text, limit, prefix), "{text:?} at {limit} with {prefix:?}");
                if let Some(s) = got {
                    assert!(s.len() <= limit, "{s:?} is within {limit}");
                    assert!(
                        s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                        "{s:?} holds only what a slug may"
                    );
                    assert!(!s.starts_with('_') && !s.ends_with('_') && !s.contains("__"), "{s:?}");
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 100_000, "the law ran over {checked} cases");
}

#[test]
fn the_readme_example_says_what_it_does() {
    // The README's block is `ignore`, since a doctest cannot say which features it needs, so
    // its assertions are carried here.
    let table = Table::new(&[('ä', "a"), ('ö', "o")]);
    let id = Slug::<Snake, _>::new(table, 60, Prefix::new("t")).unwrap();
    let mut out = [0u8; 60];

    assert_eq!(id.write("Käyttäjän asetukset", &mut out).unwrap(), "kayttajan_asetukset");
    assert_eq!(id.write("2 tests time out", &mut out).unwrap(), "t_2_tests_time_out");
}
