//! Failure modes for startup settings-load behavior, written before the fixture code.
//!
//! - Malformed JSON or an unsupported v4 schema is treated as a failed load;
//!   startup must continue recovery, disable indexing for the launch, preserve
//!   the settings bytes and the persisted index cache, and return usable
//!   fallback settings to the app.
//! - A parseable v4 file with `enableIndexer: false` is an explicit opt-out;
//!   startup disables indexing and removes that scenario's persisted index.
//! - Missing settings still produce `Settings::default()`: indexing remains
//!   enabled and startup loads only that scenario's cache.
//! - Startup scenarios share process-global recovery and indexer state. Running
//!   them in the wrong order or failing to reset the globals can make one
//!   scenario pass using another scenario's journal, settings, or index.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iyeris_core::indexer;
use iyeris_core::lifecycle;
use iyeris_core::recovery;
use iyeris_core::settings_v4::{self, ImportOutcome, Settings};
use iyeris_core::{FixedPathProvider, PathProvider};
use serde_json::{json, Value};

use crate::artifact::Step;
use crate::steps::Ctx;

const SETTINGS_FILE: &str = "settings.v4.json";
const INDEX_FILE: &str = "file-index.json";

fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string())
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|error| format!("write {}: {error}", path.display()))
}

fn provider(ctx: &Ctx, name: &str) -> (PathBuf, Arc<dyn PathProvider>) {
    let data = ctx.root.join("lifecycle-settings").join(name).join("data");
    let cache = ctx.root.join("lifecycle-settings").join(name).join("cache");
    let provider: Arc<dyn PathProvider> = Arc::new(FixedPathProvider::new(data.clone(), cache));
    (data, provider)
}

fn index_cache_bytes(entry_name: &str) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&json!({
        "index": [{
            "name": entry_name,
            "nameLower": entry_name.to_lowercase(),
            "path": format!("/fixture/{entry_name}"),
            "isDirectory": false,
            "isFile": true,
            "isHidden": false,
            "size": 17,
            "modified": 1.0,
        }],
        "lastIndexTime": 1.0,
        "version": 1,
        "metadata": {
            "truncated": false,
            "truncationReasons": [],
            "indexedRoots": [],
        },
    }))
    .map_err(|error| error.to_string())
}

fn load_failure_case(
    ctx: &Ctx,
    name: &str,
    settings_bytes: &[u8],
    cache_entry: &str,
) -> Result<Value, String> {
    let (data, provider) = provider(ctx, name);
    let settings_path = data.join(SETTINGS_FILE);
    let index_path = data.join(INDEX_FILE);
    let cache_bytes = index_cache_bytes(cache_entry)?;
    write_file(&settings_path, settings_bytes)?;
    write_file(&index_path, &cache_bytes)?;
    let original_settings = fs::read(&settings_path).map_err(|error| error.to_string())?;
    let original_index = fs::read(&index_path).map_err(|error| error.to_string())?;

    let (report, effective_settings) = lifecycle::startup_with_settings(provider.clone());
    let expected_settings = Settings {
        enable_indexer: false,
        ..Settings::default()
    };
    ensure(
        report
            .import
            .as_ref()
            .is_some_and(|import| import.settings == ImportOutcome::AlreadyImported),
        "startup did not leave the existing v4 settings file alone",
    )?;
    ensure(
        effective_settings == expected_settings,
        "load failure did not return usable defaults with indexing disabled",
    )?;
    ensure(
        settings_v4::load_settings(provider.as_ref()).is_err(),
        "the fixture settings unexpectedly loaded",
    )?;
    ensure(
        !indexer::is_enabled(),
        "load failure did not disable indexing for this launch",
    )?;
    ensure(
        indexer::get_status().1 == 0,
        "load failure exposed an in-memory index",
    )?;
    ensure(
        fs::read(&settings_path).map_err(|error| error.to_string())? == original_settings,
        "load failure rewrote the v4 settings file",
    )?;
    ensure(
        fs::read(&index_path).map_err(|error| error.to_string())? == original_index,
        "load failure removed or rewrote the persisted index cache",
    )?;
    ensure(
        data.join("transfer-recovery").is_dir(),
        "settings load failure prevented recovery initialization",
    )?;
    ensure(
        recovery::list_transfer_recovery()
            .map_err(|error| error.to_string())?
            .is_empty(),
        "load-failure fixture unexpectedly inherited recovery records",
    )?;

    Ok(json!({
        "settingsLoadFailed": true,
        "indexerEnabled": false,
        "fallbackSettingsUsable": true,
        "settingsUnchanged": true,
        "indexCachePreserved": true,
        "recoveryInitialized": true,
    }))
}

fn explicit_disable_case(ctx: &Ctx) -> Result<Value, String> {
    let (data, provider) = provider(ctx, "explicit-disable");
    let settings_path = data.join(SETTINGS_FILE);
    let index_path = data.join(INDEX_FILE);
    let settings_bytes = br#"{"schemaVersion":1,"enableIndexer":false}"#;
    let cache_bytes = index_cache_bytes("explicit-disable-cache-entry")?;
    write_file(&settings_path, settings_bytes)?;
    write_file(&index_path, &cache_bytes)?;

    let (report, effective_settings) = lifecycle::startup_with_settings(provider.clone());
    ensure(
        report
            .import
            .as_ref()
            .is_some_and(|import| import.settings == ImportOutcome::AlreadyImported),
        "startup did not leave the explicit opt-out settings alone",
    )?;
    ensure(
        !effective_settings.enable_indexer,
        "explicit disable was not returned to the host",
    )?;
    ensure(
        !settings_v4::load_settings(provider.as_ref())
            .map_err(|error| error.to_string())?
            .enable_indexer,
        "explicit disable settings did not load successfully",
    )?;
    ensure(
        !indexer::is_enabled(),
        "explicit enableIndexer=false did not disable indexing",
    )?;
    ensure(
        !index_path.exists(),
        "explicit disable did not remove its persisted index cache",
    )?;
    ensure(
        fs::read(&settings_path).map_err(|error| error.to_string())? == settings_bytes,
        "explicit disable rewrote the settings file",
    )?;

    Ok(json!({
        "indexerEnabled": false,
        "indexCacheRemoved": true,
        "settingsUnchanged": true,
    }))
}

