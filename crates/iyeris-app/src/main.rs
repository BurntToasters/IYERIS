//! IYERIS 4: normal launches open the Rune file-browser shell; explicit headless benchmark runs
//! retain the 100,000-entry synthetic list and grid.
//!
//! # Failure modes
//!
//! Written before the code; each item names what would show it. Modes 10-14 are on `main`.
//! 1. Rows missing or duplicated at a scroll offset: `virtual_rows` mounts the wrong window, or
//!    keys collide. Shown by `--tree` at `list-scrolled` (`file-050000` absent or duplicated).
//! 2. Wrong row selected: a row's `on_press` or the arrow keys write the wrong index. Shown by
//!    the `--snap` highlight landing on a row other than the selected entry.
//! 3. Grid column count wrong for the width: `cols` comes from the grid viewport. Shown by
//!    overflowing tiles or a short last row in `--snap --scene grid`; before layout `cols` is 0, so one column.
//! 4. Scrolling past the end: Up or Down move the selection outside `0..TOTAL`. Shown by a panic
//!    on index, or by the selection vanishing from the list.
//! 5. Label wrong for size or kind: a folder shows a byte size, a file shows none, or the unit is
//!    wrong at a boundary (1023 B, 1 KB, 1 MB). Shown in `--tree` labels and `--snap` text.
//! 6. Frame time too high at 100k rows: rebuilding every key or row per commit. Shown by Rune's
//!    per-frame timing line; `virtual_rows_version` is constant, so only mounted rows are built.
//! 7. Headless run needs a GPU or display: `--snap` or `--tree` fails without a GPU adapter or
//!    a display server. Shown as a startup error from `rune::run`, not as a wrong image.
//! 8. Scene does not scroll: `list-scrolled` sets the selection but `scroll_into_view` never
//!    runs, so 50,000 is invisible; shown by `--tree` lacking `folder-050000`.
//! 9. Stale grid column count: `cols` is written only when the view runs, so a resize leaves
//!    Up/Down stepping by the old count; shown by a grid selection jumping by the wrong tiles.

#![forbid(unsafe_code)]

mod model;
mod shell;
mod shell_actions;
mod shell_archive;
mod shell_batch_rename;
mod shell_chrome;
mod shell_columns;
mod shell_command_palette;
mod shell_delete;
mod shell_desktop;
mod shell_dual_pane;
mod shell_duplicates;
mod shell_file_drop;
mod shell_folder_icon_icons;
mod shell_folder_icon_picker;
mod shell_git_status;
mod shell_home;
mod shell_hover_card;
mod shell_inbound_clipboard;
mod shell_indexer;
mod shell_inspector_checksum;
mod shell_item_actions;
mod shell_open_with;
mod shell_operation_queue;
mod shell_permissions;
mod shell_permissions_view;
mod shell_preview;
mod shell_properties;
mod shell_quicklook;
mod shell_recovery;
mod shell_search;
mod shell_search_filters;
mod shell_settings;
mod shell_shortcuts;
mod shell_theme_editor;
mod shell_tour;
mod shell_transfer;
mod shell_utility;
mod shell_view;
mod shell_view_utility;
mod shell_watch;
mod shell_windows;
mod shell_zoom;
mod view;

use rune::AppSpec;

