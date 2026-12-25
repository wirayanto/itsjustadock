//! Isolated Windows process handle-count stability regression test (`P0-06`).
//!
//! Lives in its own integration-test crate binary so no concurrent test threads
//! open or close unrelated OS handles in this process while
//! `GetProcessHandleCount` measures leak stability across 50 full cycles.

#![cfg(windows)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use ijad_core::{FlavourId, ModuleKind};
use ijad_ipc::{IpcClient, IpcCommand, IpcConnection, IpcEnvelope, IpcEvent, IpcServer};
use ijad_win32::{
    HiddenMessageWindow, HotkeyRegistry, NamedPipeClient, NamedPipeConfig, NamedPipeServer,
    OwnedEvent, SecurityDescriptor, SingleInstanceGuard, WaitOutcome, current_process_handle_count,
    current_user_ipc_endpoint, current_user_sid,
};

static CYCLE_SEQ: AtomicU64 = AtomicU64::new(1);

fn run_one_handle_cycle(sddl: &str) -> Result<(), Box<dyn std::error::Error>> {
    let seq = CYCLE_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();

    // 1. OwnedEvent create/signal/wait/drop
    let ev = OwnedEvent::new_manual_reset(false)?;
    ev.set()?;
    assert_eq!(ev.wait(100)?, WaitOutcome::Signaled);
    drop(ev);

    // 2. Process token SID lookup + SDDL SecurityDescriptor parse/free
    let _sid = current_user_sid()?;
    let sd = SecurityDescriptor::from_sddl(sddl)?;

    // 3. Single-instance Named Mutex acquire/release/close
    let mutex_name = format!(r"Local\ItsJustADock.LeakTest.{pid}_{seq}");
    let lock = SingleInstanceGuard::acquire_named(&mutex_name, Some(&sd))?;
    assert!(lock.is_acquired());
    drop(lock);

    // 4. Full SDDL Named Pipe bind + connect + frame round-trip + clean close
    let pipe_name = format!(r"\\.\pipe\itsjustadock-leak-{pid}-{seq}");
    let cfg = NamedPipeConfig::custom(&pipe_name, sddl)?;
    let mut server = NamedPipeServer::bind(cfg)?;
    let client_pipe = pipe_name.clone();

    let client_thread = thread::spawn(move || -> Result<(), String> {
        let client = NamedPipeClient::new();
        let mut conn = client
            .connect(&client_pipe)
            .map_err(|err| err.to_string())?;
        let msg = IpcEnvelope::command(
            1,
            IpcCommand::SetModuleEnabled {
                module: ModuleKind::Dock,
                enabled: true,
            },
        );
        conn.send(&msg).map_err(|err| err.to_string())?;
        let _ = conn.recv().map_err(|err| err.to_string())?;
        conn.close().map_err(|err| err.to_string())?;
        Ok(())
    });

    let Some(mut srv_conn) = server.accept()? else {
        return Err("server.accept() returned None unexpectedly".into());
    };
    let Some(req) = srv_conn.recv()? else {
        return Err("server received premature EOF".into());
    };
    srv_conn.send(&IpcEnvelope::event(
        req.id,
        IpcEvent::FlavourApplied {
            flavour_id: FlavourId::fluent(),
            preview: false,
            swap_duration_ms: None,
        },
    ))?;
    srv_conn.close()?;
    server.shutdown()?;
    drop(srv_conn);
    drop(server);

    match client_thread.join() {
        Ok(Ok(())) => {}
        Ok(Err(msg)) => return Err(msg.into()),
        Err(_) => return Err("client thread panicked".into()),
    }

    // 5. HiddenMessageWindow + HotkeyRegistry create/register/unregister/destroy
    let win = HiddenMessageWindow::create("ItsJustADock Leak Window")?;
    let mut reg = HotkeyRegistry::new(Some(win.window_id()));
    let _ = reg.register_chord(1, "leak_test", "Ctrl+Alt+Shift+F23");
    drop(reg);
    drop(win);

    Ok(())
}

#[test]
fn handle_count_stays_flat_across_50_full_win32_raii_cycles() {
    let endpoint = current_user_ipc_endpoint().unwrap();

    // Warm up once before capturing baseline so one-time OS/threadpool handle
    // initialization is excluded.
    run_one_handle_cycle(endpoint.sddl()).expect("warm-up handle cycle must succeed");

    let baseline = current_process_handle_count().expect("GetProcessHandleCount must succeed");

    for _ in 0..50 {
        run_one_handle_cycle(endpoint.sddl()).expect("handle cycle must succeed");
    }

    let after = current_process_handle_count().expect("GetProcessHandleCount must succeed");
    let delta = after.saturating_sub(baseline);
    assert!(
        delta <= 4,
        "kernel handle leak detected across 50 cycles: baseline={baseline}, after={after}, delta={delta}"
    );
}
