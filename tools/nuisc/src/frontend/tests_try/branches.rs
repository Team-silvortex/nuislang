use super::{count_ifs, parse_nuis_module, NirStmt};

#[test]
fn lowers_try_inside_if_expression_branch_used_as_call_argument() {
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

          fn add_one(value: i64) -> i64 {
            return value + 1;
          }

          fn main(flag: bool) -> Result<i64, Error> {
            let value: i64 = add_one(if flag {
              fetch(7)?
            } else {
              0
            });
            return Result.Ok(value);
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
    assert!(count_ifs(&function.body) >= 2, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}

#[test]
fn lowers_try_inside_match_expression_arm_used_in_binary_expression() {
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
            let value: i64 = (match seed {
              0 => { 0 }
              _ => { fetch(seed)? }
            }) + 1;
            return Result.Ok(value);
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
    assert!(count_ifs(&function.body) >= 2, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}

#[test]
fn lowers_multiple_try_points_inside_nested_if_with_match_branch() {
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

          fn main(flag: bool, seed: i64) -> Result<i64, Error> {
            let value: i64 = if flag {
              match seed {
                1 => { fetch(1)? }
                _ => { fetch(seed)? + 1 }
              }
            } else {
              0
            };
            return Result.Ok(value);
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
    assert!(count_ifs(&function.body) >= 3, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}

#[test]
fn lowers_nested_match_inside_if_branch_with_multiple_try_operands() {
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

          fn main(flag: bool, seed: i64) -> Result<i64, Error> {
            let value: i64 = if flag {
              (match seed {
                1 => { fetch(1)? }
                _ => { fetch(seed)? }
              }) + fetch(3)?
            } else {
              0
            };
            return Result.Ok(value);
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
    assert!(count_ifs(&function.body) >= 4, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}

#[test]
fn lowers_tail_try_stmt_inside_match_statement_arm_without_implicit_return() {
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
            match seed {
              1 => {
                let value: i64 = fetch(1)?;
              }
              _ => {
                let value: i64 = fetch(seed)?;
              }
            }
            return Result.Ok(3);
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
    assert!(count_ifs(&function.body) >= 3, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}
