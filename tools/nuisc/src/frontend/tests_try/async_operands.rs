use super::{count_ifs, parse_nuis_module, NirStmt};

#[test]
fn lowers_try_inside_await_operand() {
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

          fn fetch(seed: i64) -> Result<Task<i64>, Error> {
            if seed > 0 {
              return Result.Ok(spawn(work(seed)));
            }
            return Result.Err(Error.InvalidInput);
          }

          async fn work(seed: i64) -> i64 {
            return seed + 1;
          }

          async fn compute(seed: i64) -> Result<i64, Error> {
            let value: i64 = await fetch(seed)?;
            return Result.Ok(value);
          }

          async fn main() -> Result<i64, Error> {
            return await compute(3);
          }
        }
        "#,
    )
    .unwrap();

    let function = module
        .functions
        .iter()
        .find(|function| function.name == "compute")
        .unwrap();
    assert!(matches!(
        function.body.as_slice(),
        [NirStmt::Let { .. }, NirStmt::If { .. }, NirStmt::Return(_)]
    ));
}

#[test]
fn lowers_await_over_if_expression_returning_result_task() {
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

          async fn work(seed: i64) -> i64 {
            return seed + 1;
          }

          fn fetch(seed: i64) -> Result<Task<i64>, Error> {
            if seed > 0 {
              return Result.Ok(spawn(work(seed)));
            }
            return Result.Err(Error.InvalidInput);
          }

          async fn compute(flag: bool) -> Result<i64, Error> {
            let value: i64 = await (if flag {
              fetch(1)
            } else {
              fetch(2)
            })?;
            return Result.Ok(value);
          }

          async fn main() -> Result<i64, Error> {
            return await compute(true);
          }
        }
        "#,
    )
    .unwrap();

    let function = module
        .functions
        .iter()
        .find(|function| function.name == "compute")
        .unwrap();
    assert!(count_ifs(&function.body) >= 2, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}

#[test]
fn lowers_await_over_match_expression_returning_result_task() {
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

          async fn work(seed: i64) -> i64 {
            return seed + 1;
          }

          fn fetch(seed: i64) -> Result<Task<i64>, Error> {
            if seed > 0 {
              return Result.Ok(spawn(work(seed)));
            }
            return Result.Err(Error.InvalidInput);
          }

          async fn compute(seed: i64) -> Result<i64, Error> {
            let value: i64 = await (match seed {
              1 => { fetch(1) }
              _ => { fetch(seed) }
            })?;
            return Result.Ok(value);
          }

          async fn main() -> Result<i64, Error> {
            return await compute(2);
          }
        }
        "#,
    )
    .unwrap();

    let function = module
        .functions
        .iter()
        .find(|function| function.name == "compute")
        .unwrap();
    assert!(count_ifs(&function.body) >= 2, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}

#[test]
fn lowers_if_expression_inside_try_before_await() {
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

          async fn work(seed: i64) -> i64 {
            return seed + 1;
          }

          fn fetch(seed: i64) -> Result<Task<i64>, Error> {
            if seed > 0 {
              return Result.Ok(spawn(work(seed)));
            }
            return Result.Err(Error.InvalidInput);
          }

          async fn compute(flag: bool) -> Result<i64, Error> {
            let task: Task<i64> = (if flag {
              fetch(1)
            } else {
              fetch(2)
            })?;
            let value: i64 = await task;
            return Result.Ok(value);
          }

          async fn main() -> Result<i64, Error> {
            return await compute(true);
          }
        }
        "#,
    )
    .unwrap();

    let function = module
        .functions
        .iter()
        .find(|function| function.name == "compute")
        .unwrap();
    assert!(count_ifs(&function.body) >= 2, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}

#[test]
fn lowers_match_expression_inside_try_before_await() {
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

          async fn work(seed: i64) -> i64 {
            return seed + 1;
          }

          fn fetch(seed: i64) -> Result<Task<i64>, Error> {
            if seed > 0 {
              return Result.Ok(spawn(work(seed)));
            }
            return Result.Err(Error.InvalidInput);
          }

          async fn compute(seed: i64) -> Result<i64, Error> {
            let task: Task<i64> = (match seed {
              1 => { fetch(1) }
              _ => { fetch(seed) }
            })?;
            let value: i64 = await task;
            return Result.Ok(value);
          }

          async fn main() -> Result<i64, Error> {
            return await compute(2);
          }
        }
        "#,
    )
    .unwrap();

    let function = module
        .functions
        .iter()
        .find(|function| function.name == "compute")
        .unwrap();
    assert!(count_ifs(&function.body) >= 2, "{:?}", function.body);
    assert!(matches!(function.body.last(), Some(NirStmt::Return(_))));
}
