//! Experimental static CPU bridge for registered, self-contained scalar callbacks.
//! This is not a session scheduler or a replacement for provider admission.

pub use yir_core::native_scalar_session::{
    ScalarKind, ScalarStateLayout, CONTRACT, MAX_SCALAR_SLOTS,
};
use yir_core::YirModule;

mod admission;
pub(crate) mod aggregate_values;
pub(crate) mod aggregates;
mod buffer_borrows;
mod build_policy;
mod calls;
pub(crate) mod data_windows;
mod emit;
mod frame_downlink;
mod function;
pub(crate) mod helper_entries;
mod i64_prints;
mod literal_prints;
mod loop_work;
mod packet_draw;
mod packet_receipt;
mod packet_storage;
mod packet_uniform;
mod pipe_events;
mod profile_reads;
mod unit_enums;

pub(crate) mod loops;
#[cfg(test)]
mod resource_boundary_tests;
pub(crate) mod value_helpers;
pub(crate) mod value_transport;

pub use build_policy::{
    LiteralPrintBuildPolicy, I64_PRINT_BUILD_CONTRACT, LITERAL_PRINT_BUILD_CONTRACT,
    MAX_BUILD_POLICY_SITE_BYTES, MAX_BUILD_POLICY_TOKEN_BYTES,
};
pub use helper_entries::DEFAULT_HELPER_ENTRY_LIMIT;
pub(crate) use helper_entries::HELPER_ENTRY_PARAMETER;
pub use i64_prints::{emit_registered_with_i64_prints, I64PrintPolicy};
pub use literal_prints::{LiteralPrintPolicy, MAX_LITERAL_PRINT_SITES};
pub(crate) use loop_work::COUNTER_PARAMETER;
pub use loop_work::DEFAULT_LOOP_WORK_LIMIT;

#[derive(Debug, Clone)]
pub struct CallbackExport {
    pub role: &'static str,
    pub function: String,
    pub symbol: String,
    pub arguments: Vec<ScalarKind>,
}

#[derive(Debug)]
pub struct NativeSessionBridge {
    /// At least one admitted callback needs a live, non-replay draw provider.
    pub requires_live_draw: bool,
    /// Complete LLVM unit containing admitted roots, reachable scalar helpers and bridges.
    pub llvm_ir: String,
    pub session_id: String,
    pub callbacks: Vec<CallbackExport>,
    /// ABI slot order, including nested field paths relative to the state parameter.
    pub state_fields: Vec<(String, ScalarKind)>,
    pub state_layout: ScalarStateLayout,
    /// Reserved induction iterations allowed per invocation, not elapsed time or node fuel.
    pub loop_work_limit: u64,
    /// Dynamic YIR function entries, including roots and outlined helpers.
    pub helper_entry_limit: u64,
    /// Explicitly checked static literal-print sites; empty for the default pure bridge.
    pub literal_print_sites: Vec<String>,
    /// Separate explicit computed-i64 grants; legacy literal grants stay strict.
    pub i64_print_sites: Vec<String>,
}

impl NativeSessionBridge {
    pub fn max_prints_per_invocation(&self) -> u128 {
        (self.literal_print_sites.len() + self.i64_print_sites.len()) as u128
            * u128::from(self.helper_entry_limit)
    }
    /// Conservative bound, not a promise about I/O time or rollback on traps.
    pub fn max_literal_prints_per_invocation(&self) -> u128 {
        self.literal_print_sites.len() as u128 * u128::from(self.helper_entry_limit)
    }
}

/// Emit static functions with ABI `i32(args: ptr, argc: i64, out: ptr, outc: i64)`.
/// Each slot is one native-endian u64. Status 0 means success, 1 invalid shape,
/// and 2 noncanonical input. Rejections occur before callback entry or output writes.
/// Nonnull pointers must refer to the supplied readable/writable extents. They may
/// overlap: all inputs are read before outputs are written. No pointer escapes.
/// Native traps are process failures, not catchable errors, retries or fuel limits.
/// A local inline Data pipe pair requires the registered host event sink;
/// it emits one resource event at each executed site, not a deferred replay.
pub fn emit_registered(module: &YirModule, id: &str) -> Result<NativeSessionBridge, String> {
    emit_registered_with_loop_work_limit(module, id, DEFAULT_LOOP_WORK_LIMIT)
}

