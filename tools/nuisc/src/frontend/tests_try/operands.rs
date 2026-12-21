use super::{count_ifs, parse_nuis_module, NirStmt};

#[test]
fn lowers_try_inside_call_argument() {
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

          fn main(seed: i64) -> Result<i64, Error> {
            let value: i64 = add_one(fetch(seed)?);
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
    assert!(matches!(
        function.body.as_slice(),
        [NirStmt::Let { .. }, NirStmt::If { .. }, NirStmt::Return(_)]
    ));
}

#[test]
fn lowers_try_inside_binary_expression() {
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
            let value: i64 = fetch(seed)? + 1;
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
    assert!(matches!(
        function.body.as_slice(),
        [NirStmt::Let { .. }, NirStmt::If { .. }, NirStmt::Return(_)]
    ));
}

#[test]
fn lowers_try_inside_method_receiver() {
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

          struct Counter {
            value: i64,
          }

          fn fetch(seed: i64) -> Result<Counter, Error> {
            if seed > 0 {
              return Result.Ok(Counter { value: seed });
            }
            return Result.Err(Error.InvalidInput);
          }

          fn main(seed: i64) -> Result<i64, Error> {
            let value: i64 = fetch(seed)?.value;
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
    assert!(matches!(
        function.body.as_slice(),
        [NirStmt::Let { .. }, NirStmt::If { .. }, NirStmt::Return(_)]
    ));
}

#[test]
fn lowers_try_inside_struct_field_value() {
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

          struct Counter {
            value: i64,
          }

          struct Wrap {
            inner: i64,
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.InvalidInput);
          }

          fn main(seed: i64) -> Result<i64, Error> {
            let wrapped: Wrap = Wrap { inner: fetch(seed)? };
            return Result.Ok(wrapped.inner);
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
fn lowers_multiple_try_operands_inside_single_call() {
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

          fn add(lhs: i64, rhs: i64) -> i64 {
            return lhs + rhs;
          }

          fn main() -> Result<i64, Error> {
            let value: i64 = add(fetch(2)?, fetch(3)?);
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
fn lowers_mixed_try_chain_inside_struct_and_binary_expression() {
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

          struct Pair {
            left: i64,
            right: i64,
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.InvalidInput);
          }

          fn main() -> Result<i64, Error> {
            let pair: Pair = Pair {
              left: fetch(4)?,
              right: fetch(5)? + 1,
            };
            return Result.Ok(pair.left + pair.right);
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
fn lowers_try_over_option_some_struct_literal_payload() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          enum CoreError {
            Missing,
          }

          enum Option<T> {
            Some(T),
            None,
          }

          enum Result<T, E> {
            Ok(T),
            Err(E),
          }

          fn promote_option(value: Option<i64>) -> Result<i64, CoreError> {
            match value {
              Option.Some(payload) => {
                return Result.Ok(payload);
              }
              _ => {
                return Result.Err(CoreError.Missing);
              }
            }
          }

          fn try_sum(seed: i64) -> Result<i64, CoreError> {
            let right: i64 = promote_option(Option.Some(seed + 2))?;
            return Result.Ok(right);
          }
        }
        "#,
    )
    .unwrap();

    let function = module
        .functions
        .iter()
        .find(|function| function.name == "try_sum")
        .unwrap();
    assert!(count_ifs(&function.body) >= 1, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}
