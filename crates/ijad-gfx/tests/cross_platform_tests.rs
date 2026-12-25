//! Tier 1 cross-platform deterministic unit & integration tests for `ijad-gfx`
//! (runs on both Linux and Windows `x64` / `ARM64`).

use std::sync::atomic::{AtomicUsize, Ordering};

use accesskit::{Action, ActionRequest, NodeId, Role, TreeId};
use ijad_core::{
    AccentSource, ColorMode, DpiScale, EdgeInsetsDip, FlavourId, HighContrastPalette,
    OsAppearanceState, PointDip, RectDip, RectPx, ResolvedColorMode, Rgba8, ScreenEdge, SizeDip,
    WindowRole, WindowSpec, WindowZOrder,
};
use ijad_flavour::{FlavourRegistry, ThemeOverrides, ThemeResolveInput, resolve_theme};
use ijad_gfx::{
    A11yActionQueue, A11yNodeSpec, A11yTreeSnapshot, BackdropMaterialSpec, BitmapCacheKey,
    BoundedLruCache, CpuBitmap, DeviceLostReason, DeviceRecoveryState, GenerationId,
    GpuBackendKind, GpuBitmapCache, HRESULT_D2DERR_RECREATE_TARGET, HRESULT_DXGI_DEVICE_HUNG,
    HRESULT_DXGI_DEVICE_REMOVED, HRESULT_DXGI_DEVICE_RESET, HRESULT_DXGI_DRIVER_INTERNAL_ERROR,
    HitTestDecision, HitTestPolicy, LayoutNodeMeta, LayoutTree, OverlayWindowConfig, ROOT_NODE_ID,
    RgbaImage, SharedA11yState, TwoTierBitmapCache, WIN32_WS_EX_NOACTIVATE,
    WIN32_WS_EX_NOREDIRECTIONBITMAP, WIN32_WS_EX_TOOLWINDOW, WIN32_WS_EX_TOPMOST,
    WIN32_WS_EX_TRANSPARENT, WIN32_WS_POPUP, build_reference_card_scene, compare_golden_images,
    decode_rgba_png, dip_rect_to_a11y_rect, edge_flex_style, encode_rgba_png, fixed_dip_style,
    flex_direction_for_edge,
};
use taffy::prelude::{FlexDirection, Style};

fn resolve_builtin(
    id: FlavourId,
    color_mode: ResolvedColorMode,
    os_state: OsAppearanceState,
) -> std::sync::Arc<ijad_flavour::ResolvedTheme> {
    let registry = FlavourRegistry::with_builtins();
    let mut os = os_state;
    os.color_mode = color_mode;
    let overrides = ThemeOverrides::default();
    let input = ThemeResolveInput {
        registry: &registry,
        active_flavour: &id,
        color_mode: ColorMode::Auto,
        accent_source: AccentSource::FollowWindows,
        os_state: &os,
        global_overrides: &overrides,
        module_overrides: &overrides,
    };
    resolve_theme(&input)
}

#[test]
fn generation_id_and_device_loss_classification_are_monotonic() {
    assert_eq!(GenerationId::new(0), GenerationId::INITIAL);
    assert_eq!(GenerationId::INITIAL.raw(), 1);
    assert_eq!(GenerationId::INITIAL.next().raw(), 2);

    assert_eq!(
        DeviceLostReason::from_hresult(HRESULT_DXGI_DEVICE_REMOVED),
        Some(DeviceLostReason::DeviceRemoved)
    );
    assert_eq!(
        DeviceLostReason::from_hresult(HRESULT_DXGI_DEVICE_RESET),
        Some(DeviceLostReason::DeviceReset)
    );
    assert_eq!(
        DeviceLostReason::from_hresult(HRESULT_DXGI_DEVICE_HUNG),
        Some(DeviceLostReason::DeviceHung)
    );
    assert_eq!(
        DeviceLostReason::from_hresult(HRESULT_DXGI_DRIVER_INTERNAL_ERROR),
        Some(DeviceLostReason::DriverInternalError)
    );
    assert_eq!(
        DeviceLostReason::from_hresult(HRESULT_D2DERR_RECREATE_TARGET),
        Some(DeviceLostReason::RecreateTarget)
    );
    assert!(!DeviceLostReason::is_device_lost_hresult(0));
    assert!(!DeviceLostReason::is_device_lost_hresult(
        0x8007_0057_u32 as i32
    ));

    let mut state = DeviceRecoveryState::new(GpuBackendKind::Hardware);
    let g1 = state.generation();
    assert!(state.is_resource_current(g1));
    assert_eq!(state.recovery_count(), 0);

    let report = state.record_recovery(
        DeviceLostReason::DeviceReset,
        GpuBackendKind::Warp,
        true,
        12,
        4,
        18_500,
    );
    assert_eq!(report.previous_generation, g1);
    assert_eq!(report.new_generation, GenerationId::new(2));
    assert!(report.fell_back_to_warp);
    assert!(!state.is_resource_current(g1));
    assert!(state.is_resource_current(report.new_generation));
    assert_eq!(state.backend(), GpuBackendKind::Warp);
    assert_eq!(state.recovery_count(), 1);
}