/// Bake an inclusive loop-work reservation limit into each exported callback.
/// Every invocation owns a fresh counter shared by all synchronous helpers. Zero
/// permits loop-free and zero-trip paths. Early exits do not refund reservations;
/// exhaustion traps before the rejected loop body, without publishing output.
/// The independent default function-entry limit still applies.
pub fn emit_registered_with_loop_work_limit(
    module: &YirModule,
    id: &str,
    loop_work_limit: u64,
) -> Result<NativeSessionBridge, String> {
    emit_registered_with_work_limits(module, id, loop_work_limit, DEFAULT_HELPER_ENTRY_LIMIT)
}

/// Bake independent loop-reservation and function-entry limits into each callback.
/// Roots and all selected synchronous YIR helpers consume one entry before their
/// bodies run, including guard helpers that immediately return a neutral value.
/// Arguments have already been evaluated in the caller. Zero entries reject even
/// a loop-free root; calls not entered do not consume entries. Neither
/// counter is refunded, captured by tasks, or shared across exported invocations.
/// These producer policies do not promise elapsed-time, memory or node-work limits.
pub fn emit_registered_with_work_limits(
    module: &YirModule,
    id: &str,
    loop_work_limit: u64,
    helper_entry_limit: u64,
) -> Result<NativeSessionBridge, String> {
    emit_with_policy(module, id, loop_work_limit, helper_entry_limit, None)
}

/// Opt in to bounded literal i64 prints at explicitly named selected YIR nodes.
/// No computed prints, implicit helper grants, resources or arbitrary effects are
/// admitted. Guarded prints require an exact bool. Existing input preflight and
/// fresh work counters apply; successful prints are not rolled back after a trap.
pub fn emit_registered_with_literal_prints(
    module: &YirModule,
    id: &str,
    policy: &LiteralPrintPolicy,
    loop_work_limit: u64,
    helper_entry_limit: u64,
) -> Result<NativeSessionBridge, String> {
    emit_with_policy(
        module,
        id,
        loop_work_limit,
        helper_entry_limit,
        Some(policy),
    )
}

fn emit_with_policy(
    module: &YirModule,
    id: &str,
    loop_work_limit: u64,
    helper_entry_limit: u64,
    policy: Option<&LiteralPrintPolicy>,
) -> Result<NativeSessionBridge, String> {
    let (selected, callbacks, state_layout) = admission::select(module, id, policy)?;
    let print_sites = policy
        .map(|policy| {
            policy.selected_sites(
                &selected
                    .nodes
                    .iter()
                    .filter(|node| matches!(node.op.instruction.as_str(), "print" | "guard_print"))
                    .map(|node| node.name.clone())
                    .collect(),
            )
        })
        .transpose()?
        .unwrap_or_default();
    let state_fields = state_layout.fields().to_vec();
    let (literal_print_sites, i64_print_sites) = if policy.is_some_and(|p| p.i64_values) {
        (Vec::new(), print_sites)
    } else {
        (print_sites, Vec::new())
    };
    let roots = callbacks
        .iter()
        .map(|callback| callback.function.as_str())
        .collect::<Vec<_>>();
    let mut llvm_ir = crate::emit_native_scalar_module(&selected, &roots)?;
    if selected
        .nodes
        .iter()
        .any(|n| n.op.full_name() == "cpu.session_input_byte")
    {
        llvm_ir.push_str("\ndeclare i64 @nuis_session_input_byte_v1(i64)\n");
    }
    let requires_live_draw = packet_draw::append_sites(&selected, &mut llvm_ir)?;
    if selected
        .nodes
        .iter()
        .any(|n| n.op.module == "data" && n.op.instruction == "output_pipe")
    {
        llvm_ir.push_str("\ndeclare i32 @nuis_native_data_pipe_event_v1(ptr, i64, ptr, i64)\n");
    }
    for callback in &callbacks {
        llvm_ir.push_str(&emit::callback(
            callback,
            state_fields.len(),
            loop_work_limit,
            helper_entry_limit,
        ));
    }
    Ok(NativeSessionBridge {
        requires_live_draw,
        llvm_ir,
        session_id: id.to_owned(),
        callbacks,
        state_fields,
        state_layout,
        loop_work_limit,
        helper_entry_limit,
        literal_print_sites,
        i64_print_sites,
    })
}