/// Entry point: honor the elevated helper, then select the isolated headless spike or native shell.
///
/// # Failure modes
///
/// 10. Elevated helper opens the GUI: check `--iyeris-elevated-transfer bogus-op ...` exits 1 with stderr.
/// 11. Core panics in `spawn_blocking`: entering a callback without Tokio aborts with "no reactor running".
/// 12. Headless rendering touches host paths: retain the process environment and use only the fixed fixture provider.
/// 13. Tokio runtime cannot start: `Builder::build` fails, so exit 1 with a useful error.
/// 14. `--minimized` opens a normal window: verify Rune's extra args and ready callback on native launch.
/// 15. A second launch races profile writes: acquire the v4 guard before `live_config` startup.
/// 16. Close releases the guard before jobs drain: a second instance may enter recovery too early.
/// 17. Bad review input reaches live profile: reject missing, unmarked, symlinked, or out-of-temp roots before opening.
/// 18. Review uses host settings or fabricated files: load seeded files/settings through the fixed provider.
/// 19. Review changes normal locking: plain launch keeps the guard; fixture mode never touches it.
fn main() {
    let args_os: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args_os
        .get(1)
        .is_some_and(|argument| argument == shell_preview::pdf::WORKER_MODE_ARGUMENT)
    {
        let exit_code = shell_preview::pdf::run_worker_mode(&args_os[2..]);
        std::process::exit(exit_code);
    }
    let args: Vec<String> = args_os
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    if args
        .iter()
        .skip(1)
        .any(|argument| argument == "--iyeris-native-window-fixture-check")
    {
        if args.iter().skip(1).all(|argument| {
            argument == "--iyeris-native-window-fixture-check" || argument == "--list-scenes"
        }) && args.len() <= 3
        {
            println!("IYERIS_NATIVE_WINDOW_FIXTURE_SUPPORTED_V1");
            return;
        }
        eprintln!("Native window fixture preflight accepts no other arguments");
        std::process::exit(2);
    }
    if let Some(result) = iyeris_core::elevated::handle_transfer_helper(&args) {
        match result {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    }
    let extra_args = rune::extra_args().to_vec();
    let review_root = match shell::review_fixture_root(&extra_args) {
        Ok(root) => root,
        Err(error) => {
            eprintln!("Invalid IYERIS Home review fixture: {error}");
            std::process::exit(2);
        }
    };
    let native_window_fixture_root = match shell::native_window_fixture_root(&extra_args) {
        Ok(root) => root,
        Err(error) => {
            eprintln!("Invalid IYERIS native window fixture: {error}");
            std::process::exit(2);
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("Failed to start the async runtime: {error}");
            std::process::exit(1);
        }
    };
    let headless = rune::is_headless();

    if let Some(root) = review_root {
        if headless {
            eprintln!("The IYERIS Home review fixture requires a visible window");
            std::process::exit(2);
        }
        let (home, locations) = shell::fixture_locations(&root);
        let config = shell::fixture_config(root, home, locations, shell::FixtureOptions::default());
        let result = {
            let _runtime_guard = runtime.enter();
            shell::run_fixture(config)
        };
        runtime.block_on(shell_preview::pdf::shutdown_running_workers());
        if let Err(error) = result {
            eprintln!("Failed to run the IYERIS Home review fixture: {error}");
            std::process::exit(1);
        }
        return;
    }

    if let Some(root) = native_window_fixture_root {
        if headless {
            eprintln!("The IYERIS native window fixture requires visible native windows");
            std::process::exit(2);
        }
        eprintln!("[Window] native fixture root={}", root.display());
        let (home, locations) = shell::fixture_locations(&root);
        let config = shell::native_window_fixture_config(root, home, locations);
        let live_run = {
            let _runtime_guard = runtime.enter();
            shell::run_live(config, false)
        };
        runtime.block_on(shell_preview::pdf::shutdown_running_workers());
        drop(runtime);
        if let Err(error) = live_run.finish_after_runtime() {
            eprintln!("Failed to run the IYERIS native window fixture: {error}");
            std::process::exit(1);
        }
        return;
    }

    let fixture_root = if headless {
        shell::fixture_root(&extra_args)
    } else {
        None
    };

    // Keep the benchmark scenes isolated from all profile paths and lifecycle setup.
    if headless && fixture_root.is_none() {
        let _guard = runtime.enter();
        rune::run(AppSpec {
            scenes: &[
                ("list", scene_list),
                ("grid", scene_grid),
                ("list-scrolled", scene_list_scrolled),
                ("grid-selected", scene_grid_selected),
            ],
            poll: Some(view::poll),
            on_key: Some(view::on_key),
            ..AppSpec::new("IYERIS", (960.0, 640.0), model::State::default, view::view)
        });
        return;
    }

    // Fixture locations stay inside the explicit fixture root and do not inspect host desktop folders.
    if let Some(root) = fixture_root {
        let (home, locations) = shell::fixture_locations(&root);
        let config = shell::fixture_config(
            root,
            home,
            locations,
            shell::FixtureOptions::from_args(&extra_args),
        );
        let result = {
            let _runtime_guard = runtime.enter();
            shell::run_fixture(config)
        };
        runtime.block_on(shell_preview::pdf::shutdown_running_workers());
        if let Err(error) = result {
            eprintln!("Failed to run the browser fixture: {error}");
            std::process::exit(1);
        }
    } else {
        let (home, locations) = shell::system_locations(&runtime);
        let paths = iyeris_core::seams::StdPathProvider;
        let _instance_guard = match iyeris_core::lifecycle::acquire_instance(&paths) {
            Ok(guard) => guard,
            Err(error) => {
                eprintln!("Failed to acquire the IYERIS v4 profile lock: {error}");
                std::process::exit(1);
            }
        };
        let live_run = {
            let _runtime_guard = runtime.enter();
            let config = shell::live_config(home, locations);
            let minimized = shell::minimized_requested(&extra_args);
            shell::run_live(config, minimized)
        };
        runtime.block_on(shell_preview::pdf::shutdown_running_workers());
        // Runtime shutdown waits for spawn_blocking filesystem jobs. Keep the
        // v4 instance lock until those jobs finish and lifecycle history is
        // discarded, even when Rune returned an error.
        drop(runtime);
        let run_result = live_run.finish_after_runtime();
        drop(_instance_guard);
        if let Err(error) = run_result {
            eprintln!("Failed to run IYERIS: {error}");
            std::process::exit(1);
        }
    }
}

fn scene_list(_: &mut model::State) {}

fn scene_grid(s: &mut model::State) {
    s.mode = model::ViewMode::Grid;
}

fn scene_list_scrolled(s: &mut model::State) {
    s.mode = model::ViewMode::List;
    s.select(50_000);
    s.reveal = Some(50_000);
}

fn scene_grid_selected(s: &mut model::State) {
    s.mode = model::ViewMode::Grid;
    s.select(7);
    s.reveal = Some(7);
}
