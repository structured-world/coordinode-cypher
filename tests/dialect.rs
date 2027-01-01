use coordinode_cypher::{analyze, parse};

/// The web package runs the same queries and distinguishes syntax from scope errors.
#[test]
fn native_dialect() {
    for case in include_str!("dialect.tsv").lines() {
        let (expected, text) = case.split_once('\t').expect("category and statement");
        let actual = match parse(text) {
            Err(_) => "syntax",
            Ok(query) if !analyze(&query, None).is_empty() => "semantic",
            Ok(_) => "valid",
        };
        assert_eq!(actual, expected, "{text}");
    }
}
