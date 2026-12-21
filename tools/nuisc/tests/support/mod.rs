#[path = "../../../../tests/support/example_inputs.rs"]
mod example_inputs;
mod fixture;

pub(crate) use fixture::{temp_dir, TestDir};

pub(crate) fn stage_example(example: &str) -> TestDir {
    example_inputs::stage_example(example, temp_dir)
}
