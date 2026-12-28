//! Core Runner Windows 11 STA entrypoint wiring (`P0-09`, `#![forbid(unsafe_code)]`).
//!
//! All Win32/COM/Direct2D `unsafe` lives strictly in Layer 4 (`ijad-win32` and
//! `ijad-gfx`); this composition root wires concrete adapters into
//! [`CoreOrchestrator`] with zero Tokio on the UI thread and `0.0%` idle CPU.

use crate::bootstrap::CliOptions;

/// Launches the `ItsJustADock` Core Runner and returns the process exit code.
#[must_use]
pub fn run_core_runner(opts: CliOptions) -> i32 {
    #[cfg(windows)]
    {
        win::run_windows_core_runner(opts)
    }

    #[cfg(not(windows))]
    {
        let _ = opts;
        eprintln!(
            "ItsJustADock Core Runner targets native Windows 11 (x64 & ARM64). \
             Run `cargo test --workspace` to execute cross-platform pure-logic tests."
        );
        0
    }
}

#[cfg(windows)]
mod win {
    use std::path::Path;
    use std::process::Command;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use ijad_config::{ConfigWatcher, DEFAULT_DEBOUNCE_MS};
    use ijad_core::{DpiScale, OsAppearanceState, RectPx};
    use ijad_ipc::{IpcCommand, IpcConnection, IpcEnvelope};
    use ijad_win32::{
        BorrowedIcon, CoreHostEvent, CoreLoopControl, CoreMessageHost, DEBUG_HUD_TIMER_ID,
        DisplayTopologySnapshot, HotkeyRegistry, NamedPipeClient, NamedPipeConfig,
        OsAppearanceListener, SMOKE_EXIT_TIMER_ID, SingleInstanceGuard, SingleInstanceLock,
        StaApartmentGuard, TrayCallbackKind, TrayIcon, TrayIconConfig, WM_APP_APPEARANCE,
        WM_APP_TRAY, WinEventObserverConfig, WindowEventObserver, current_process_handle_count,
        current_process_memory_stats, current_topology_snapshot, current_user_ipc_endpoint,
        current_user_locale_name, current_user_sid, enable_per_monitor_v2_dpi,
        evaluate_live_fullscreen, open_directory_in_explorer, owner_only_sddl_for_sid,
        query_os_appearance, show_popup_menu,
    };
    use tracing::{debug, error, info, warn};

    use crate::bootstrap::{
        CliOptions, RunnerDirectories, UPDATE_CHECK_COMPILED_IN, init_rolling_logging,
        install_panic_hook, logs_dir_for, runtime_state_needs_explorer_recovery,
    };
    use crate::overlay::WindowsDebugOverlay;
    use crate::runtime::{
        CoreOrchestrator, HOTKEY_ID_OPEN_SETTINGS, HOTKEY_ID_QUICK_HIDE_ZONES,
        HOTKEY_ID_TOGGLE_DOCK, HostSideEffect, HotkeyAction, IpcBridgeServer, RunnerWakeEvent,
    };
    use crate::tray::TrayAction;

    const DEBUG_HUD_REFRESH_INTERVAL_MS: u32 = 500;
    const TRAY_ICON_ID: u32 = 1;

