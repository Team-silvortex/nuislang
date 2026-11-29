//! Live-only synchronous draw capability, scoped to a statically bound session.
use yir_core::YirModule;
#[cfg(unix)]
use {crate::provider_runtime_ipc::ProviderRuntimeClient, std::cell::RefCell, yir_core::Node};

#[cfg(unix)]
thread_local! {static ACTIVE: RefCell<Option<(ProviderRuntimeClient, Node)>> = const { RefCell::new(None) };}

pub(super) fn with_live<T>(
    required: bool,
    source: &str,
    module: &YirModule,
    run: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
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
        let client =
            crate::provider_runtime_ipc::connect_provider_runtime(source, module, path.as_ref())?;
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
        ACTIVE.replace(Some((client, node)));
        let result = run()?;
        ACTIVE.with_borrow_mut(|a| a.as_mut().unwrap().0.finish().map_err(|e| e.detail))?;
        Ok(result)
    }
}

/// # Safety
/// Only a statically linked checked draw supplies the readable UTF-8 site
/// bytes and the four aligned words. No borrowed data survives the call.
#[no_mangle]
pub unsafe extern "C" fn nuis_native_packet_draw_v1(
    site: *const u8,
    len: u64,
    slot: u32,
    words: *const u32,
    w: i64,
    h: i64,
    v: i64,
    i: i64,
) -> i32 {
    #[cfg(not(unix))]
    {
        let _ = (site, len, slot, words, w, h, v, i);
        1
    }
    #[cfg(unix)]
    {
        let attempt = std::panic::catch_unwind(|| -> Result<(), String> {
            if site.is_null()
                || words.is_null()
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
            yir_domain_shader::bind_fragment_resources(
                &mut args,
                Some(yir_domain_shader::ShaderFragmentUniform {
                    slot: slot as usize,
                    bytes,
                }),
                None,
            )?;
            ACTIVE.with_borrow_mut(|active| {
                let (client, node) = active.as_mut().ok_or("no live native draw authority")?;
                if node.name != name {
                    return Err("native draw target identity mismatch".into());
                }
                let receipt = client
                    .take(node, &args)
                    .map_err(|e| e.detail)?
                    .strict_draw_receipt(w as usize, h as usize)?;
                super::pipe_events::record_draw(
                    name,
                    format!("effect shader.draw_instanced {name}: {receipt}"),
                );
                Ok(())
            })
        });
        match attempt {
            Ok(Ok(())) => 0,
            Ok(Err(e)) => {
                eprintln!("nuis: strict draw rejected: {e}");
                1
            }
            Err(_) => 1,
        }
    }
}
