use super::parser_function_heads::{retired, FunctionHead, MIXED};
use super::parser_tokens::packed_ascii;
use super::{Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_function_head_step_v1(previous: i64, low: i64, high: i64) -> i64;
}

const INVALID: &str = "invalid native function head transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Start,
    Test,
    Benchmark,
    TestCall,
    BenchCall,
    PlainAsync,
    TestAsync,
    BenchAsync,
    Fn,
    Name,
    Generics,
    Parameters,
    RetiredTest,
    RetiredBench,
    Conflict,
    MissingFn,
    MissingName,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Head<'a> {
    Word(&'a str),
    Open,
    Less,
    Other,
}

impl Head<'_> {
    fn atoms(self) -> [i64; 2] {
        match self {
            Self::Word(word) => packed_ascii(word),
            Self::Open => [-1, 0],
            Self::Less => [-2, 0],
            Self::Other => [-3, 0],
        }
    }
}

// Validate the requested operation before advancing, including the negative
// lookahead for a diagnostic. A bogus reply must not skip a prefix or a list.
fn decode(previous: Action, head: Head<'_>, tag: i64) -> Result<Action, String> {
    use Action::*;
    use Head::*;
    let name = matches!(head, Word(word) if !matches!(word, "true" | "false"));
    match (previous, head, tag) {
        (Start, Word("test"), 1) => Ok(Test),
        (Start, Word("benchmark"), 2) => Ok(Benchmark),
        (Test, Open, 3) => Ok(TestCall),
        (Benchmark, Open, 4) => Ok(BenchCall),
        (Start, Word("async"), 5) => Ok(PlainAsync),
        (TestCall, Word("async"), 6) => Ok(TestAsync),
        (BenchCall, Word("async"), 7) => Ok(BenchAsync),
        (Start | TestCall | BenchCall | PlainAsync | TestAsync | BenchAsync, Word("fn"), 8) => {
            Ok(Fn)
        }
        (Fn, _, 9) if name => Ok(Name),
        (Name, Less, 10) => Ok(Generics),
        (Name, h, 11) if h != Less => Ok(Parameters),
        (Test, h, 12) if h != Open => Ok(RetiredTest),
        (Benchmark, h, 13) if h != Open => Ok(RetiredBench),
        (TestCall | TestAsync, Word("benchmark"), 14)
        | (BenchCall | BenchAsync, Word("test"), 14) => Ok(Conflict),
        (Start, h, 15) if !matches!(h, Word("test" | "benchmark" | "async" | "fn")) => {
            Ok(MissingFn)
        }
        (TestCall, h, 15) if !matches!(h, Word("benchmark" | "async" | "fn")) => Ok(MissingFn),
        (BenchCall, h, 15) if !matches!(h, Word("test" | "async" | "fn")) => Ok(MissingFn),
        (PlainAsync, h, 15) if h != Word("fn") => Ok(MissingFn),
        (TestAsync, h, 15) if !matches!(h, Word("benchmark" | "fn")) => Ok(MissingFn),
        (BenchAsync, h, 15) if !matches!(h, Word("test" | "fn")) => Ok(MissingFn),
        (Fn, _, 16) if !name => Ok(MissingName),
        _ => Err(INVALID.into()),
    }
}

fn step(previous: Action, head: Head<'_>) -> Result<Action, String> {
    let [low, high] = head.atoms();
    let tag = unsafe { nuis_fn_function_head_step_v1(previous as i64, low, high) };
    let action = decode(previous, head, tag)?;
    const LABELS: [&str; 16] = [
        "test",
        "benchmark",
        "test-call",
        "benchmark-call",
        "async",
        "test-async",
        "benchmark-async",
        "fn",
        "name",
        "generics",
        "parameters",
        "retired-test",
        "retired-benchmark",
        "conflict",
        "missing-fn",
        "missing-name",
    ];
    static FIRST: [Once; LABELS.len()] = [const { Once::new() }; LABELS.len()];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = LABELS[index];
            eprintln!("declaration-parse: selected nuis/function_head_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_function_head(&mut self) -> Result<FunctionHead, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_function_head();
        }
        use Action::*;
        let mut action = Start;
        let mut test = Default::default();
        let mut benchmark = Default::default();
        let mut is_async = false;
        let mut name = None;
        loop {
            let head = match self.tokens.get(self.cursor) {
                Some(Token::Word(word)) => Head::Word(word),
                Some(Token::Symbol('(')) => Head::Open,
                Some(Token::Symbol('<')) => Head::Less,
                _ => Head::Other,
            };
            action = step(action, head)?;
            match action {
                Test => self.expect_word("test")?,
                Benchmark => self.expect_word("benchmark")?,
                TestCall => test = self.parse_test_decl_call_syntax()?,
                BenchCall => benchmark = self.parse_benchmark_decl_call_syntax()?,
                PlainAsync | TestAsync | BenchAsync => {
                    self.expect_word("async")?;
                    is_async = true;
                }
                Fn => self.expect_word("fn")?,
                Name => name = Some(self.expect_ident()?),
                Generics | Parameters => {
                    let generic_params = if action == Generics {
                        self.parse_generic_param_decl_list()?
                    } else {
                        Vec::new()
                    };
                    // The caller checks metadata conflicts before consuming '('.
                    return Ok(FunctionHead {
                        test,
                        benchmark,
                        is_async,
                        name: name.ok_or(INVALID)?,
                        generic_params,
                    });
                }
                RetiredTest => return Err(retired("test")),
                RetiredBench => return Err(retired("benchmark")),
                Conflict => return Err(MIXED.into()),
                MissingFn => return self.expect_word("fn").and(Err(INVALID.into())),
                MissingName => return self.expect_ident().and(Err(INVALID.into())),
                Start => return Err(INVALID.into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_skip_prefixes_names_or_delegate_twice() {
        use Action::*;
        use Head::*;
        for previous in [
            Start,
            Test,
            Benchmark,
            TestCall,
            BenchCall,
            PlainAsync,
            TestAsync,
            BenchAsync,
            Fn,
            Name,
            Generics,
            Parameters,
            RetiredTest,
            RetiredBench,
            Conflict,
            MissingFn,
            MissingName,
        ] {
            for head in [
                Word("test"),
                Word("benchmark"),
                Word("benchmar"),
                Word("benchmarking"),
                Word("async"),
                Word("fn"),
                Word("true"),
                Word("false"),
                Word("benchmark\0"),
                Word("test\0\0\0\0x"),
                Word("true\0\0\0\0x"),
                Word("longerThanSixteenBytes"),
                Word("\u{3b1}"),
                Word(""),
                Open,
                Less,
                Other,
            ] {
                let accepted: Vec<_> = (-1..=17)
                    .chain([i64::MIN, i64::MAX])
                    .filter_map(|tag| decode(previous, head, tag).ok())
                    .collect();
                let [low, high] = head.atoms();
                let tag = unsafe { nuis_fn_function_head_step_v1(previous as i64, low, high) };
                if previous as i64 >= Generics as i64 {
                    assert!(accepted.is_empty());
                    assert_eq!(tag, -1);
                } else {
                    let action = step(previous, head).unwrap();
                    assert_eq!(accepted, [action], "{previous:?} {head:?}");
                    assert_eq!(tag, action as i64);
                }
            }
        }
        for (prev, low, high) in [
            (-1, 0, 0),
            (0, -4, 0),
            (1, -1, 1),
            (9, -2, 1),
            (8, 1, -1),
            (i64::MAX, 0, 0),
        ] {
            assert_eq!(
                unsafe { nuis_fn_function_head_step_v1(prev, low, high) },
                -1
            );
        }
    }
}
