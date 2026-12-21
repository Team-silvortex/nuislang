use super::{count_ifs, parse_nuis_module, NirStmt};

#[test]
fn lowers_match_expression_as_call_argument_alongside_try_argument() {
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

          fn combine(lhs: i64, rhs: i64) -> i64 {
            return lhs + rhs;
          }

          fn main(seed: i64) -> Result<i64, Error> {
            let value: i64 = combine(match seed {
              1 => { fetch(1)? }
              _ => { fetch(seed)? }
            }, fetch(3)?);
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
fn lowers_parenthesized_match_expression_as_call_argument_alongside_try_argument() {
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

          fn combine(lhs: i64, rhs: i64) -> i64 {
            return lhs + rhs;
          }

          fn main(seed: i64) -> Result<i64, Error> {
            let value: i64 = combine((match seed {
              1 => { fetch(1)? }
              _ => { fetch(seed)? }
            }), fetch(3)?);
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
fn lowers_if_expression_as_call_argument_alongside_try_argument() {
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

          fn combine(lhs: i64, rhs: i64) -> i64 {
            return lhs + rhs;
          }

          fn main(flag: bool) -> Result<i64, Error> {
            let value: i64 = combine(if flag {
              fetch(1)?
            } else {
              fetch(2)?
            }, fetch(3)?);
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
fn lowers_parenthesized_if_expression_as_call_argument_alongside_try_argument() {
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

          fn combine(lhs: i64, rhs: i64) -> i64 {
            return lhs + rhs;
          }

          fn main(flag: bool) -> Result<i64, Error> {
            let value: i64 = combine((if flag {
              fetch(1)?
            } else {
              fetch(2)?
            }), fetch(3)?);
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
fn lowers_if_expression_as_method_receiver_with_try_branches() {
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

          trait Addable {
            fn add(lhs: Self, rhs: Self) -> Self;
          }

          impl Addable for i64 {
            fn add(lhs: i64, rhs: i64) -> i64 {
              return lhs + rhs;
            }
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.InvalidInput);
          }

          fn main(flag: bool) -> Result<i64, Error> {
            let value: i64 = (if flag {
              fetch(1)?
            } else {
              fetch(2)?
            }).add(fetch(3)?);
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
fn lowers_match_expression_as_method_receiver_with_try_branches() {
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

          trait Addable {
            fn add(lhs: Self, rhs: Self) -> Self;
          }

          impl Addable for i64 {
            fn add(lhs: i64, rhs: i64) -> i64 {
              return lhs + rhs;
            }
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.InvalidInput);
          }

          fn main(seed: i64) -> Result<i64, Error> {
            let value: i64 = (match seed {
              1 => { fetch(1)? }
              _ => { fetch(seed)? }
            }).add(fetch(3)?);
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
fn lowers_if_expression_as_struct_field_value_with_try_branches() {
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

          struct Wrap {
            inner: i64,
            extra: i64,
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.InvalidInput);
          }

          fn main(flag: bool) -> Result<i64, Error> {
            let wrapped: Wrap = Wrap {
              inner: if flag {
                fetch(1)?
              } else {
                fetch(2)?
              },
              extra: fetch(3)?,
            };
            return Result.Ok(wrapped.inner + wrapped.extra);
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
fn lowers_match_expression_as_struct_field_value_with_try_branches() {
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

          struct Wrap {
            inner: i64,
            extra: i64,
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.InvalidInput);
          }

          fn main(seed: i64) -> Result<i64, Error> {
            let wrapped: Wrap = Wrap {
              inner: match seed {
                1 => { fetch(1)? }
                _ => { fetch(seed)? }
              },
              extra: fetch(3)?,
            };
            return Result.Ok(wrapped.inner + wrapped.extra);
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
