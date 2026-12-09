//! "Did you mean": the rule `form!` uses (formoxus's `suggest.rs`), so the
//! two macros suggest alike: the nearest name within an edit distance of 2.

/// The name in `names` nearest `written`, if one is within 2 edits.
pub(crate) fn nearest<'a>(written: &str, names: &[&'a str]) -> Option<&'a str> {
    names
        .iter()
        .copied()
        .filter(|name| edit_distance(written, name) <= 2)
        .min_by_key(|name| edit_distance(written, name))
}

/// `names` in backticks, as a list in a sentence: `` `a`, `b` and `c` ``.
pub(crate) fn listed(names: &[&str], word: &str) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} {word} {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// Levenshtein distance. Small inputs, so the simple two-row version.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.chars().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use googletest::prelude::*;

    use super::*;

    #[gtest]
    fn a_name_within_two_edits_is_near() {
        expect_that!(nearest("indx", &["index", "assert"]), some(eq("index")));
        expect_that!(nearest("default", &["index", "assert"]), none());
    }

    #[gtest]
    fn names_are_listed_with_the_word() {
        expect_that!(listed(&["a", "b", "c"], "and"), eq("`a`, `b` and `c`"));
        expect_that!(listed(&["a"], "or"), eq("`a`"));
    }
}