#[test]
fn bounded_lru_cache_evicts_by_entry_count_and_byte_budget() {
    let mut lru: BoundedLruCache<&'static str, u32> = BoundedLruCache::new(2, 100);
    assert!(lru.insert("a", 1, 40));
    assert!(lru.insert("b", 2, 40));
    // Touch "a" so "b" becomes least-recently-used.
    assert_eq!(lru.get(&"a"), Some(&1));

    // Inserting "c" exceeds max_entries (2) -> evicts "b", keeps "a" and "c".
    assert!(lru.insert("c", 3, 40));
    assert!(lru.contains_key(&"a"));
    assert!(!lru.contains_key(&"b"));
    assert!(lru.contains_key(&"c"));
    assert_eq!(lru.total_bytes(), 80);

    // Oversized item (> max_bytes) is rejected without corrupting existing entries.
    assert!(!lru.insert("huge", 99, 101));
    assert_eq!(lru.len(), 2);

    // Inserting 70-byte entry forces byte-budget eviction of oldest ("a").
    assert!(lru.insert("d", 4, 70));
    assert!(!lru.contains_key(&"a"));
    assert!(!lru.contains_key(&"c"));
    assert!(lru.contains_key(&"d"));
    assert_eq!(lru.total_bytes(), 70);
    assert!(lru.stats().evictions >= 3);
}

#[test]
fn two_tier_bitmap_cache_purges_gpu_on_device_loss_while_keeping_cpu_warm() {
    let mut cache: TwoTierBitmapCache<u64> =
        TwoTierBitmapCache::new(GenerationId::INITIAL, 16, 1024 * 1024, 16, 1024 * 1024);

    let key = BitmapCacheKey::new("app:terminal", 32, 32, DpiScale::STANDARD);
    let cpu_loads = AtomicUsize::new(0);
    let gpu_uploads = AtomicUsize::new(0);

    let tex1 = cache
        .resolve(
            &key,
            GenerationId::INITIAL,
            |k| {
                cpu_loads.fetch_add(1, Ordering::SeqCst);
                CpuBitmap::solid_color(
                    k.width_px,
                    k.height_px,
                    DpiScale::from_dpi(k.dpi),
                    Rgba8::rgb(10, 120, 220),
                )
            },
            |_cpu| {
                let id = gpu_uploads.fetch_add(1, Ordering::SeqCst) as u64 + 100;
                Ok(id)
            },
        )
        .expect("initial resolve must succeed");
    assert_eq!(tex1, 100);
    assert_eq!(cpu_loads.load(Ordering::SeqCst), 1);
    assert_eq!(gpu_uploads.load(Ordering::SeqCst), 1);

    // Second resolve at the same generation hits Tier-2 GPU directly.
    let tex1_hit = cache
        .resolve(
            &key,
            GenerationId::INITIAL,
            |_| panic!("Tier-2 hit must not invoke CPU loader"),
            |_| panic!("Tier-2 hit must not invoke GPU uploader"),
        )
        .expect("Tier-2 hit must succeed");
    assert_eq!(tex1_hit, 100);

    // Simulated GPU device loss bumps generation -> purges Tier-2 VRAM, preserves Tier-1 CPU.
    let gen2 = GenerationId::INITIAL.next();
    let purged = cache.on_device_lost(gen2);
    assert_eq!(purged, 1);
    assert_eq!(cache.gpu_stats().entries, 0);
    assert_eq!(cache.cpu_stats().entries, 1);

    // Resolve at gen2 re-uploads from warm Tier-1 CPU without hitting cpu_loader!
    let tex2 = cache
        .resolve(
            &key,
            gen2,
            |_| panic!("warm Tier-1 CPU hit must not re-invoke CPU loader"),
            |_cpu| {
                let id = gpu_uploads.fetch_add(1, Ordering::SeqCst) as u64 + 100;
                Ok(id)
            },
        )
        .expect("re-upload after device loss must succeed");
    assert_eq!(tex2, 101);
    assert_eq!(cpu_loads.load(Ordering::SeqCst), 1);
    assert_eq!(gpu_uploads.load(Ordering::SeqCst), 2);
}

