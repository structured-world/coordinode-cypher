//! A word of the language used as a name, and a name written in backticks: the
//! place in the statement decides which it is, and both spellings of a name
//! reach the AST as the same one.

use super::*;

/// The items a statement's RETURN or WITH projects, by the first of them.
fn projected(input: &str) -> (bool, Vec<ReturnItem>) {
    parse_ok(input)
        .clauses
        .into_iter()
        .find_map(|clause| match clause {
            Clause::Return(clause) => Some((clause.distinct, clause.items)),
            Clause::With(clause) => Some((clause.distinct, clause.items)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{input}: nothing is projected"))
}

/// The one expression `RETURN <text>` returns, which takes no alias.
fn returned(text: &str) -> Expr {
    let (distinct, items) = projected(&format!("RETURN {text}"));
    assert!(!distinct, "{text}");
    match <[ReturnItem; 1]>::try_from(items) {
        Ok([ReturnItem { expr, alias: None }]) => expr,
        other => panic!("{text}: expected one item without an alias, got {other:?}"),
    }
}

fn only(input: &str) -> Clause {
    match <[Clause; 1]>::try_from(parse_ok(input).clauses) {
        Ok([clause]) => clause,
        Err(clauses) => panic!("{input}: expected one clause, got {clauses:?}"),
    }
}

fn var(name: &str) -> Expr {
    Expr::Variable(name.into())
}

fn prop(expr: Expr, name: &str) -> Expr {
    Expr::PropertyAccess {
        expr: Box::new(expr),
        property: name.into(),
    }
}

fn int(value: i64) -> Expr {
    Expr::Literal(Value::Int(value))
}

fn case(operand: Option<Expr>, branches: Vec<(Expr, Expr)>, otherwise: Option<Expr>) -> Expr {
    Expr::Case {
        operand: operand.map(Box::new),
        when_clauses: branches,
        else_clause: otherwise.map(Box::new),
    }
}

/// Every word that used to be refused as a name, in lower, upper and mixed
/// case. A few more that a clause starts or continues with stand beside them.
const WORDS: &[&str] = &[
    "match",
    "OPTIONAL",
    "Where",
    "return",
    "WITH",
    "Unwind",
    "order",
    "SKIP",
    "Limit",
    "as",
    "AND",
    "Or",
    "xor",
    "NOT",
    "In",
    "null",
    "TRUE",
    "False",
    "is",
    "STARTS",
    "Ends",
    "contains",
    "DISTINCT",
    "By",
    "asc",
    "ASCENDING",
    "Desc",
    "descending",
    "OF",
    "Timestamp",
    "case",
    "WHEN",
    "Then",
    "else",
    "END",
    "Create",
    "merge",
    "DELETE",
    "Detach",
    "set",
    "REMOVE",
    "On",
    "upsert",
    "CALL",
    "Yield",
    "alter",
    "LABEL",
    "Schema",
    "union",
    "FOREACH",
    "for",
    "IF",
    "Exists",
    "count",
    "ALL",
    "any",
    "Reduce",
    "require",
    "KEY",
    "index",
];

/// Where only a name can stand, every word is one and keeps its spelling.
#[test]
fn every_word_names_labels_types_properties_keys_parameters_and_aliases() {
    for word in WORDS {
        let q = parse_ok(&format!(
            "MATCH (n:{word} {{{word}: ${word}}})-[:{word}]->() RETURN n.{word}.{word} AS {word}"
        ));
        let Clause::Match(m) = &q.clauses[0] else {
            panic!("{word}: {q:?}");
        };
        let [
            PatternElement::Node(node),
            PatternElement::Relationship(rel),
            _,
        ] = m.patterns[0].elements.as_slice()
        else {
            panic!("{word}: {m:?}");
        };
        let name = (*word).to_string();
        assert_eq!(node.labels, [name.as_str()]);
        assert_eq!(
            node.properties,
            [(name.clone(), Expr::Parameter(name.clone()))]
        );
        assert_eq!(rel.rel_types, [name.as_str()]);
        let Clause::Return(projection) = &q.clauses[1] else {
            panic!("{word}: {q:?}");
        };
        assert_eq!(
            projection.items,
            [ReturnItem {
                expr: prop(prop(var("n"), word), word),
                alias: Some(name.clone()),
            }]
        );

        assert_eq!(
            returned(&format!("{{{word}: 1}}")),
            Expr::MapLiteral(vec![(name.clone(), int(1))])
        );
        assert_eq!(
            returned(&format!("n {{.{word}, {word}: 1}}")),
            Expr::MapProjection {
                expr: Box::new(var("n")),
                items: vec![
                    MapProjectionItem::Property(name.clone()),
                    MapProjectionItem::Computed(name, int(1)),
                ],
            }
        );
    }
}

/// A word names a variable wherever it is bound, and in backticks wherever it
/// is read, whatever it means bare.
#[test]
fn every_word_names_a_variable() {
    for word in WORDS {
        let q = parse_ok(&format!(
            "MATCH ({word}) WITH `{word}` AS n UNWIND [1] AS {word} RETURN `{word}`"
        ));
        let Clause::Match(m) = &q.clauses[0] else {
            panic!("{word}: {q:?}");
        };
        let PatternElement::Node(node) = &m.patterns[0].elements[0] else {
            panic!("{word}: {m:?}");
        };
        assert_eq!(node.variable.as_deref(), Some(*word));
        assert!(matches!(&q.clauses[2], Clause::Unwind(u) if u.variable == *word));
        assert!(matches!(&q.clauses[3], Clause::Return(r) if r.items[0].expr == var(word)));
    }
}

/// The columns a procedure yields are used under their own names after it.
#[test]
fn a_yielded_keyword_is_returned_and_carried_through_with() {
    let q = parse_ok(
        "CALL db.labels() YIELD label WITH label AS order WHERE order <> 'x' \
         RETURN order ORDER BY order DESC SKIP 1 LIMIT 2",
    );
    let Clause::Call(call) = &q.clauses[0] else {
        panic!("{q:?}");
    };
    assert!(matches!(
        &call.yields,
        Some(CallYield::Items { items, filter: None }) if items[0].binding() == "label"
    ));
    let Clause::With(with) = &q.clauses[1] else {
        panic!("{q:?}");
    };
    assert_eq!(with.items[0].expr, var("label"));
    assert_eq!(with.items[0].alias.as_deref(), Some("order"));
    let Clause::Return(projection) = &q.clauses[2] else {
        panic!("{q:?}");
    };
    assert_eq!(projection.items[0].expr, var("order"));
    assert_eq!(
        q.clauses[3..],
        [
            Clause::OrderBy(vec![SortItem {
                expr: var("order"),
                ascending: false
            }]),
            Clause::Skip(int(1)),
            Clause::Limit(int(2)),
        ]
    );
}

/// The words of CASE are its own where the construct can stand, and names
/// after a dot or in backticks.
#[test]
fn case_reads_its_own_words_before_names() {
    let n = |name: &str| prop(var("n"), name);
    assert_eq!(
        returned("CASE WHEN n.when THEN n.end ELSE 0 END"),
        case(None, vec![(n("when"), n("end"))], Some(int(0)))
    );
    assert_eq!(
        returned("CASE n.when WHEN 1 THEN n.end END"),
        case(Some(n("when")), vec![(int(1), n("end"))], None)
    );
    assert_eq!(
        returned("case When n.Then tHEN n.ELSE else n.case eND"),
        case(None, vec![(n("Then"), n("ELSE"))], Some(n("case")))
    );
    // A variable named `when` as the operand: no branch can start there.
    assert_eq!(
        returned("CASE when WHEN 1 THEN 2 END"),
        case(Some(var("when")), vec![(int(1), int(2))], None)
    );
    assert_eq!(
        returned("CASE `when` WHEN 1 THEN `end` END"),
        case(Some(var("when")), vec![(int(1), var("end"))], None)
    );
    // Not the word WHEN.
    assert_eq!(
        returned("CASE when2 WHEN 1 THEN 2 END"),
        case(Some(var("when2")), vec![(int(1), int(2))], None)
    );
    // An operand in brackets is no call of a function named CASE.
    assert_eq!(
        returned("CASE (n.when) WHEN 1 THEN 2 END"),
        case(Some(n("when")), vec![(int(1), int(2))], None)
    );
    assert_eq!(
        returned("CASE WHEN (n.when) THEN 2 END"),
        case(None, vec![(n("when"), int(2))], None)
    );
}

/// `true`, `false` and `null` are values where a value can stand.
#[test]
fn a_bare_literal_is_a_value_and_a_quoted_one_a_name() {
    let q = parse_ok("WITH 7 AS `true` RETURN `true`, true, FALSE, Null, truely");
    assert!(
        matches!(&q.clauses[0], Clause::With(w) if w.items[0].alias.as_deref() == Some("true"))
    );
    let Clause::Return(projection) = &q.clauses[1] else {
        panic!("{q:?}");
    };
    let exprs: Vec<&Expr> = projection.items.iter().map(|item| &item.expr).collect();
    assert_eq!(
        exprs,
        [
            &var("true"),
            &Expr::Literal(Value::Bool(true)),
            &Expr::Literal(Value::Bool(false)),
            &Expr::Literal(Value::Null),
            &var("truely"),
        ]
    );
    // The list of one test, not a comprehension over a variable `true`.
    assert_eq!(
        returned("[true IN n.xs]"),
        Expr::List(vec![Expr::In {
            expr: Box::new(Expr::Literal(Value::Bool(true))),
            list: Box::new(prop(var("n"), "xs")),
        }])
    );
    assert!(matches!(
        returned("[`true` IN n.xs]"),
        Expr::ListComprehension { var, .. } if var == "true"
    ));
}

/// Operators and clause words after an expression stay what they are, with a
/// property of the same name right before them.
#[test]
fn operators_and_clauses_follow_a_keyword_property() {
    assert_eq!(
        returned("n.is IS NOT NULL"),
        Expr::IsNull {
            expr: Box::new(prop(var("n"), "is")),
            negated: true
        }
    );
    assert_eq!(
        returned("n.and AND NOT n.not"),
        Expr::BinaryOp {
            left: Box::new(prop(var("n"), "and")),
            op: BinaryOperator::And,
            right: Box::new(Expr::UnaryOp {
                op: UnaryOperator::Not,
                expr: Box::new(prop(var("n"), "not")),
            }),
        }
    );
    let q = parse_ok(
        "MATCH (n) WHERE n.where STARTS WITH 'a' RETURN DISTINCT n.order \
         ORDER BY n.by DESC LIMIT 3",
    );
    let [
        Clause::Match(m),
        Clause::Return(r),
        Clause::OrderBy(items),
        Clause::Limit(limit),
    ] = q.clauses.as_slice()
    else {
        panic!("unexpected clauses: {:?}", q.clauses)
    };
    assert_eq!(
        m.where_clause,
        Some(Expr::StringMatch {
            expr: Box::new(prop(var("n"), "where")),
            op: StringOp::StartsWith,
            pattern: Box::new(Expr::Literal(Value::String("a".into()))),
        })
    );
    assert!(r.distinct);
    assert_eq!(r.items[0].expr, prop(var("n"), "order"));
    assert_eq!(items[0].expr, prop(var("n"), "by"));
    assert!(!items[0].ascending);
    assert_eq!(*limit, int(3));
}

/// NOT and DISTINCT are the keywords whenever an operand follows, bracketed or
/// not, and names when none does.
#[test]
fn not_and_distinct_are_names_only_without_an_operand() {
    let not = |expr: Expr| Expr::UnaryOp {
        op: UnaryOperator::Not,
        expr: Box::new(expr),
    };
    assert_eq!(returned("NOT (a)"), not(var("a")));
    assert_eq!(returned("not [a][0]"), not(returned("[a][0]")));
    assert_eq!(returned("not.x"), prop(var("not"), "x"));
    assert_eq!(returned("`not`"), var("not"));

    for (text, distinct, expr) in [
        ("DISTINCT a", true, var("a")),
        ("DISTINCT (a)", true, var("a")),
        ("distinct [a]", true, Expr::List(vec![var("a")])),
        ("distinct", false, var("distinct")),
        ("distinct.x", false, prop(var("distinct"), "x")),
        ("DISTINCT distinct", true, var("distinct")),
        ("`distinct`", false, var("distinct")),
    ] {
        for clause in ["RETURN", "WITH"] {
            let (was_distinct, items) = projected(&format!("{clause} {text}"));
            assert_eq!(was_distinct, distinct, "{clause} {text}");
            assert_eq!(items.len(), 1, "{clause} {text}");
            assert_eq!(items[0].expr, expr, "{clause} {text}");
        }
        assert_eq!(
            returned(&format!("count({text})")),
            Expr::FunctionCall {
                name: "count".into(),
                args: vec![expr],
                distinct,
            },
            "count({text})"
        );
    }
}

/// `AS OF TIMESTAMP` after an item is the time-travel clause; `AS of` names it.
#[test]
fn a_time_travel_clause_is_no_alias() {
    let q = parse_ok("MATCH (n) RETURN n AS OF TIMESTAMP 5");
    assert!(matches!(&q.clauses[1], Clause::Return(r) if r.items[0].alias.is_none()));
    assert_eq!(q.clauses[2], Clause::AsOfTimestamp(int(5)));
    let (_, items) = projected("RETURN n AS of");
    assert_eq!(items[0].alias.as_deref(), Some("of"));
}

/// What was incomplete before stays a syntax error: no word fills the gap.
#[test]
fn an_incomplete_construct_stays_a_syntax_error() {
    for input in [
        "RETURN CASE WHEN a THEN END",
        "RETURN CASE WHEN a 1 END",
        "RETURN CASE WHEN a THEN 1",
        "RETURN CASE WHEN THEN 1 END",
        "RETURN CASE n.when THEN 1 END",
        "RETURN n.",
        "RETURN n. ORDER BY x",
        "MATCH (n) WHERE n. RETURN n",
        "MATCH (n) WHERE n.x = AND n.y = 1 RETURN n",
        "RETURN a, ORDER BY x",
        "MATCH RETURN n",
        "MATCH (n:) RETURN n",
        "WITH RETURN n",
        "RETURN n AS",
        "RETURN $",
        "RETURN `n",
        "RETURN n.`when",
        "RETURN ``",
        "MATCH (n:`Return) RETURN n",
        "CREATE INDEX match ON :Return(order",
    ] {
        assert!(
            matches!(parse_err(input), ParseError::Syntax { .. }),
            "{input}"
        );
    }
}

/// Brackets behind a keyword are read once, so nesting them stays linear in
/// their number. Read as a keyword's operand and as a call's arguments, each
/// level would double the work and these would never end.
#[test]
fn nested_keyword_brackets_are_read_once() {
    // The unoptimized PEG needs more than libtest's stack at this depth.
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(check_nested_brackets)
        .expect("start deep parser test")
        .join()
        .expect("parse nested constructs");
}

fn check_nested_brackets() {
    const DEPTH: usize = 40;
    for (open, close) in [
        ("NOT (", ")"),
        ("CASE WHEN (", ") THEN 1 END"),
        ("CASE (", ") WHEN 1 THEN 1 END"),
        ("count(DISTINCT (", "))"),
    ] {
        let nested = |innermost: &str| {
            format!(
                "RETURN {}{innermost}{}",
                open.repeat(DEPTH),
                close.repeat(DEPTH)
            )
        };
        parse_ok(&nested("a"));
        assert!(
            matches!(parse_err(&nested("a b")), ParseError::Syntax { .. }),
            "{open}"
        );
    }
}

/// A definition and what drops, alters or refers to it take one name from
/// either spelling.
#[test]
fn definitions_hold_names_without_their_quotes() {
    let Clause::CreateNodeType(node) =
        only("CREATE NODE TYPE `A B` IMPLIES (`C.D`, Set) WITH (`or der`: INT)")
    else {
        panic!("a node type");
    };
    assert_eq!(node.name, "A B");
    assert_eq!(node.implies, ["C.D", "Set"]);
    assert_eq!(node.properties[0].name, "or der");

    let Clause::CreateEdgeType(edge) =
        only("CREATE EDGE TYPE `A B` WITH (`k`: STRING NOT NULL) DISCRIMINATED BY (k)")
    else {
        panic!("an edge type");
    };
    assert_eq!(
        (edge.name.as_str(), edge.properties[0].name.as_str()),
        ("A B", "k")
    );
    assert_eq!(edge.discriminated_by.as_deref(), Some("k"));
    assert!(matches!(
        only("CREATE EDGE TYPE T WITH (k: STRING NOT NULL) DISCRIMINATED BY (`k`)"),
        Clause::CreateEdgeType(edge) if edge.discriminated_by.as_deref() == Some("k")
    ));

    assert!(matches!(only("CREATE LABEL `A B` AUXILIARY"),
        Clause::CreateNodeType(node) if node.auxiliary && node.name == "A B"));
    assert!(matches!(only("ALTER LABEL `A B` SET SCHEMA STRICT"),
        Clause::AlterLabel(alter) if alter.label == "A B"));
    assert!(matches!(only("ALTER NODE TYPE `A B` SET IMPLIES (`C.D`)"),
        Clause::AlterNodeTypeImplies(alter) if alter.label == "A B" && alter.implies == ["C.D"]));

    let Clause::CreateTable(table) =
        only("CREATE TABLE `Set` (`primary` INT PRIMARY KEY, on TIMESTAMP)")
    else {
        panic!("a table");
    };
    assert_eq!(table.name, "Set");
    let columns: Vec<_> = table
        .columns
        .iter()
        .map(|c| (c.name.as_str(), c.type_name.as_str(), c.primary_key))
        .collect();
    assert_eq!(
        columns,
        [("primary", "INT", true), ("on", "TIMESTAMP", false)]
    );
    assert!(matches!(only("DROP TABLE `Set`"), Clause::DropTable(drop) if drop.name == "Set"));
}

/// Every kind of index and constraint, by both spellings of each name.
#[test]
fn indexes_and_constraints_hold_names_without_their_quotes() {
    let Clause::CreateIndex(index) =
        only("CREATE INDEX `match` ON :`Return`(`order`) ON DUPLICATE RENAME `end`")
    else {
        panic!("an index");
    };
    assert_eq!(
        (
            index.name.as_str(),
            index.label.as_str(),
            index.property.as_str()
        ),
        ("match", "Return", "order")
    );
    assert_eq!(index.on_duplicate_rename.as_deref(), Some("end"));
    assert!(
        matches!(only("CREATE INDEX match ON :Return(order)"), Clause::CreateIndex(bare)
        if (&bare.name, &bare.label, &bare.property)
            == (&index.name, &index.label, &index.property))
    );
    assert!(matches!(only("DROP INDEX `match`"), Clause::DropIndex(drop) if drop.name == "match"));
    assert!(matches!(only("REINDEX `match`"), Clause::Reindex(clause) if clause.name == "match"));

    let Clause::CreateTextIndex(text) =
        only("CREATE TEXT INDEX `a b` ON :`C D` {`e f`: {analyzer: \"english\"}}")
    else {
        panic!("a text index");
    };
    assert_eq!((text.name.as_str(), text.label.as_str()), ("a b", "C D"));
    assert_eq!(text.fields[0].property, "e f");
    assert!(matches!(only("CREATE TEXT INDEX t ON :L(`e f`)"),
        Clause::CreateTextIndex(text) if text.fields[0].property == "e f"));
    assert!(matches!(only("DROP TEXT INDEX `a b`"),
        Clause::DropTextIndex(drop) if drop.name == "a b"));

    assert!(
        matches!(only("CREATE ENCRYPTED INDEX `a b` ON :`C D`(`e f`)"),
        Clause::CreateEncryptedIndex(e)
            if (e.name.as_str(), e.label.as_str(), e.property.as_str()) == ("a b", "C D", "e f"))
    );
    assert!(matches!(only("DROP ENCRYPTED INDEX `a b`"),
        Clause::DropEncryptedIndex(drop) if drop.name == "a b"));

    assert!(matches!(
        only("CREATE VECTOR INDEX `a b` ON :`C D`(`e f`) OPTIONS {`metric`: \"cosine\"}"),
        Clause::CreateVectorIndex(v)
            if (v.name.as_str(), v.label.as_str(), v.property.as_str()) == ("a b", "C D", "e f")
                && v.metric.as_deref() == Some("cosine")));
    assert!(matches!(only("DROP VECTOR INDEX `a b`"),
        Clause::DropVectorIndex(drop) if drop.name == "a b"));

    // The pattern's variable is one name in both spellings too.
    let Clause::CreateConstraint(constraint) =
        only("CREATE CONSTRAINT `if` FOR (`n`:`Return`) REQUIRE (n.`order`, `n`.end) IS NODE KEY")
    else {
        panic!("a constraint");
    };
    assert_eq!(constraint.name.as_deref(), Some("if"));
    assert_eq!(constraint.label, "Return");
    assert_eq!(constraint.properties, ["order", "end"]);
    assert!(matches!(only("DROP CONSTRAINT `if`"),
        Clause::DropConstraint(drop) if drop.name == "if"));
    for (text, name, guarded) in [
        ("", None, false),
        ("IF NOT EXISTS", None, true),
        ("if", Some("if"), false),
        ("for", Some("for"), false),
        ("if IF NOT EXISTS", Some("if"), true),
    ] {
        let statement = format!("CREATE CONSTRAINT {text} FOR (n:L) REQUIRE n.p IS UNIQUE");
        assert!(
            matches!(only(&statement), Clause::CreateConstraint(c)
                if c.name.as_deref() == name && c.if_not_exists == guarded),
            "{statement}"
        );
    }
}

/// The triggers, loops and graph rewrites that name variables of their own.
#[test]
fn triggers_loops_and_rewrites_hold_names_without_their_quotes() {
    let Clause::CreateTrigger(trigger) =
        only("CREATE TRIGGER `a b` ON :`C D` CREATE AFTER COMMIT EXECUTE CREATE (:Log)")
    else {
        panic!("a trigger");
    };
    assert_eq!(trigger.name, "a b");
    assert_eq!(trigger.target, TriggerTarget::Label("C D".into()));
    assert!(matches!(
        only("CREATE TRIGGER t ON [:`C D`] CREATE AFTER COMMIT EXECUTE CREATE (:Log)"),
        Clause::CreateTrigger(t) if t.target == TriggerTarget::EdgeType("C D".into())));
    assert!(matches!(only("ALTER TRIGGER `a b` DISABLE"),
        Clause::AlterTrigger(alter) if alter.name == "a b"));
    assert!(matches!(only("DROP TRIGGER `a b`"),
        Clause::DropTrigger(drop) if drop.name == "a b"));

    assert!(
        matches!(only("FOREACH (`x y` IN [1] | CREATE (:L {p: `x y`}))"),
        Clause::Foreach(each) if each.variable == "x y")
    );

    let last = |input: &str| {
        parse_ok(input)
            .clauses
            .into_iter()
            .find(|clause| !matches!(clause, Clause::Match(_)))
            .unwrap_or_else(|| panic!("{input}: no clause after MATCH"))
    };
    // Written two ways, the same variables: the checks between them must hold.
    let Clause::MergeNodes(merge) =
        last("MATCH (a), (b) MERGE NODES (`a`, b) INTO a TRANSFER EDGES FROM `b` TO `a`")
    else {
        panic!("a merge of nodes");
    };
    assert_eq!((merge.source_a.as_str(), merge.target.as_str()), ("a", "a"));
    assert_eq!(
        merge.transfer_edges,
        Some(TransferEdgesEndpoints {
            src: "b".into(),
            dst: "a".into()
        })
    );
    assert!(matches!(
        parse_err("MATCH (a) MERGE NODES (a, `a`) INTO a"),
        ParseError::Invalid(_)
    ));
    assert!(matches!(last("MATCH (a) CLONE NODE `a` AS `b c`"),
        Clause::CloneNode(clone) if clone.source == "a" && clone.target == "b c"));
    assert!(matches!(
        parse_err("MATCH (a) CLONE NODE a AS `a`"),
        ParseError::Invalid(_)
    ));
    assert!(matches!(last("MATCH (n) RETYPE NODE `n` TO `C D`"),
        Clause::RetypeNode(retype) if retype.variable == "n" && retype.label == "C D"));
    assert!(
        matches!(last("MATCH (a), (b) REDIRECT EDGES FROM `a` TO `b`"),
        Clause::RedirectEdges(redirect) if redirect.source == "a" && redirect.target == "b")
    );

    let q = parse_ok("MATCH `p q` = (a)-[:R]->(b) RETURN `p q`");
    assert!(matches!(&q.clauses[0], Clause::Match(m)
        if m.patterns[0].path_variable.as_deref() == Some("p q")));
}

/// A dot in backticks is part of the one name, not a step into a map.
#[test]
fn a_quoted_dot_stays_inside_its_segment() {
    assert_eq!(returned("n.`a.b`"), prop(var("n"), "a.b"));
    assert_eq!(returned("n.a.b"), prop(prop(var("n"), "a"), "b"));
    assert_eq!(returned("n.`a.b`.`c`"), prop(prop(var("n"), "a.b"), "c"));
}

/// A hint is a hint only in the statement's own text; inside a string, a
/// quoted name or a comment the same characters are content.
#[test]
fn a_hint_inside_quotes_or_a_comment_is_content() {
    const HINT: &str = "/*+ vector_consistency('exact') */";
    let exact = [QueryHint::VectorConsistency(
        crate::syntax::Consistency::Exact,
    )];

    let q = parse_ok("MATCH (n:`a /*+ x */ b`) RETURN n");
    let Clause::Match(m) = &q.clauses[0] else {
        panic!("{q:?}");
    };
    assert!(matches!(&m.patterns[0].elements[0],
        PatternElement::Node(node) if node.labels == ["a /*+ x */ b"]));

    for text in [
        "/*+ vector_build_wait(5) */",
        "it\\'s /*+ x */",
        "\\\\\\' /*+ x */",
    ] {
        let q = parse_ok(&format!("RETURN '{text}' {HINT}"));
        assert_eq!(q.hints, exact, "{text}");
        let Clause::Return(projection) = &q.clauses[0] else {
            panic!("{q:?}");
        };
        let content = text.replace("\\'", "'").replace("\\\\", "\\");
        assert_eq!(
            projection.items[0].expr,
            Expr::Literal(Value::String(content)),
            "{text}"
        );
    }
    for comment in [
        "// /*+ vector_build_wait('5') */ it's\n",
        "/* it's `one /*+ vector_build_wait('5') */",
    ] {
        let q = parse_ok(&format!("{comment} RETURN 1 {HINT}"));
        assert_eq!(q.hints, exact, "{comment}");
    }

    // The text around a hint keeps its place, wide characters included.
    let q = parse_ok(&format!("RETURN 'é' {HINT}, '/' / 2"));
    assert_eq!(q.hints, exact);
    assert!(matches!(&q.clauses[0], Clause::Return(r) if r.items.len() == 2));
    for unclosed in ["RETURN 1 /*+ x", "RETURN 'a /*+ x */", "RETURN `a /*+ x */"] {
        assert!(
            matches!(parse_err(unclosed), ParseError::Syntax { .. }),
            "{unclosed}"
        );
    }
}
