use super::parser_test_metadata::{BenchmarkMetadata, TestMetadata};
use super::AstGenericParam;
#[cfg(any(not(nuis_token_hex_native), test))]
use super::Parser;

pub(super) struct FunctionHead {
    pub(super) test: TestMetadata,
    pub(super) benchmark: BenchmarkMetadata,
    pub(super) is_async: bool,
    pub(super) name: String,
    pub(super) generic_params: Vec<AstGenericParam>,
}

pub(super) const MIXED: &str = "function cannot be both a test and a benchmark in the current MVP";

pub(super) fn retired(prefix: &str) -> String {
    format!("{prefix} declarations now require `{prefix}(...) fn ...`; the older bare-prefix `{prefix} ... fn ...` syntax has been retired")
}

#[cfg(any(not(nuis_token_hex_native), test))]
impl Parser {
    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_function_head(&mut self) -> Result<FunctionHead, String> {
        self.parse_reference_function_head()
    }

    pub(super) fn parse_reference_function_head(&mut self) -> Result<FunctionHead, String> {
        let mut test = TestMetadata::default();
        let mut benchmark = BenchmarkMetadata::default();
        if self.peek_word("test") {
            self.expect_word("test")?;
            if !self.peek_symbol('(') {
                return Err(retired("test"));
            }
            test = self.parse_test_decl_call_syntax()?;
        } else if self.peek_word("benchmark") {
            self.expect_word("benchmark")?;
            if !self.peek_symbol('(') {
                return Err(retired("benchmark"));
            }
            benchmark = self.parse_benchmark_decl_call_syntax()?;
        }
        let is_async = self.peek_word("async");
        if is_async {
            self.expect_word("async")?;
        }
        if (test.label.is_some() && self.peek_word("benchmark"))
            || (benchmark.label.is_some() && self.peek_word("test"))
        {
            return Err(MIXED.into());
        }
        self.expect_word("fn")?;
        let name = self.expect_ident()?;
        let generic_params = if self.peek_symbol('<') {
            self.parse_generic_param_decl_list()?
        } else {
            Vec::new()
        };
        Ok(FunctionHead {
            test,
            benchmark,
            is_async,
            name,
            generic_params,
        })
    }
}