    pub(super) fn run_windows_core_runner(opts: CliOptions) -> i32 {
        let startup_begin = Instant::now();

        // 1. Initialize COM STA + OLE and PerMonitorV2 DPI before creating any HWND.
        let _sta_guard = match StaApartmentGuard::init() {
            Ok(guard) => guard,
            Err(err) => {
                eprintln!("ItsJustADock failed to initialize COM STA: {err}");
                return 1;
            }
        };
        let _ = enable_per_monitor_v2_dpi();

        // 2. Single-instance Named Mutex check (`FR-CORE-03`): if another Core
        //    Runner is already active for this Windows user, forward command over
        //    the SDDL Named Pipe and exit cleanly with code 0.
        let _instance_guard = if opts.pipe_name.is_none() {
            match SingleInstanceGuard::acquire_for_current_user() {
                Ok(SingleInstanceLock::Acquired(guard)) => Some(guard),
                Ok(SingleInstanceLock::AlreadyRunning) => {
                    forward_to_running_instance(&opts);
                    return 0;
                }
                Err(err) => {
                    eprintln!("ItsJustADock single-instance check failed: {err}");
                    return 1;
                }
            }
        } else {
            None
        };

        // 3. Resolve Standard / Portable / `--config-dir` storage paths and open ConfigStore.
        let dirs = RunnerDirectories::detect();
        let store = match dirs.open_config_store(opts.config_dir.as_deref()) {
            Ok(store) => store,
            Err(err) => {
                eprintln!("ItsJustADock failed to open configuration store: {err}");
                return 1;
            }
        };

        let logs_dir = logs_dir_for(store.paths());
        let runtime_state_path = store.paths().runtime_state_file.clone();

        // 4. Initialize non-blocking local rolling logs (5 rotated files) & panic hook.
        let _logging_guard = match init_rolling_logging(&logs_dir, opts.log_level) {
            Ok(guard) => Some(guard),
            Err(err) => {
                eprintln!("ItsJustADock warning: rolling logging unavailable: {err}");
                None
            }
        };
        install_panic_hook(logs_dir.clone(), runtime_state_path.clone(), None);

        if runtime_state_needs_explorer_recovery(&runtime_state_path) {
            warn!(
                path = %runtime_state_path.display(),
                "detected explorer_icons_hidden_by_app=true from previous session"
            );
        }

        // 5. Capture initial OS locale, EDID display topology, and OS appearance.
        let os_locale = current_user_locale_name();
        let topology = current_topology_snapshot()
            .unwrap_or_else(|_| DisplayTopologySnapshot::from_monitors(Vec::new()));
        let os_appearance = query_os_appearance().unwrap_or_else(|_| OsAppearanceState::default());

        let mut orchestrator = CoreOrchestrator::new(
            store,
            os_appearance,
            topology,
            os_locale,
            opts.locale.clone(),
            opts.debug_overlay,
        );

        // 6. Create hidden top-level Win32 STA control host (receives TaskbarCreated,
        //    WM_HOTKEY, WM_DISPLAYCHANGE, WM_SETTINGCHANGE, WM_POWERBROADCAST, WM_APP_WAKE).
        let host_title = orchestrator.localizer().text("app-name");
        let host = match CoreMessageHost::create(&host_title) {
            Ok(host) => host,
            Err(err) => {
                error!(error = %err, "failed to create CoreMessageHost");
                return 1;
            }
        };

        // 7. Register System Tray icon (`Shell_NotifyIconW` v4) unless `--no-tray`.
        let mut tray = if opts.no_tray {
            None
        } else {
            create_tray_icon(&host, &orchestrator)
        };

        // 8. Register zero-hook global hotkeys (`RegisterHotKey`).
        let mut hotkeys = HotkeyRegistry::new(Some(host.window_id()));
        sync_hotkeys(&mut hotkeys, &mut orchestrator);

        // 9. Start reactive OS appearance & Battery Saver listener.
        let _appearance_listener =
            OsAppearanceListener::start_with_wakeup(host.window_id(), WM_APP_APPEARANCE)
                .map_err(|err| {
                    warn!(error = %err, "reactive OsAppearanceListener unavailable; relying on WM_SETTINGCHANGE");
                })
                .ok();

        // 10. Start shared `SetWinEventHook` window observer (coalesced dirty flag).
        let fullscreen_dirty = Arc::new(AtomicBool::new(false));
        let fs_dirty_cb = Arc::clone(&fullscreen_dirty);
        let fs_wake = host.wake_handle();
        let _window_observer = WindowEventObserver::install(
            WinEventObserverConfig::fullscreen_and_layout(),
            move |event| {
                if event.kind.affects_layout_or_fullscreen()
                    && !fs_dirty_cb.swap(true, Ordering::AcqRel)
                {
                    let _ = fs_wake.wake();
                }
            },
        )
        .map_err(|err| {
            warn!(error = %err, "WindowEventObserver unavailable; fullscreen auto-pause degraded");
        })
        .ok();

        // 11. Start `notify 9.0` debounced config watcher with zero-polling wakeups.
        let watcher_wake = host.wake_handle();
        let config_watcher = ConfigWatcher::start_with_wakeup(
            orchestrator.store().paths().clone(),
            orchestrator.store().hash_tracker(),
            Duration::from_millis(DEFAULT_DEBOUNCE_MS),
            move || {
                let _ = watcher_wake.wake();
            },
        )
        .map_err(|err| {
            warn!(error = %err, "ConfigWatcher failed to start; live file reload disabled");
        })
        .ok();

        // 12. Start SDDL-locked Named Pipe IPC server on lightweight MTA thread.
        let (wake_tx, wake_rx) = mpsc::channel::<RunnerWakeEvent>();
        let ipc_server = match build_pipe_config(opts.pipe_name.as_deref()) {
            Ok(cfg) => match IpcBridgeServer::start(cfg, wake_tx, host.wake_handle()) {
                Ok(server) => Some(server),
                Err(err) => {
                    warn!(error = %err, "Named Pipe IPC server failed to bind");
                    None
                }
            },
            Err(err) => {
                warn!(error = %err, "failed to configure Named Pipe IPC endpoint");
                None
            }
        };

        // 13. Lazy `--debug-overlay` HUD (remains `None` -> 0 GPU overhead unless enabled).
        let mut debug_hud: Option<WindowsDebugOverlay> = None;

        // Drain initial startup side effects (e.g., `--debug-overlay` flag at launch).
        apply_side_effects(
            &host,
            &mut orchestrator,
            &mut tray,
            &mut hotkeys,
            &mut debug_hud,
            &dirs,
            &logs_dir,
            ipc_server.as_ref().map(IpcBridgeServer::pipe_name),
        );

        if let Some(smoke_ms) = opts.smoke_exit_ms {
            let _ = host.set_timer(SMOKE_EXIT_TIMER_ID, smoke_ms);
        }

        let startup_ms = startup_begin.elapsed().as_millis();
        info!(
            version = env!("CARGO_PKG_VERSION"),
            startup_ms,
            locale = orchestrator.localizer().locale().tag(),
            monitors = orchestrator.topology().monitors.len(),
            store_build = !UPDATE_CHECK_COMPILED_IN,
            debug_overlay = orchestrator.debug_overlay_enabled(),
            "ItsJustADock Core Runner ready"
        );

        // 14. Enter wake-on-demand Win32 STA `GetMessageW` loop (0.0% idle CPU).
        let loop_result = host.run_loop(|event| match event {
            CoreHostEvent::Wake => {
                // Drain IPC requests & session disconnects.
                while let Ok(msg) = wake_rx.try_recv() {
                    match msg {
                        RunnerWakeEvent::IpcRequest {
                            session_id,
                            envelope,
                            reply_tx,
                        } => {
                            let ram = query_private_ram_bytes();
                            let replies =
                                orchestrator.handle_ipc_envelope(session_id, *envelope, ram);
                            let _ = reply_tx.send(replies);
                        }
                        RunnerWakeEvent::IpcSessionClosed { session_id } => {
                            orchestrator.on_ipc_session_disconnected(session_id);
                        }
                        RunnerWakeEvent::ConfigWatch(ev) => {
                            orchestrator.handle_config_watch_event(ev);
                        }
                    }
                }

                // Drain debounced ConfigWatcher notifications.
                if let Some(ref watcher) = config_watcher {
                    while let Some(watch_event) = watcher.try_recv() {
                        orchestrator.handle_config_watch_event(watch_event);
                    }
                }

                // Evaluate coalesced Hybrid Fullscreen Auto-Pause update if dirty.
                if fullscreen_dirty.swap(false, Ordering::AcqRel) {
                    let eval_cfg = orchestrator.fullscreen_evaluation_config();
                    if let Ok(report) =
                        evaluate_live_fullscreen(&orchestrator.topology().monitors, &eval_cfg)
                    {
                        let _ = orchestrator.handle_fullscreen_report(&report);
                    }
                }

                apply_side_effects(
                    &host,
                    &mut orchestrator,
                    &mut tray,
                    &mut hotkeys,
                    &mut debug_hud,
                    &dirs,
                    &logs_dir,
                    ipc_server.as_ref().map(IpcBridgeServer::pipe_name),
                )
            }
            CoreHostEvent::Tray(tray_event) => {
                match tray_event.kind {
                    TrayCallbackKind::Select | TrayCallbackKind::KeySelect => {
                        orchestrator.handle_tray_action(TrayAction::OpenSettings);
                    }
                    TrayCallbackKind::ContextMenu => {
                        let menu_items = orchestrator.build_tray_menu();
                        match show_popup_menu(
                            host.window_id(),
                            tray_event.anchor_x,
                            tray_event.anchor_y,
                            &menu_items,
                        ) {
                            Ok(Some(cmd_id)) => {
                                if let Some(action) = TrayAction::from_command_id(cmd_id) {
                                    orchestrator.handle_tray_action(action);
                                }
                            }
                            Ok(None) => {}
                            Err(err) => warn!(error = %err, "failed to display tray popup menu"),
                        }
                    }
                    TrayCallbackKind::Other(_) => {}
                }

                apply_side_effects(
                    &host,
                    &mut orchestrator,
                    &mut tray,
                    &mut hotkeys,
                    &mut debug_hud,
                    &dirs,
                    &logs_dir,
                    ipc_server.as_ref().map(IpcBridgeServer::pipe_name),
                )
            }
            CoreHostEvent::TaskbarCreated => {
                info!("received TaskbarCreated broadcast; restoring tray icon");
                if let Some(ref mut icon) = tray
                    && let Err(err) = icon.recreate_after_taskbar_created()
                {
                    warn!(error = %err, "failed to recreate tray icon after Explorer restart");
                }
                CoreLoopControl::Continue
            }
            CoreHostEvent::Hotkey { id } => {
                if let Some(action) = HotkeyAction::from_id(id) {
                    orchestrator.handle_hotkey_action(action);
                }
                apply_side_effects(
                    &host,
                    &mut orchestrator,
                    &mut tray,
                    &mut hotkeys,
                    &mut debug_hud,
                    &dirs,
                    &logs_dir,
                    ipc_server.as_ref().map(IpcBridgeServer::pipe_name),
                )
            }
            CoreHostEvent::DisplayChanged => {
                if let Ok(next_topology) = current_topology_snapshot() {
                    let _ = orchestrator.handle_monitors_changed(next_topology);
                }
                apply_side_effects(
                    &host,
                    &mut orchestrator,
                    &mut tray,
                    &mut hotkeys,
                    &mut debug_hud,
                    &dirs,
                    &logs_dir,
                    ipc_server.as_ref().map(IpcBridgeServer::pipe_name),
                )
            }
            CoreHostEvent::AppearanceChanged(reason) => {
                debug!(?reason, "OS appearance change notification received");
                if let Ok(state) = query_os_appearance() {
                    let _ = orchestrator.handle_os_appearance_change(state);
                }
                apply_side_effects(
                    &host,
                    &mut orchestrator,
                    &mut tray,
                    &mut hotkeys,
                    &mut debug_hud,
                    &dirs,
                    &logs_dir,
                    ipc_server.as_ref().map(IpcBridgeServer::pipe_name),
                )
            }
            CoreHostEvent::Timer { id } => {
                if id == SMOKE_EXIT_TIMER_ID {
                    host.kill_timer(SMOKE_EXIT_TIMER_ID);
                    info!("smoke-exit timer elapsed; initiating clean shutdown");
                    return CoreLoopControl::Exit;
                }
                if id == DEBUG_HUD_TIMER_ID {
                    refresh_debug_hud(&orchestrator, &mut debug_hud);
                }
                CoreLoopControl::Continue
            }
            CoreHostEvent::SessionEnding | CoreHostEvent::Quit => CoreLoopControl::Exit,
        });

        // 15. Clean deterministic RAII teardown.
        host.kill_timer(DEBUG_HUD_TIMER_ID);
        host.kill_timer(SMOKE_EXIT_TIMER_ID);
        drop(debug_hud);
        orchestrator.shutdown();
        if let Some(ref server) = ipc_server {
            server.request_shutdown();
        }
        drop(wake_rx);
        drop(ipc_server);
        drop(config_watcher);
        drop(hotkeys);
        drop(tray);

        match loop_result {
            Ok(()) => {
                info!("ItsJustADock Core Runner exited cleanly");
                0
            }
            Err(err) => {
                error!(error = %err, "Core Runner STA message loop exited with error");
                1
            }
        }
    }

