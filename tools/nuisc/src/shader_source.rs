#[path = "shader_source_constants.rs"]
mod shader_source_constants;
#[path = "shader_source_normalize.rs"]
mod shader_source_normalize;
#[path = "shader_source_summary.rs"]
mod shader_source_summary;
#[path = "shader_source_syntax.rs"]
mod shader_source_syntax;
#[cfg(test)]
#[path = "shader_source_tests.rs"]
mod shader_source_tests;

pub(crate) use shader_source_constants::{expand_inline_constants, shader_literals};
pub(crate) use shader_source_normalize::normalize_inline_wgsl_source;
pub(crate) use shader_source_summary::{
    strip_comments_preserving_shape, summarize_inline_wgsl_source, InlineWgslBindingSummary,
    InlineWgslSummary,
};

use shader_source_syntax::{
    is_attribute_position, parse_binding_metadata, parse_parenthesized_args, parse_stage_metadata,
    starts_with_bare_attribute_keyword, starts_with_keyword,
};
