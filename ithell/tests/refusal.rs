//! `Refusal`'s and `FieldName`'s `Display`, for the cases `tests/write.rs`
//! cannot reach through SurrealDB: a `unique_together` of three fields, and
//! a `UNIQUE` index Ithell did not make, whose fields it does not know
//! (`ITHELL_DECISIONS.md` BD 2, BE 1; `REFUSAL_PLAN.md`).

use googletest::prelude::*;
use ithell::{FieldName, Refusal};

fn field(model_name: &str, named: &str, renamed: Option<&str>) -> FieldName {
    FieldName {
        model_name: model_name.to_string(),
        named: named.to_string(),
        renamed: renamed.map(str::to_string),
    }
}

#[gtest]
fn a_field_name_is_model_dot_field() {
    expect_that!(
        field("Person", "name", None).to_string(),
        eq("`Person.name`")
    );
}

#[gtest]
fn a_renamed_field_name_says_what_the_table_calls_it() {
    expect_that!(
        field("Person", "nickname", Some("label")).to_string(),
        eq("`Person.nickname` (renamed to `label` in the table)")
    );
}

#[gtest]
fn three_fields_unique_together_are_joined_with_commas_then_and() {
    let refusal = Refusal::Unique {
        model_name: "Triple".to_string(),
        index_name: "uq_triple_a_b_c".to_string(),
        field_names: vec![
            field("Triple", "a", None),
            field("Triple", "b", Some("bee")),
            field("Triple", "c", None),
        ],
        existing_id: "triple:t1".to_string(),
    };
    expect_that!(
        refusal.to_string(),
        eq(
            "Another `Triple` (`triple:t1`) already has these values in fields `Triple.a`, \
            `Triple.b` (renamed to `bee` in the table) and `Triple.c`"
        )
    );
}

#[gtest]
fn an_index_ithell_did_not_make_is_named_instead_of_its_fields() {
    let refusal = Refusal::Unique {
        model_name: "Person".to_string(),
        index_name: "by_hand".to_string(),
        field_names: Vec::new(),
        existing_id: "person:ada".to_string(),
    };
    expect_that!(
        refusal.to_string(),
        eq("Another `Person` (`person:ada`) already has these values in index `by_hand`")
    );
}
