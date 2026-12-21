//! Live-only synchronous draw capability, scoped to a statically bound session.
#[cfg(unix)]
use crate::application_failure::ProviderFailure;
use yir_core::YirModule;
#[cfg(unix)]
use {crate::provider_runtime_ipc::ProviderRuntimeClient, std::cell::RefCell, yir_core::Node};

#[cfg(unix)]
struct LiveDraw {
    client: ProviderRuntimeClient,
    target: Node,
    completion: super::draw_completion::DrawCompletion,
    downlink: Option<std::rc::Rc<super::frame_downlink::Route>>,
}
#[cfg(unix)]
thread_local! {static ACTIVE: RefCell<Option<LiveDraw>> = const { RefCell::new(None) };}

pub(super) fn with_live<T>(
    required: bool,
    source: &str,
    module: &YirModule,
    run: impl FnOnce() -> Result<T, super::failure::RunFailure>,
) -> Result<T, super::failure::RunFailure> {
    if !required {
        return run();
    }
    #[cfg(not(unix))]
    {
        let _ = (source, module);
        Err("no native draw transport on this host".into())
    }
    #[cfg(unix)]
    {
        if std::env::var_os(crate::PROVIDER_RESULT_STREAM_ENV).is_some() {
            return Err("strict draw does not accept replay".into());
        }
        let path = std::env::var_os(crate::PROVIDER_DISPATCH_SOCKET_ENV)
            .ok_or("strict draw requires a live provider; no reference fallback")?;
        let client = crate::provider_runtime_ipc::connect_typed(source, module, path.as_ref())?;
        let node = module
            .nodes
            .iter()
            .find(|n| client.targets(n))
            .ok_or("unknown native provider target")?
            .clone();
        if ACTIVE.with_borrow(|a| a.is_some()) {
            return Err("nested native draw session is not supported".into());
        }
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                ACTIVE.take();
            }
        }
        let _reset = Reset;
        let downlink = super::frame_downlink::Route::for_draw(module, &node)?;
        ACTIVE.replace(Some(LiveDraw {
            client,
            target: node,
            completion: super::draw_completion::DrawCompletion::new(module),
            downlink,
        }));
        let result = run()?;
        ACTIVE.with_borrow_mut(|a| a.as_mut().unwrap().client.finish())?;
        Ok(result)
    }
}

/// # Safety
/// Only a statically linked checked draw supplies the readable UTF-8 site
/// bytes, the four aligned input words, and three writable, non-overlapping
/// aligned i64 slots. No borrowed data survives the call. Failure writes none.
#[no_mangle]
pub unsafe extern "C" fn nuis_native_packet_draw_v2(
    site: *const u8,
    len: u64,
    slot: u32,
    words: *const u32,
    w: i64,
    h: i64,
    v: i64,
    i: i64,
    receipt_out: *mut [i64; 3],
) -> i32 {
    unsafe { submit(site, len, slot, words, w, h, v, i, receipt_out, None) }
}

/// # Safety
/// The v2 draw preconditions also apply here. The storage pointer borrows
/// exactly `count` aligned, initialized i64s from a live immutable snapshot
/// until this synchronous call returns. It is never retained by the host.
#[no_mangle]
pub unsafe extern "C" fn nuis_native_packet_draw_v3(
    site: *const u8,
    len: u64,
    slot: u32,
    words: *const u32,
    w: i64,
    h: i64,
    v: i64,
    i: i64,
    receipt_out: *mut [i64; 3],
    storage_slot: u32,
    snapshot: *const i64,
    count: u64,
) -> i32 {
    if snapshot.is_null()
        || storage_slot > 30
        || storage_slot == slot
        || !(1..=yir_core::native_scalar_session::MAX_PACKET_STORAGE_ELEMENTS as u64)
            .contains(&count)
    {
        return 1;
    }
    let elements = unsafe { std::slice::from_raw_parts(snapshot, count as usize) };
    unsafe {
        submit(
            site,
            len,
            slot,
            words,
            w,
            h,
            v,
            i,
            receipt_out,
            Some((storage_slot, elements)),
        )
    }
}

