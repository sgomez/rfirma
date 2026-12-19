use std::collections::BTreeSet;

use super::{PageSet, ResolvedPages};

fn pages(pages: impl IntoIterator<Item = u32>) -> ResolvedPages {
    ResolvedPages::Only(pages.into_iter().collect::<BTreeSet<u32>>())
}

fn written(text: &str) -> PageSet {
    PageSet::written(text).unwrap_or_else(|_| panic!("«{text}» se lee"))
}

#[test]
fn resolves_all_to_all_and_a_list_to_itself() {
    assert_eq!(PageSet::All.resolved(3), Ok(ResolvedPages::All));
    assert_eq!(
        PageSet::only([1, 3]).expect("no esta vacio").resolved(3),
        Ok(pages([1, 3]))
    );
}

#[test]
fn orders_and_deduplicates_the_pages_it_is_given() {
    let resolved = PageSet::only([9, 3, 9, 7])
        .expect("no esta vacio")
        .resolved(9)
        .expect("las tres caben");
    assert_eq!(resolved.literal(), "3,7,9");
}

#[test]
fn refuses_to_build_a_set_without_pages() {
    assert_eq!(PageSet::only([]), None);
}

#[test]
fn refuses_a_page_the_document_does_not_have() {
    let refusal = PageSet::only_page(99)
        .resolved(3)
        .expect_err("un documento de tres paginas no tiene la 99");
    assert_eq!(refusal.missing, vec!["99"]);
    assert_eq!(refusal.page_count, 3);
}

#[test]
fn names_every_page_the_document_does_not_have() {
    let refusal = PageSet::only([1, 4, 9])
        .expect("no esta vacio")
        .resolved(3)
        .expect_err("le faltan dos");
    assert_eq!(refusal.missing, vec!["4", "9"]);
}

#[test]
fn refuses_the_page_zero_instead_of_guessing_which_convention_it_meant() {
    assert!(PageSet::only_page(0).resolved(3).is_err());
    assert!(PageSet::written("0").is_err());
}

#[test]
fn refuses_all_when_the_document_has_no_pages() {
    assert!(PageSet::All.resolved(0).is_err());
}

#[test]
fn counts_the_pages_written_from_the_end_against_the_document() {
    for (text, resolved) in [
        ("-1", pages([7])),
        ("-3--1", pages([5, 6, 7])),
        ("2--1", pages(2..=7)),
        ("1-3,-3--1", pages([1, 2, 3, 5, 6, 7])),
        ("1-3", pages([1, 2, 3])),
    ] {
        assert_eq!(written(text).resolved(7), Ok(resolved), "«{text}» en siete");
    }
}

#[test]
fn the_same_written_pages_land_on_other_pages_in_a_longer_document() {
    assert_eq!(written("-1").resolved(12), Ok(pages([12])));
}

#[test]
fn a_range_that_leaves_the_document_even_in_part_does_not_resolve() {
    for (text, page_count, missing) in [("-3--1", 2, "-3--1"), ("2-5", 3, "2-5"), ("1,-9", 4, "-9")]
    {
        let refusal = written(text)
            .resolved(page_count)
            .expect_err("no se recorta");
        assert_eq!(refusal.missing, vec![missing], "«{text}» en {page_count}");
        assert_eq!(refusal.page_count, page_count);
    }
}

#[test]
fn a_range_written_backwards_does_not_resolve() {
    assert!(written("5-3").resolved(7).is_err());
    assert!(written("-1--3").resolved(7).is_err());
}

#[test]
fn reads_all_as_every_page_however_it_is_written() {
    assert_eq!(written("all"), PageSet::All);
    assert_eq!(written(" ALL "), PageSet::All);
}

#[test]
fn refuses_what_is_not_the_page_syntax() {
    for text in [
        "", "a", "--1", "1-", "-", "1,,2", "1 - 3", "-0", "1.5", "append",
    ] {
        assert!(PageSet::written(text).is_err(), "«{text}» no son paginas");
    }
}

#[test]
fn tolerates_spaces_around_the_commas() {
    assert_eq!(written(" 1 , -1 ").resolved(4), Ok(pages([1, 4])));
}

#[test]
fn the_bridge_receives_only_positive_pages() {
    let resolved = written("1-3,-3--1").resolved(7).expect("cabe en siete");
    assert_eq!(resolved.literal(), "1,2,3,5,6,7");
}

#[test]
fn crosses_as_the_word_all_as_the_list_it_names_or_as_written() {
    assert_eq!(
        serde_json::to_value(PageSet::All).expect("deberia serializarse"),
        serde_json::json!("all")
    );
    assert_eq!(
        serde_json::to_value(PageSet::only([3, 1]).expect("no esta vacio"))
            .expect("deberia serializarse"),
        serde_json::json!({ "only": [1, 3] })
    );
    assert_eq!(
        serde_json::to_value(written("-3--1")).expect("deberia serializarse"),
        serde_json::json!({ "relative": "-3--1" })
    );
}

#[test]
fn reads_back_what_it_writes() {
    for pages in [
        PageSet::All,
        PageSet::only_page(3),
        PageSet::only([1, 2, 3]).expect("no esta vacio"),
        written("1-3,-3--1"),
    ] {
        let written = serde_json::to_value(&pages).expect("deberia serializarse");
        assert_eq!(
            serde_json::from_value::<PageSet>(written).expect("deberia leerse"),
            pages
        );
    }
}

#[test]
fn refuses_a_page_set_written_in_a_grammar_it_does_not_speak() {
    for written in [
        serde_json::json!("append"),
        serde_json::json!("1-3"),
        serde_json::json!(0),
        serde_json::json!([1, 3]),
        serde_json::json!({ "relative": "--1" }),
        serde_json::json!({ "relative": "" }),
    ] {
        assert!(
            serde_json::from_value::<PageSet>(written.clone()).is_err(),
            "«{written}» no es un conjunto de paginas"
        );
    }
}

#[test]
fn refuses_an_empty_set_when_the_destination_is_resolved() {
    let empty: PageSet =
        serde_json::from_value(serde_json::json!({ "only": [] })).expect("es json valido");
    assert!(empty.resolved(3).is_err());
}