#[test]
fn cpu_bitmap_premultiplies_straight_rgba_and_rejects_mismatched_lengths() {
    // 50% alpha red (200, 100, 50, 128) -> premultiplied BGRA
    let bmp = CpuBitmap::from_straight_rgba(1, 1, DpiScale::STANDARD, &[200, 100, 50, 128])
        .expect("1x1 RGBA must convert");
    assert_eq!(bmp.premultiplied_bgra(), &[25, 50, 100, 128]);

    let err = CpuBitmap::from_premultiplied_bgra(2, 2, DpiScale::STANDARD, vec![0u8; 8]);
    assert!(err.is_err());

    let mut gpu: GpuBitmapCache<&'static str> = GpuBitmapCache::default();
    assert!(gpu.insert(
        BitmapCacheKey::new("icon", 4, 4, DpiScale::STANDARD),
        "tex",
        GenerationId::INITIAL,
        64,
    ));
    // Accessing with a newer generation auto-purges stale VRAM.
    assert!(
        gpu.get(
            &BitmapCacheKey::new("icon", 4, 4, DpiScale::STANDARD),
            GenerationId::INITIAL.next()
        )
        .is_none()
    );
    assert_eq!(gpu.stats().entries, 0);
}

#[test]
fn taffy_layout_bridge_supports_four_edges_hit_testing_and_custom_measure() {
    assert_eq!(
        flex_direction_for_edge(ScreenEdge::Bottom),
        FlexDirection::Row
    );
    assert_eq!(flex_direction_for_edge(ScreenEdge::Top), FlexDirection::Row);
    assert_eq!(
        flex_direction_for_edge(ScreenEdge::Left),
        FlexDirection::Column
    );
    assert_eq!(
        flex_direction_for_edge(ScreenEdge::Right),
        FlexDirection::Column
    );

    let mut tree = LayoutTree::new();
    let item_a = tree
        .new_leaf(
            fixed_dip_style(48.0, 48.0),
            LayoutNodeMeta {
                tag: Some("item.a".to_owned()),
                hit_testable: true,
                intrinsic_size: None,
            },
        )
        .unwrap();
    let item_b = tree
        .new_leaf(
            Style::default(),
            LayoutNodeMeta {
                tag: Some("item.measured".to_owned()),
                hit_testable: true,
                intrinsic_size: None,
            },
        )
        .unwrap();
    let strip = tree
        .new_container(
            edge_flex_style(ScreenEdge::Bottom, 8.0, EdgeInsetsDip::uniform(10.0)),
            &[item_a, item_b],
            LayoutNodeMeta {
                tag: Some("dock.strip".to_owned()),
                hit_testable: true,
                intrinsic_size: None,
            },
        )
        .unwrap();

    let snap = tree
        .compute_with_measure(strip, SizeDip::new(300.0, 100.0), |node, _, _, _| {
            if node == item_b {
                SizeDip::new(64.0, 48.0)
            } else {
                SizeDip::default()
            }
        })
        .expect("layout compute must succeed");

    let a_bounds = snap.bounds_of(item_a).unwrap();
    let b_bounds = snap.bounds_of(item_b).unwrap();
    assert_eq!(a_bounds, RectDip::new(10.0, 10.0, 48.0, 48.0));
    assert_eq!(b_bounds, RectDip::new(66.0, 10.0, 64.0, 48.0));

    // Deepest paint-order hit-test selects child item over parent strip.
    let hit = snap.hit_test(PointDip::new(72.0, 20.0)).unwrap();
    assert_eq!(hit.node, item_b);
    assert_eq!(hit.tag.as_deref(), Some("item.measured"));

    // Flip container to vertical Left edge -> item_b stacks below item_a.
    tree.set_style(
        strip,
        edge_flex_style(ScreenEdge::Left, 8.0, EdgeInsetsDip::uniform(10.0)),
    )
    .unwrap();
    let vertical = tree
        .compute_with_measure(strip, SizeDip::new(100.0, 300.0), |node, _, _, _| {
            if node == item_b {
                SizeDip::new(48.0, 64.0)
            } else {
                SizeDip::default()
            }
        })
        .unwrap();
    assert_eq!(
        vertical.bounds_of(item_b).unwrap(),
        RectDip::new(10.0, 66.0, 48.0, 64.0)
    );
}