unsafe fn submit(
    site: *const u8,
    len: u64,
    slot: u32,
    words: *const u32,
    w: i64,
    h: i64,
    v: i64,
    i: i64,
    receipt_out: *mut [i64; 3],
    storage: Option<(u32, &[i64])>,
) -> i32 {
    #[cfg(not(unix))]
    {
        let _ = (site, len, slot, words, w, h, v, i, receipt_out, storage);
        1
    }
    #[cfg(unix)]
    {
        let attempt = std::panic::catch_unwind(|| -> Result<(), ProviderFailure> {
            if site.is_null()
                || words.is_null()
                || receipt_out.is_null()
                || !(1..=yir_core::native_scalar_session::MAX_PIPE_SITE_BYTES as u64).contains(&len)
                || slot > 30
                || [w, h, v, i].iter().any(|x| *x <= 0)
                || !super::pipe_events::can_record_draw()
            {
                return Err("invalid strict draw or no active callback".into());
            }
            let name =
                std::str::from_utf8(unsafe { std::slice::from_raw_parts(site, len as usize) })
                    .map_err(|_| "invalid native draw site")?;
            let mut bytes = [0u8; 16];
            for (dst, word) in bytes
                .chunks_exact_mut(4)
                .zip(unsafe { *words.cast::<[u32; 4]>() })
            {
                dst.copy_from_slice(&word.to_le_bytes());
            }
            let mut args = yir_domain_shader::ShaderDrawArguments {
                width: w.try_into().map_err(|_| "draw width overflow")?,
                height: h.try_into().map_err(|_| "draw height overflow")?,
                vertex_count: v as u64,
                instance_count: i as u64,
            }
            .to_dispatch();
            let storage = storage
                .map(|(slot, elements)| {
                    yir_domain_shader::ShaderFragmentStorage::from_elements(slot as usize, elements)
                })
                .transpose()?;
            yir_domain_shader::bind_fragment_resources(
                &mut args,
                Some(yir_domain_shader::ShaderFragmentUniform {
                    slot: slot as usize,
                    bytes,
                }),
                storage.as_ref(),
            )?;
            ACTIVE.with_borrow_mut(|active| {
                let live = active.as_mut().ok_or("no live native draw authority")?;
                if live.target.name != name {
                    return Err("native draw target identity mismatch".into());
                }
                let (message, fence, frame) = live
                    .client
                    .take(&live.target, &args)?
                    .strict_draw_receipt(w as usize, h as usize)?;
                let receipt = live.completion.complete(&live.target, fence)?;
                if std::env::var_os("NUIS_TRACE_WINDOW_POOL").as_deref()
                    == Some(std::ffi::OsStr::new("1"))
                {
                    crate::session_trace::emit(format_args!(
                        "window_pool=fence clock={}",
                        receipt.completion_clock
                    ));
                }
                if let Some(route) = &live.downlink {
                    super::pipe_events::hold_frame(route.clone(), receipt.token, frame)?;
                }
                super::pipe_events::record_draw(
                    name,
                    format!("effect shader.draw_instanced {name}: {message}"),
                );
                unsafe {
                    receipt_out.write([receipt.token, receipt.completion_clock, receipt.root]);
                }
                Ok(())
            })
        });
        match attempt {
            Ok(Ok(())) => 0,
            Ok(Err(e)) => {
                eprintln!("nuis: strict draw failed: {e}");
                e.exit_code()
            }
            Err(_) => 1,
        }
    }
}

/// A submitted native draw cannot resume a partially executed callback. Only
/// its dedicated process terminator interprets these statuses, never the caller's state.
#[no_mangle]
pub extern "C" fn nuis_native_draw_terminate_v1(status: i32) -> ! {
    match yir_core::native_scalar_session::NativeProviderTerminal::from_exit_code(status) {
        Some(failure) => std::process::exit(failure.exit_code().into()),
        None => std::process::abort(),
    }
}

/// # Safety
/// The compiled pass supplies its readable UTF-8 site name for this call.
#[no_mangle]
pub unsafe extern "C" fn nuis_native_packet_pass_v1(site: *const u8, len: u64) -> i32 {
    #[cfg(not(unix))]
    {
        let _ = (site, len);
        0
    } // No live draw session is admitted on this host.
    #[cfg(unix)]
    {
        if site.is_null()
            || !(1..=yir_core::native_scalar_session::MAX_PIPE_SITE_BYTES as u64).contains(&len)
        {
            return 1;
        }
        let Ok(name) =
            std::str::from_utf8(unsafe { std::slice::from_raw_parts(site, len as usize) })
        else {
            return 1;
        };
        match std::panic::catch_unwind(|| {
            ACTIVE.with_borrow_mut(|live| match live.as_mut() {
                Some(live) => live.completion.prepare_pass(name),
                None => Ok(()), // A folded pass in a non-drawing session has no observable clock.
            })
        }) {
            Ok(Ok(())) => 0,
            _ => 1,
        }
    }
}
