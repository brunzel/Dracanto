//! Hardware-acceleration preference/override/failure-cache tests
//! (FFmpeg-independent — pure `rsing-platform` logic).

use rsing_platform::hwaccel as prefs;

/// Single test function: env vars are process-global and these cases
/// conflict if run in parallel.
#[test]
fn preferences_override_and_session_cache() {
    prefs::reset_state();

    // --- env override: disabled --------------------------------------------
    std::env::set_var("RSING_VIDEO_HWACCEL", "none");
    assert!(prefs::preferred_hwaccel_types().is_empty());
    for v in ["off", "software", "sw", "0", "false"] {
        std::env::set_var("RSING_VIDEO_HWACCEL", v);
        assert!(prefs::preferred_hwaccel_types().is_empty(), "{v}");
    }

    // --- env override: auto/empty -> per-OS list ----------------------------
    std::env::set_var("RSING_VIDEO_HWACCEL", "auto");
    let auto = prefs::preferred_hwaccel_types();
    assert!(!auto.is_empty());
    if cfg!(target_os = "macos") {
        assert_eq!(auto, ["videotoolbox"]);
    } else if cfg!(target_os = "windows") {
        assert_eq!(auto, ["d3d11va", "dxva2", "qsv", "cuda", "vulkan"]);
    } else if rsing_platform::display::is_jetson() {
        assert_eq!(auto, ["jetson"]);
    } else {
        assert_eq!(auto.first().map(String::as_str), Some("cuda"));
    }
    std::env::remove_var("RSING_VIDEO_HWACCEL");
    assert_eq!(prefs::preferred_hwaccel_types(), auto);

    // --- candidate loop with failure cache ----------------------------------
    let supported_all = |_n: &str| true;
    let supported_none = |_n: &str| false;

    prefs::reset_state();
    std::env::set_var("RSING_VIDEO_HWACCEL", "alpha,beta,gamma");
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_all).as_deref(),
        Some("alpha")
    );
    prefs::mark_hwaccel_ok("alpha");

    // alpha ok -> still offered (no failure recorded):
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_all).as_deref(),
        Some("alpha")
    );
    prefs::mark_hwaccel_failed("alpha");
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_all).as_deref(),
        Some("beta")
    );
    prefs::mark_hwaccel_failed("beta");
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_all).as_deref(),
        Some("gamma")
    );
    prefs::mark_hwaccel_failed("gamma");
    // All failed -> None.
    assert_eq!(prefs::next_hwaccel_candidate(&supported_all), None);

    // Supported filter skips types the FFmpeg build lacks.
    prefs::reset_state();
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_none),
        None,
        "no candidates when nothing is supported"
    );
    assert_eq!(
        prefs::next_hwaccel_candidate(&|n: &str| n == "beta").as_deref(),
        Some("beta")
    );

    prefs::reset_state();
    // Unclear failures: the same file counts once, a success starts over.
    for _ in 0..10 {
        assert!(!prefs::mark_hwaccel_suspect("alpha", "a.mp4"));
    }
    assert!(!prefs::mark_hwaccel_suspect("alpha", "b.mp4"));
    prefs::mark_hwaccel_ok("alpha");
    assert!(!prefs::mark_hwaccel_suspect("alpha", "a.mp4"));
    assert!(!prefs::mark_hwaccel_suspect("beta", "b.mp4"));
    assert!(!prefs::mark_hwaccel_suspect("alpha", "b.mp4"));
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_all).as_deref(),
        Some("alpha")
    );
    // The third different file in a row gives up the type.
    assert!(prefs::mark_hwaccel_suspect("alpha", "c.mp4"));
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_all).as_deref(),
        Some("beta")
    );

    // A chip without a codec stays in use for the others.
    prefs::reset_state();
    for file in ["a.mp4", "b.mp4", "c.mp4"] {
        assert!(!prefs::is_given_up("alpha hevc"));
        prefs::mark_hwaccel_suspect("alpha hevc", file);
    }
    assert!(prefs::is_given_up("alpha hevc"));
    assert!(!prefs::is_given_up("alpha h264"));
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_all).as_deref(),
        Some("alpha")
    );

    // Reset clears the cache.
    prefs::reset_state();
    assert_eq!(
        prefs::next_hwaccel_candidate(&supported_all).as_deref(),
        Some("alpha")
    );
    std::env::remove_var("RSING_VIDEO_HWACCEL");
}
