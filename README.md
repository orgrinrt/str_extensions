# `str_extensions`

> String extension methods, each behind a feature flag so you only carry what you use.

`str_extensions` adds methods to `str` and `AsRef<str>`, in groups that each sit behind a feature. The case conversions work for anything that is `AsRef<str>`, so `String`, `Cow<str>` and `&str` all have them, and they segment the input with [`word_bounds`](https://github.com/orgrinrt/word_bounds) and don't look for one separator each, which means an input in any naming convention converts to any other. Acronyms stay whole, so `JSONResponse` gives `json_response`, digits bound a word of their own, and a segment with no letter or digit is dropped since a leading underscore is a separator and not a word.

## Usage

Not published to crates.io yet, so it is a git dependency for now.

```toml
[dependencies]
str_extensions = { git = "https://github.com/orgrinrt/str_extensions", branch = "dev" }
```

```rust
use std::borrow::Cow;
use str_extensions::prelude::*;

let ty: Cow<str> = "user profile settings".to_pascal_case();
assert_eq!(ty, "UserProfileSettings");

let field: Cow<str> = "UserProfileSettings".to_snake_case();
assert_eq!(field, "user_profile_settings");

let flag: Cow<str> = "UserProfileSettings".to_kebab_case();
assert_eq!(flag, "user-profile-settings");

let js: Cow<str> = "user_profile_settings".to_camel_case();
assert_eq!(js, "userProfileSettings");

let label: Cow<str> = "user_profile_settings".to_title_case();
assert_eq!(label, "User Profile Settings");

let prose: Cow<str> = "UserProfileSettings".to_human_readable();
assert_eq!(prose, "user profile settings");
```

The groups are `CaseConversions` with `to_snake_case`, `to_camel_case`, `to_pascal_case`, `to_kebab_case`, `to_title_case` and `to_human_readable`, `StringBuilding` with `append`, `prepend`, `concat` and `join`, and `TypeCoercion` with `as_cow`, `into_arc` and `to_arc`. The building methods are naive and build a new `String` per call, and `to_arc` is one allocation where `into_arc` is two, so prefer it unless the contents need to be mutable later. The coercion surface isn't settled. Names follow the rust api guidelines, `as_` is free, `to_` is expensive and `into_` varies.

```rust,ignore
use str_extensions::prelude::*;

assert_eq!("app".append(".toml"), "app.toml");
assert_eq!(".toml".prepend("app"), "app.toml");
assert_eq!("a".join(&["b", "c"], ", "), "a, b, c");
```

That block is `ignore` because a doctest compiles under whichever selection `cargo test --doc` ran with and can't say which features it needs. The building methods are checked in `tests/building.rs`, and `tests/feature_matrix.rs` runs the doc suite under every selection named here.

## Features

Segmentation is `word_bounds`, which every case conversion turns on through `words`. `use_regex` and `use_fancy_regex` turn it on and pick its backend, and `optimize_for_cpu` and `optimize_for_memory` are passed to it where it's on, with `Charwalk` the default implementation regardless of which are compiled in. Each flag under `full_building` selects its own method, so a build asking for `append` alone gets `append` alone.

The crate is `no_std` whatever the features, and the methods that hand back something owned take it from `alloc`. `no_std` carries the same to `word_bounds`, and `no_alloc` implies it and adds `write_case`, which writes the converted text into storage the caller lends and allocates nothing, while keeping the allocating conversions. `no_std` can't be combined with `use_regex` or `use_fancy_regex`, because their backends need std, and the build refuses that and doesn't quietly swap in the character walker, which would give different words from the same input. `use_regex` is in the default set, so a `no_std` consumer turns the defaults off, and if the refusal shows up unasked, a sibling crate enabled a feature, and `cargo tree -e features` says which.

```bash
cargo add str_extensions --no-default-features --features no_std,full_format
```

```rust,ignore
use str_extensions::casing::{Snake, Title};
use str_extensions::lending::write_case;

let mut out = [0u8; 64];

assert_eq!(write_case::<Snake, _>("someHTTPRequest_id", &mut out).unwrap(), "some_http_request_id");
assert_eq!(write_case::<Title, _>("someHTTPRequest_id", &mut out).unwrap(), "Some Http Request Id");
```

The case is a type from `casing`, `Snake`, `Camel`, `Pascal`, `Kebab`, `HumanReadable` or `Title`, so which one you get is settled where the call is written. A lend that is too small refuses and says how much was wanted against how much there was.

`slug` and `edit_distance` need neither std nor alloc, and with only those on the crate links neither and doesn't take `word_bounds` either. A slug is a separated case, `Snake` or `Kebab`, over the ASCII letters and digits of a text: anything else is one separator, the ends carry none, it's cut at a word to the limit you give, and a prefix goes in front of one that would start with a digit. What a character outside ASCII becomes is up to you, through a table you lend, and one with no entry separates. A text with nothing to slug is refused.

```rust,ignore
use str_extensions::casing::Snake;
use str_extensions::slug::{Prefix, Slug, Table};

let table = Table::new(&[('ä', "a"), ('ö', "o")]);
let id = Slug::<Snake, _>::new(table, 60, Prefix::new("t")).unwrap();
let mut out = [0u8; 60];

assert_eq!(id.write("Käyttäjän asetukset", &mut out).unwrap(), "kayttajan_asetukset");
assert_eq!(id.write("2 tests time out", &mut out).unwrap(), "t_2_tests_time_out");
```

The edit distance counts a swap of two neighbours as one edit, over characters, in rows you lend. `rows_for` says how many, and is a `const fn`, so a fixed array sizes itself with it. `within` answers only up to a bound and says when a pair is further than that, which is what a near-miss suggestion wants and is cheaper than the whole distance.

```rust,ignore
use str_extensions::distance::{rows_for, within};
use str_extensions::Maybe;

let mut rows = [0usize; rows_for(1)];
assert!(within("dsik", "disk", 1, &mut rows).unwrap() == Maybe::Is(1));
```

`cargo run --example case_conversions` converts one input in all six cases, and `no_allocator_at_all` is a code generator with no allocator anywhere, using `word_bounds`, this crate's sink and notko's lending contract.

## License

> The project is licensed under the **Mozilla Public License 2.0**.

`SPDX-License-Identifier: MPL-2.0`

> You can check out the full license [here](https://github.com/orgrinrt/str_extensions/blob/dev/LICENSE)
