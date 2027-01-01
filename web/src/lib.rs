//! Browser bindings. No access to a database or network is required.
#![forbid(unsafe_code)]
use coordinode_cypher::{
    cypher::{self, parser::parse_with_syntax, semantic::analyze_with_bindings},
    function,
};
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn catalog() -> String {
    let functions: Vec<_> = function::catalog().into_iter()
        .map(|entry| json!({"label":entry.name,"detail":entry.signature(),"info":entry.description,"type":"function"})).collect();
    json!(functions).to_string()
}

#[wasm_bindgen]
pub fn inspect(text: &str) -> String {
    let parsed = parse_with_syntax(text, |pairs| {
        pairs
            .flatten()
            .map(|p| {
                let span = p.as_span();
                (format!("{:?}", p.as_rule()), span.start(), span.end())
            })
            .collect::<Vec<_>>()
    });
    match parsed {
        Ok((query, spans)) => {
            let analysis = analyze_with_bindings(&query, None);
            let diagnostics: Vec<_> = analysis.errors.iter().map(ToString::to_string).collect();
            json!({"diagnostics":diagnostics,"bindings":analysis.bindings,"spans":spans})
        }
        Err(cypher::ParseError::Syntax { message, span }) => {
            json!({"error":message,"start":span.start,"end":span.end})
        }
        Err(e) => json!({"error":e.to_string(),"start":0,"end":text.len()}),
    }
    .to_string()
}

#[wasm_bindgen]
pub fn equivalent(before: &str, after: &str) -> bool {
    matches!((cypher::parse(before),cypher::parse(after)), (Ok(a),Ok(b)) if a == b)
}
