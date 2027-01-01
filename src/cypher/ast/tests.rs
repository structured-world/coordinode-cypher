use super::ParameterMap as HashMap;
use super::*;

#[test]
fn substitute_simple_parameter() {
    let mut expr = Expr::Parameter("name".to_string());
    let mut params = HashMap::new();
    params.insert("name".to_string(), Value::String("Alice".to_string()));

    expr.substitute_params(&params);
    assert_eq!(expr, Expr::Literal(Value::String("Alice".to_string())));
}

#[test]
fn substitute_unknown_parameter_unchanged() {
    let mut expr = Expr::Parameter("missing".to_string());
    expr.substitute_params(&HashMap::new());
    assert_eq!(expr, Expr::Parameter("missing".to_string()));
}

#[test]
fn substitute_in_binary_op() {
    let mut expr = Expr::BinaryOp {
        left: Box::new(Expr::Variable("n.age".to_string())),
        op: BinaryOperator::Gt,
        right: Box::new(Expr::Parameter("min_age".to_string())),
    };
    let mut params = HashMap::new();
    params.insert("min_age".to_string(), Value::Int(18));

    expr.substitute_params(&params);

    if let Expr::BinaryOp { right, .. } = &expr {
        assert_eq!(**right, Expr::Literal(Value::Int(18)));
    } else {
        panic!("expected BinaryOp");
    }
}

#[test]
fn substitute_in_function_args() {
    let mut expr = Expr::FunctionCall {
        name: "vector_distance".to_string(),
        args: vec![
            Expr::Variable("n.embedding".to_string()),
            Expr::Parameter("query_vec".to_string()),
        ],
        distinct: false,
    };
    let mut params = HashMap::new();
    params.insert("query_vec".to_string(), Value::Vector(vec![1.0, 0.0]));

    expr.substitute_params(&params);

    if let Expr::FunctionCall { args, .. } = &expr {
        assert_eq!(args[1], Expr::Literal(Value::Vector(vec![1.0, 0.0])));
    } else {
        panic!("expected FunctionCall");
    }
}

#[test]
fn substitute_in_list() {
    let mut expr = Expr::List(vec![
        Expr::Literal(Value::Int(1)),
        Expr::Parameter("val".to_string()),
    ]);
    let mut params = HashMap::new();
    params.insert("val".to_string(), Value::Int(2));

    expr.substitute_params(&params);

    if let Expr::List(items) = &expr {
        assert_eq!(items[1], Expr::Literal(Value::Int(2)));
    } else {
        panic!("expected List");
    }
}

#[test]
fn substitute_nested_deep() {
    // NOT($param > 10)
    let mut expr = Expr::UnaryOp {
        op: UnaryOperator::Not,
        expr: Box::new(Expr::BinaryOp {
            left: Box::new(Expr::Parameter("x".to_string())),
            op: BinaryOperator::Gt,
            right: Box::new(Expr::Literal(Value::Int(10))),
        }),
    };
    let mut params = HashMap::new();
    params.insert("x".to_string(), Value::Int(5));

    expr.substitute_params(&params);

    if let Expr::UnaryOp {
        expr: inner_box, ..
    } = &expr
    {
        if let Expr::BinaryOp { left, .. } = inner_box.as_ref() {
            assert_eq!(**left, Expr::Literal(Value::Int(5)));
        } else {
            panic!("expected BinaryOp inside UnaryOp");
        }
    } else {
        panic!("expected UnaryOp");
    }
}

#[test]
fn substitute_leaves_literals_and_variables_untouched() {
    let mut expr = Expr::Literal(Value::Int(42));
    expr.substitute_params(&HashMap::from([("x".to_string(), Value::Int(99))]));
    assert_eq!(expr, Expr::Literal(Value::Int(42)));

    let mut expr = Expr::Variable("n".to_string());
    expr.substitute_params(&HashMap::from([("n".to_string(), Value::Int(99))]));
    assert_eq!(expr, Expr::Variable("n".to_string()));
}
