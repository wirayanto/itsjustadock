//! Isolated Windows CI event-hook & OS appearance listener attach/detach leak
//! regression test (`P0-07`).
//!
//! Lives in its own integration-test crate binary so no concurrent test threads
//! open or close unrelated OS handles in this process while
//! `GetProcessHandleCount` and `active_thread_win_event_hook_count` verify
//! zero handle/hook leaks across 100 attach/detach cycles.

#![cfg(windows)]

use ijad_win32::{
    DEFAULT_APPEARANCE_WAKEUP_MESSAGE, FullscreenEvaluationConfig, HiddenMessageWindow,
    OsAppearanceListener, WinEventObserverConfig, WindowEventObserver,
    active_thread_win_event_hook_count, current_process_handle_count, current_topology_snapshot,
    evaluate_live_fullscreen, pump_pending_thread_messages, query_os_appearance,
};

fn run_one_observer_cycle() -> Result<(), Box<dyn std::error::Error>> {
    let win = HiddenMessageWindow::create("ItsJustADock Observer Leak Host")?;

    // 1. Attach shared SetWinEventHook observer (all 5 ranges: Foreground,
    //    MoveSizeEnd, MinimizeStart..End, Create..Hide, LocationChange).
    let cfg = WinEventObserverConfig::fullscreen_and_layout().with_lifecycle_events(true);
    let (observer, rx) = WindowEventObserver::install_with_wakeup(cfg, win.window_id(), 0x8011)?;
    assert_eq!(observer.hook_count(), 5);
    assert_eq!(active_thread_win_event_hook_count(), 5);

    // 2. Attach reactive OS appearance + GUID_POWER_SAVING_STATUS listener.
    let listener = OsAppearanceListener::start_with_wakeup(
        win.window_id(),
        DEFAULT_APPEARANCE_WAKEUP_MESSAGE,
    )?;
    assert!(listener.has_power_saving_subscription());

    // 3. Run live Hybrid Fullscreen & OS appearance queries + pump thread queue.
    let topo = current_topology_snapshot()?;
    let eval_cfg = FullscreenEvaluationConfig::for_current_process();
    let _report = evaluate_live_fullscreen(&topo.monitors, &eval_cfg)?;
    let _appearance = query_os_appearance()?;
    let _ = pump_pending_thread_messages();
    let _ = rx.try_recv();

    // 4. Deterministic RAII teardown.
    drop(listener);
    drop(observer);
    drop(rx);
    drop(win);

    assert_eq!(
        active_thread_win_event_hook_count(),
        0,
        "all thread-local WinEventHook entries must be cleared on drop"
    );
    Ok(())
}

#[test]
fn win_event_hook_and_appearance_listener_attach_detach_stay_leak_free_across_100_cycles() {
    // Warm up twice so one-time WinRT UISettings factory cache / COM MTA /
    // USER32 initialization handles are excluded from the baseline.
    for _ in 0..2 {
        run_one_observer_cycle().expect("warm-up observer attach/detach cycle must succeed");
    }

    let baseline = current_process_handle_count().expect("GetProcessHandleCount must succeed");

    for _ in 0..100 {
        run_one_observer_cycle().expect("observer attach/detach cycle must succeed");
    }

    let after = current_process_handle_count().expect("GetProcessHandleCount must succeed");
    let delta = after.saturating_sub(baseline);
    assert!(
        delta <= 4,
        "handle leak detected across 100 WinEventHook/OsAppearanceListener cycles: baseline={baseline}, after={after}, delta={delta}"
    );
    assert_eq!(active_thread_win_event_hook_count(), 0);
}