#[test]
fn overlay_window_styles_and_partial_click_through_hit_test_policy() {
    let spec = WindowSpec {
        title: "Dock".to_owned(),
        role: WindowRole::Overlay,
        bounds_px: RectPx::from_xywh(100, 900, 600, 96),
        z_order: WindowZOrder::Topmost,
        click_through: false,
        visible: false,
    };
    let cfg = OverlayWindowConfig::from_window_spec(&spec);
    assert!(cfg.enable_host_backdrop_attribute);

    let styles = cfg.compute_styles();
    assert_eq!(styles.style, WIN32_WS_POPUP);
    assert_ne!(styles.ex_style & WIN32_WS_EX_NOREDIRECTIONBITMAP, 0);
    assert_ne!(styles.ex_style & WIN32_WS_EX_TOOLWINDOW, 0);
    assert_ne!(styles.ex_style & WIN32_WS_EX_NOACTIVATE, 0);
    assert_ne!(styles.ex_style & WIN32_WS_EX_TOPMOST, 0);
    assert_eq!(styles.ex_style & WIN32_WS_EX_TRANSPARENT, 0);

    // Dock headroom above the active pill strip returns HTTRANSPARENT while strip returns HTCLIENT.
    let policy = HitTestPolicy {
        click_through: false,
        regions_dip: vec![RectDip::new(20.0, 32.0, 360.0, 56.0)],
    };
    let dpi_150 = DpiScale::from_dpi(144); // 1.5x scale
    // (30 DIP, 10 DIP) -> (45 px, 15 px) in empty zoom headroom => Transparent
    assert_eq!(
        policy.evaluate_px(45, 15, dpi_150),
        HitTestDecision::Transparent
    );
    // (40 DIP, 50 DIP) -> (60 px, 75 px) inside active Dock strip => Client
    assert_eq!(policy.evaluate_px(60, 75, dpi_150), HitTestDecision::Client);

    // Full click-through lock overrides all interactive regions.
    let locked = HitTestPolicy {
        click_through: true,
        regions_dip: policy.regions_dip,
    };
    assert_eq!(
        locked.evaluate_px(60, 75, dpi_150),
        HitTestDecision::Transparent
    );
}

#[test]
fn backdrop_material_policy_respects_all_four_flavours_and_os_overrides() {
    let normal_os = OsAppearanceState::default();

    let fluent = resolve_builtin(FlavourId::fluent(), ResolvedColorMode::Dark, normal_os);
    let fluent_mat = BackdropMaterialSpec::from_theme(&fluent, fluent.geometry.corner_radius_lg);
    assert!(fluent_mat.use_host_backdrop);
    assert!(fluent_mat.uses_rounded_rect_clip_fast_path());

    let glass = resolve_builtin(FlavourId::glass(), ResolvedColorMode::Dark, normal_os);
    let glass_mat = BackdropMaterialSpec::from_theme(&glass, glass.geometry.corner_radius_lg);
    assert!(glass_mat.use_host_backdrop);
    assert!(!glass_mat.uses_rounded_rect_clip_fast_path());

    let adwaita = resolve_builtin(FlavourId::adwaita(), ResolvedColorMode::Dark, normal_os);
    let adwaita_mat = BackdropMaterialSpec::from_theme(&adwaita, adwaita.geometry.corner_radius_lg);
    assert!(!adwaita_mat.use_host_backdrop);
    assert!(adwaita_mat.uses_rounded_rect_clip_fast_path());

    let breeze = resolve_builtin(FlavourId::breeze(), ResolvedColorMode::Light, normal_os);
    let breeze_mat = BackdropMaterialSpec::from_theme(&breeze, breeze.geometry.corner_radius_lg);
    assert!(breeze_mat.use_host_backdrop);
    assert!(breeze_mat.uses_rounded_rect_clip_fast_path());

    // High Contrast disables HostBackdropBrush even on Glass.
    let hc_os = OsAppearanceState {
        high_contrast: true,
        high_contrast_palette: Some(HighContrastPalette::default()),
        ..normal_os
    };
    let glass_hc = resolve_builtin(FlavourId::glass(), ResolvedColorMode::Dark, hc_os);
    let glass_hc_mat =
        BackdropMaterialSpec::from_theme(&glass_hc, glass_hc.geometry.corner_radius_lg);
    assert!(!glass_hc_mat.use_host_backdrop);

    // Transparency OFF downgrades blur to zero-cost solid surface.
    let eco_os = OsAppearanceState {
        transparency_enabled: false,
        ..normal_os
    };
    let fluent_eco = resolve_builtin(FlavourId::fluent(), ResolvedColorMode::Dark, eco_os);
    assert!(!BackdropMaterialSpec::from_theme(&fluent_eco, 12.0).use_host_backdrop);
}

