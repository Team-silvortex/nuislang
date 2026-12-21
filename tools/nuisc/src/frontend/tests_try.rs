mod async_operands;
mod branches;
mod consumers;
mod operands;

use super::parse_nuis_ast;
use super::parse_nuis_module;
use nuis_semantics::model::{AstExpr, AstStmt, NirStmt};
use std::fs;

fn count_ifs(body: &[NirStmt]) -> usize {
    body.iter().map(count_ifs_in_stmt).sum()
}

fn count_ifs_in_stmt(stmt: &NirStmt) -> usize {
    match stmt {
        NirStmt::If {
            then_body,
            else_body,
            ..
        } => 1 + count_ifs(then_body) + count_ifs(else_body),
        NirStmt::While { body, .. } => count_ifs(body),
        _ => 0,
    }
}

#[test]
fn parses_try_postfix_expression_into_ast() {
    let ast = parse_nuis_ast(
        r#"
        mod cpu Main {
          fn main() -> Result<i64, Error> {
            let value: i64 = fetch()?;
            return Result.Ok(value);
          }
        }
        "#,
    )
    .unwrap();

    assert!(matches!(
        &ast.functions[0].body[0],
        AstStmt::Let {
            value: AstExpr::Try(inner),
            ..
        } if matches!(inner.as_ref(), AstExpr::Call { callee, .. } if callee == "fetch")
    ));
}

#[test]
fn lowers_try_let_into_result_match_propagation() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          enum Error {
            InvalidInput,
          }

          enum Result<T, E> {
            Ok(T),
            Err(E),
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.InvalidInput);
          }

          fn main(seed: i64) -> Result<i64, Error> {
            let value: i64 = fetch(seed)?;
            return Result.Ok(value + 1);
          }
        }
        "#,
    )
    .unwrap();

    let function = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .unwrap();
    assert!(matches!(
        function.body.as_slice(),
        [NirStmt::Let { .. }, NirStmt::If { .. }, NirStmt::Return(_)]
    ));
}

#[test]
fn parses_memory_task_result_control_flow_example_into_nir() {
    let source = fs::read_to_string("../../examples/ns/memory/hello_task_result_control_flow.ns")
        .expect("example source should be readable");

    let module = parse_nuis_module(&source).expect("example source should lower to NIR");
    let choose = module
        .functions
        .iter()
        .find(|function| function.name == "choose")
        .expect("expected choose function in example source");

    assert!(choose.is_async);
    assert!(count_ifs(&choose.body) >= 2, "{:?}", choose.body);
    assert!(matches!(choose.body.last(), Some(NirStmt::Return(_))));
}
