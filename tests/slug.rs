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
    let t = Prefix::new("t_").expect("a prefix starting with a letter");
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
    let t = Prefix::new("t_").unwrap();
    let slug = Slug::<Snake, _>::new(NoTable, 6, Maybe::Is(t)).unwrap();
    let mut out = [0u8; 64];
    assert_eq!(slug.write("123 456", &mut out).unwrap(), "t_123");
}

#[test]
fn a_prefix_has_to_be_a_slug_that_starts_with_a_letter() {
    for bad in ["", "_t", "T_", "1_", "t 1", "tä_"] {
        assert!(Prefix::new(bad).isnt(), "{bad:?} is not a prefix");
    }
    for good in ["t_", "t", "id-", "x1_"] {
        assert!(Prefix::new(good).is(), "{good:?} is a prefix");
    }
}

#[test]
fn a_limit_the_prefix_and_one_character_do_not_fit_in_is_refused() {
    let t = Prefix::new("t_").unwrap();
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
    let t = Prefix::new("t_").unwrap();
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
fn an_ascii_title_slugs_to_what_a_registry_id_rule_drafts_today() {
    // What the id rule this was written for gives on titles of the shape it is handed:
    // ASCII prose, lowercase, underscores, cut at a word at 60, `t_` in front of a digit.
    let t = Prefix::new("t_").unwrap();
    let slug = Slug::<Snake, _>::new(NoTable, 60, Maybe::Is(t)).unwrap();
    let mut out = [0u8; 64];
    for (title, id) in [
        (
            "Hierarchical namespaced ids for tickets and registry rows",
            "hierarchical_namespaced_ids_for_tickets_and_registry_rows",
        ),
        ("idea: the stand-up reads the trunk", "idea_the_stand_up_reads_the_trunk"),
        ("3 tests time out on dev", "t_3_tests_time_out_on_dev"),
        (
            "stand-up reads the trunk 'name' out of a brief that says '(trunk name, whether it is",
            "stand_up_reads_the_trunk_name_out_of_a_brief_that_says_trunk",
        ),
    ] {
        assert_eq!(slug.write(title, &mut out).unwrap(), id, "{title:?}");
    }
}

#[test]
fn the_readme_example_says_what_it_does() {
    // The README's block is `ignore`, since a doctest cannot say which features it needs, so
    // its assertions are carried here.
    let table = Table::new(&[('ä', "a"), ('ö', "o")]);
    let id = Slug::<Snake, _>::new(table, 60, Prefix::new("t_")).unwrap();
    let mut out = [0u8; 60];

    assert_eq!(id.write("Käyttäjän asetukset", &mut out).unwrap(), "kayttajan_asetukset");
    assert_eq!(id.write("2 tests time out", &mut out).unwrap(), "t_2_tests_time_out");
}