    fn forward_to_running_instance(opts: &CliOptions) {
        let client = NamedPipeClient::new().with_connect_timeout(Duration::from_secs(2));
        let Ok(mut conn) = client.connect_for_current_user() else {
            return;
        };
        let command = if opts.debug_overlay {
            IpcCommand::ToggleDebugOverlay {
                enabled: Some(true),
            }
        } else {
            IpcCommand::FocusSettings { page: None }
        };
        let envelope = IpcEnvelope::command(1, command);
        let _ = conn.send(&envelope);
        let _ = conn.recv();
        let _ = conn.close();
    }

    fn create_tray_icon(
        host: &CoreMessageHost,
        orchestrator: &CoreOrchestrator,
    ) -> Option<TrayIcon> {
        let icon = match BorrowedIcon::stock_application() {
            Ok(icon) => icon,
            Err(err) => {
                warn!(error = %err, "failed to load stock tray icon");
                return None;
            }
        };
        let config =
            TrayIconConfig::new(host.window_id(), TRAY_ICON_ID, orchestrator.tray_tooltip())
                .with_callback_message(WM_APP_TRAY);

        match TrayIcon::create(config, icon) {
            Ok(tray) => Some(tray),
            Err(err) => {
                warn!(error = %err, "failed to register System Tray icon");
                None
            }
        }
    }