fn valid_default_case(ctx: &Ctx) -> Result<Value, String> {
    let (data, provider) = provider(ctx, "valid-default");
    let settings_path = data.join(SETTINGS_FILE);
    let index_path = data.join(INDEX_FILE);
    let cache_bytes = index_cache_bytes("valid-default-only-entry")?;
    write_file(&index_path, &cache_bytes)?;

    ensure(
        settings_v4::load_settings(provider.as_ref()).map_err(|error| error.to_string())?
            == Settings::default(),
        "missing v4 settings did not return Settings::default()",
    )?;
    let (report, effective_settings) = lifecycle::startup_with_settings(provider.clone());
    ensure(
        report
            .import
            .as_ref()
            .is_some_and(|import| import.settings == ImportOutcome::NoV3File),
        "missing settings did not follow the new-install import path",
    )?;
    ensure(
        effective_settings == Settings::default(),
        "missing settings did not return the default settings to the host",
    )?;
    ensure(
        indexer::is_enabled(),
        "missing settings defaults did not keep indexing enabled",
    )?;
    ensure(
        settings_v4::load_settings(provider.as_ref()).map_err(|error| error.to_string())?
            == Settings::default(),
        "startup returned settings different from defaults",
    )?;
    ensure(
        indexer::get_status().1 == 1,
        "default startup did not load exactly its own cached entry",
    )?;
    let loaded = indexer::search_in_index_cancellable("valid-default-only-entry", || false);
    ensure(
        loaded.len() == 1 && loaded[0].name == "valid-default-only-entry",
        "default startup did not load only its own cache entry",
    )?;
    ensure(
        fs::read(&index_path).map_err(|error| error.to_string())? == cache_bytes,
        "default startup rewrote its persisted index cache",
    )?;
    for (name, entry) in [
        ("malformed-v4", "malformed-only-entry"),
        ("unsupported-v4", "unsupported-only-entry"),
    ] {
        let isolated_index = ctx
            .root
            .join("lifecycle-settings")
            .join(name)
            .join("data")
            .join(INDEX_FILE);
        ensure(
            fs::read(&isolated_index).map_err(|error| error.to_string())?
                == index_cache_bytes(entry)?,
            "valid-default startup leaked into an earlier load-failure cache",
        )?;
    }
    let explicit_disable_index = ctx
        .root
        .join("lifecycle-settings")
        .join("explicit-disable")
        .join("data")
        .join(INDEX_FILE);
    ensure(
        !explicit_disable_index.exists(),
        "valid-default startup recreated an explicitly disabled cache",
    )?;
    let settings: Value =
        serde_json::from_slice(&fs::read(&settings_path).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    ensure(
        settings["schemaVersion"] == json!(1),
        "missing-settings import did not create schemaVersion 1 defaults",
    )?;

    Ok(json!({
        "missingSettingsUseDefaults": true,
        "indexerEnabled": true,
        "ownCacheEntriesLoaded": 1,
        "settingsSchemaVersion": 1,
    }))
}

/// Runs first, before the shared E2E fixture initializes process-global
/// recovery or indexer state. Each startup gets a distinct provider and data
/// directory. It resets those globals afterward for the ordinary lifecycle
/// fixture in `steps::run_all`.
pub fn run(ctx: &Ctx, steps: &mut Vec<Step>) {
    indexer::set_enabled(false, None);
    let _ = indexer::set_additional_index_locations(Vec::new());

    let malformed = load_failure_case(
        ctx,
        "malformed-v4",
        b"{ \"schemaVersion\": 1,",
        "malformed-only-entry",
    );
    steps.push(Step::new(
        "lifecycle-malformed-v4-load",
        malformed,
        &ctx.root,
    ));

    let unsupported = load_failure_case(
        ctx,
        "unsupported-v4",
        br#"{"schemaVersion":2,"enableIndexer":false}"#,
        "unsupported-only-entry",
    );
    steps.push(Step::new(
        "lifecycle-unsupported-v4-load",
        unsupported,
        &ctx.root,
    ));

    let explicit_disable = explicit_disable_case(ctx);
    steps.push(Step::new(
        "lifecycle-explicit-disable-clears-cache",
        explicit_disable,
        &ctx.root,
    ));

    let defaults = valid_default_case(ctx);
    steps.push(Step::new(
        "lifecycle-missing-settings-defaults",
        defaults,
        &ctx.root,
    ));

    indexer::set_enabled(false, None);
    let additional_locations = indexer::set_additional_index_locations(Vec::new())
        .map(|_| serde_json::json!({ "indexerDisabled": true }))
        .map_err(|error| error.to_string());
    steps.push(Step::new(
        "lifecycle-settings-global-teardown",
        additional_locations,
        &ctx.root,
    ));
    let recovery_teardown = recovery::initialize_app_data(&ctx.root.join("lifecycle-teardown"))
        .map(|()| json!({ "recoveryReset": true }))
        .map_err(|error| error.to_string());
    steps.push(Step::new(
        "lifecycle-recovery-global-teardown",
        recovery_teardown,
        &ctx.root,
    ));
}