#[test]
fn accesskit_tree_builder_scales_bounds_and_drains_actions() {
    let btn_id = NodeId(2);
    let snapshot = A11yTreeSnapshot {
        root_id: ROOT_NODE_ID,
        focus_id: NodeId(999), // Missing focus node falls back safely to root.
        nodes: vec![
            A11yNodeSpec::new(
                ROOT_NODE_ID,
                Role::Window,
                "ItsJustADock",
                RectDip::new(0.0, 0.0, 200.0, 80.0),
            )
            .with_children([btn_id]),
            A11yNodeSpec::new(
                btn_id,
                Role::Button,
                "Terminal",
                RectDip::new(10.0, 12.0, 48.0, 48.0),
            )
            .with_action(Action::Click)
            .with_action(Action::Focus),
        ],
    };

    let dpi_150 = DpiScale::from_dpi(144);
    let update = snapshot.to_tree_update(dpi_150);
    assert_eq!(update.focus, ROOT_NODE_ID);
    assert_eq!(update.nodes.len(), 2);
    let scaled_btn_rect = dip_rect_to_a11y_rect(RectDip::new(10.0, 12.0, 48.0, 48.0), dpi_150);
    assert_eq!(scaled_btn_rect.x0, 15.0);
    assert_eq!(scaled_btn_rect.y0, 18.0);
    assert_eq!(scaled_btn_rect.x1, 87.0);
    assert_eq!(scaled_btn_rect.y1, 90.0);

    let shared = SharedA11yState::new(snapshot, dpi_150);
    assert!(shared.build_tree_update().is_some());

    let queue = A11yActionQueue::new();
    queue.push(ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: btn_id,
        data: None,
    });
    assert_eq!(queue.len(), 1);
    let drained = queue.drain();
    assert_eq!(drained.len(), 1);
    assert_eq!(drained[0].target_node, btn_id);
    assert!(queue.is_empty());
}

#[test]
fn pure_rust_png_codec_round_trips_and_detects_corruption() {
    let mut pixels = Vec::with_capacity(8 * 4 * 4);
    for y in 0..4u8 {
        for x in 0..8u8 {
            pixels.extend_from_slice(&[x * 30, y * 60, 180, 255]);
        }
    }
    let img = RgbaImage::from_rgba(8, 4, pixels).unwrap();
    let encoded = encode_rgba_png(img.width(), img.height(), img.rgba_bytes()).unwrap();
    let decoded = decode_rgba_png(&encoded).unwrap();

    let diff = compare_golden_images(&decoded, &img, 0).unwrap();
    assert!(diff.is_exact_match());
    assert!(diff.is_within_tolerance());
    assert_eq!(diff.actual_hash, diff.expected_hash);

    // Flip one pixel by 2 units -> within tolerance 2, fails tolerance 1.
    let mut mutated = img.rgba_bytes().to_vec();
    mutated[0] = mutated[0].saturating_add(2);
    let img2 = RgbaImage::from_rgba(8, 4, mutated).unwrap();
    let tol2 = compare_golden_images(&img2, &img, 2).unwrap();
    assert!(tol2.is_within_tolerance());
    assert!(!tol2.is_exact_match());
    assert_eq!(tol2.max_channel_delta, 2);

    let tol1 = compare_golden_images(&img2, &img, 1).unwrap();
    assert!(!tol1.is_within_tolerance());
    assert_eq!(tol1.pixels_over_tolerance, 1);

    // Corrupt a payload byte -> CRC mismatch must error cleanly without panic.
    let mut corrupted = encoded;
    let mid = corrupted.len() / 2;
    corrupted[mid] ^= 0xFF;
    assert!(decode_rgba_png(&corrupted).is_err());
}

#[test]
fn reference_card_scene_builds_cleanly_for_all_flavours_with_debug_overlay() {
    let normal_os = OsAppearanceState::default();
    for id in [
        FlavourId::fluent(),
        FlavourId::glass(),
        FlavourId::adwaita(),
        FlavourId::breeze(),
    ] {
        for mode in [ResolvedColorMode::Dark, ResolvedColorMode::Light] {
            let theme = resolve_builtin(id.clone(), mode, normal_os);
            let fixture = build_reference_card_scene(&theme, DpiScale::from_dpi(144), true)
                .expect("reference card scene must build");
            assert!(!fixture.scene.commands.is_empty());
            assert!(!fixture.scene.debug_overlay_commands().is_empty());
            assert_eq!(fixture.bitmaps.len(), 1);
            assert!(!fixture.layout.hit_regions().is_empty());
        }
    }
}