    fn sync_hotkeys(registry: &mut HotkeyRegistry, orchestrator: &mut CoreOrchestrator) {
        registry.unregister_all();
        let cfg = orchestrator.store().snapshot().app.hotkeys.clone();
        let bindings = [
            (HOTKEY_ID_TOGGLE_DOCK, "toggle_dock", cfg.toggle_dock),
            (
                HOTKEY_ID_QUICK_HIDE_ZONES,
                "quick_hide_zones",
                cfg.quick_hide_zones,
            ),
            (HOTKEY_ID_OPEN_SETTINGS, "open_settings", cfg.open_settings),
        ];

        for (id, action, chord) in bindings {
            let trimmed = chord.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Err(err) = registry.register_chord(id, action, trimmed) {
                warn!(action, chord = trimmed, error = %err, "invalid global hotkey chord skipped");
            }
        }

        orchestrator.set_hotkey_conflicts(registry.ipc_conflicts());
    }

    fn build_pipe_config(custom_pipe: Option<&str>) -> ijad_win32::Win32Result<NamedPipeConfig> {
        if let Some(name) = custom_pipe {
            let sid = current_user_sid()?;
            let sddl = owner_only_sddl_for_sid(&sid)?;
            NamedPipeConfig::custom(name, &sddl)
        } else {
            let endpoint = current_user_ipc_endpoint()?;
            Ok(NamedPipeConfig::from_endpoint(&endpoint))
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_side_effects(
        host: &CoreMessageHost,
        orchestrator: &mut CoreOrchestrator,
        tray: &mut Option<TrayIcon>,
        hotkeys: &mut HotkeyRegistry,
        debug_hud: &mut Option<WindowsDebugOverlay>,
        dirs: &RunnerDirectories,
        logs_dir: &Path,
        pipe_name: Option<&str>,
    ) -> CoreLoopControl {
        let effects = orchestrator.drain_side_effects();
        let mut should_exit = orchestrator.shutdown_requested();

        for effect in effects {
            match effect {
                HostSideEffect::SyncHotkeys => {
                    sync_hotkeys(hotkeys, orchestrator);
                }
                HostSideEffect::SyncDebugOverlay { enabled } => {
                    sync_debug_hud(host, orchestrator, debug_hud, enabled);
                }
                HostSideEffect::UpdateTrayTooltip { tooltip } => {
                    if let Some(icon) = tray.as_mut() {
                        let _ = icon.update_tooltip(tooltip);
                    }
                }
                HostSideEffect::OpenConfigFolder => {
                    let target = orchestrator.store().paths().sync_root.clone();
                    let _ = std::fs::create_dir_all(&target);
                    if let Err(err) = open_directory_in_explorer(&target) {
                        warn!(path = %target.display(), error = %err, "failed to open config folder");
                    }
                }
                HostSideEffect::OpenLogsFolder => {
                    let _ = std::fs::create_dir_all(logs_dir);
                    if let Err(err) = open_directory_in_explorer(logs_dir) {
                        warn!(path = %logs_dir.display(), error = %err, "failed to open logs folder");
                    }
                }
                HostSideEffect::LaunchSettings { page } => {
                    launch_settings_process(&dirs.settings_exe, pipe_name, page.as_deref());
                }
                HostSideEffect::RequestShutdown => {
                    should_exit = true;
                }
            }
        }

        if should_exit {
            CoreLoopControl::Exit
        } else {
            CoreLoopControl::Continue
        }
    }

    fn sync_debug_hud(
        host: &CoreMessageHost,
        orchestrator: &CoreOrchestrator,
        debug_hud: &mut Option<WindowsDebugOverlay>,
        enabled: bool,
    ) {
        if !enabled {
            host.kill_timer(DEBUG_HUD_TIMER_ID);
            if debug_hud.take().is_some() {
                info!("torn down lazy --debug-overlay HUD and released GPU context");
            }
            return;
        }

        if debug_hud.is_some() {
            refresh_debug_hud(orchestrator, debug_hud);
            return;
        }

        let (work_area, dpi) = orchestrator.topology().monitors.first().map_or(
            (RectPx::from_xywh(0, 0, 1920, 1080), DpiScale::STANDARD),
            |m| (m.work_area_px, m.dpi),
        );

        let metrics = collect_live_hud_metrics(orchestrator, None);
        match WindowsDebugOverlay::create(
            work_area,
            dpi,
            &metrics,
            orchestrator.resolved_theme(),
            orchestrator.localizer(),
        ) {
            Ok(hud) => {
                *debug_hud = Some(hud);
                let _ = host.set_timer(DEBUG_HUD_TIMER_ID, DEBUG_HUD_REFRESH_INTERVAL_MS);
                info!("initialized lazy --debug-overlay HUD");
            }
            Err(err) => {
                warn!(error = %err, "failed to create --debug-overlay HUD window");
            }
        }
    }

    fn refresh_debug_hud(
        orchestrator: &CoreOrchestrator,
        debug_hud: &mut Option<WindowsDebugOverlay>,
    ) {
        let Some(hud) = debug_hud.as_mut() else {
            return;
        };
        let metrics = collect_live_hud_metrics(orchestrator, Some(hud));
        if let Err(err) = hud.refresh(
            &metrics,
            orchestrator.resolved_theme(),
            orchestrator.localizer(),
        ) {
            warn!(error = %err, "failed to refresh --debug-overlay HUD");
        }
    }

    fn collect_live_hud_metrics(
        orchestrator: &CoreOrchestrator,
        hud: Option<&WindowsDebugOverlay>,
    ) -> crate::overlay::DebugOverlayMetrics {
        let (gpu_generation, gpu_backend, frame_time_ms, fps) = match hud {
            Some(active) => {
                let (gen_id, backend) = active.gpu_info();
                let ms = active.last_frame_ms();
                let computed_fps = if ms > 0.0 {
                    (1000.0 / ms).min(240.0)
                } else {
                    0.0
                };
                (Some(gen_id), Some(backend), ms, computed_fps)
            }
            None => (None, None, 0.0, 0.0),
        };

        let handles = current_process_handle_count().unwrap_or(0);
        let ram = query_private_ram_bytes();
        let snap = orchestrator.build_state_snapshot(ram);

        crate::overlay::DebugOverlayMetrics {
            frame_time_ms,
            fps,
            gpu_generation,
            gpu_backend,
            fullscreen_active: orchestrator.is_fullscreen_paused(),
            fullscreen_paused_monitors: usize::from(orchestrator.is_fullscreen_paused()),
            process_handle_count: handles,
            private_working_set_bytes: ram,
            active_flavour: snap.active_flavour,
            monitor_count: snap.monitors.len(),
            topology_fingerprint: snap.topology_fingerprint,
            modules: snap.modules,
        }
    }

    fn query_private_ram_bytes() -> u64 {
        current_process_memory_stats()
            .map(|stats| stats.private_usage_bytes)
            .unwrap_or(0)
    }

    fn launch_settings_process(settings_exe: &Path, pipe_name: Option<&str>, page: Option<&str>) {
        if !settings_exe.is_file() {
            debug!(
                path = %settings_exe.display(),
                "itsjustadock-settings.exe not yet present next to Core Runner"
            );
            return;
        }
        let mut cmd = Command::new(settings_exe);
        if let Some(pipe) = pipe_name {
            cmd.arg("--pipe").arg(pipe);
        }
        if let Some(p) = page {
            cmd.arg("--page").arg(p);
        }
        if let Err(err) = cmd.spawn() {
            warn!(path = %settings_exe.display(), error = %err, "failed to launch Settings UI");
        }
    }
}
