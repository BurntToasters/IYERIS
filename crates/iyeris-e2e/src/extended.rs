//! Failure modes for the extended E2E steps, written before their code.

//! lifecycle-startup: settings reads or writes fail, startup leaves recovery
//! uninitialized, enableIndexer=false is ignored, the planted index file is not
//! removed, startup creates the cache dir, or startup rewrites the settings file.

//! settings-v4-import: startup or a planted-file check reports the wrong import
//! outcome, a v4 file is missing or lacks schemaVersion 1, a planted value does
//! not round-trip through load_settings/load_home_settings, a v3 file changes, or
//! a second import does not report alreadyImported.

//! settings-v4-malformed-v3: malformed v3 settings do not report v3Unreadable, the
//! v4 file is not written with defaults, or the v3 file changes.

//! settings-v4-future-schema: a v4 file with a newer schemaVersion loads, save
//! overwrites it, or its bytes change.

//! v3-recovery-journal: startup rejects the journal, drops the record while
//! leaving staging data, stops referencing existing staging data, refuses
//! completion while staging bytes remain, modifies them while refusing, fails
//! to complete after manual relocation, or keeps listing the record afterward.

//! archive-compress / archive-extract: compression fails or emits no progress;
//! extraction finds an existing destination, emits no progress, or restores
//! different hashes.

//! archive-no-replace: compression replaces an archive that existed before
//! work started or appeared after the first progress event, leaves its staged
//! output behind after a publish collision, or changes the source. Extraction
//! accepts an empty or populated destination, auto-creates a missing parent,
//! loses a concurrent destination race, overwrites an existing entry, or
//! leaves a newly-created destination or partial files after failure. Existing
//! parent symlinks must still resolve to their real directory.

//! archive-cancellation: cancellation before registration is the only covered
//! case, so cancellation after work begins may finish successfully, lose its
//! typed error in a codec, or replace the existing output. A progress callback
//! can fail to cancel before the next entry, cancel the wrong operation, or
//! release the worker before cancellation is visible. Compression can leave a
//! staged archive or change its source/output bytes; extraction can retain a
//! partial first entry, change a pre-existing destination entry, or change its
//! archive source. ZIP, tar.gz, and 7z exercise real multi-entry codec paths
//! with progress callbacks at each source or archive entry.

//! directory-listing: the listing fails, hidden names leak in, or the expected
//! progress event is missing.

//! watcher: watch setup fails, no directory-changed event arrives within the
//! poll bound, the event kind is missing, the watched file is not reported, or
//! unwatch fails.

//! search: the walk misses a matching fixture or returns an unexpected set.

//! settings-roundtrip: the save conflicts, read-back differs, the revision is
//! not 1, or settings-changed carries a different payload.

//! cancellation: a pre-cancelled copy succeeds, is not reported cancelled,
//! reports a different typed error, emits progress, or changes source or
//! destination state; pre-cancelled moves have the same contract.
//!
//! copy/move-cancellation-rollback: cancelling while copy fingerprints a
//! private staged item drops the mutation lock; reacquiring with the cancelled
//! token fails, and the fallback reacquire can return before rolling back
//! already-published items or restoring overwrite backups. The deterministic
//! fixture cancels after the first item is published in multi-item copy and
//! move, then checks source and overwritten-destination hashes. No public hook
//! controls the exact fingerprint window.
//!
//! typed-transfer-errors: copy/move or elevated copy/move planning accepts an
//! unresolved destination collision, returns a non-conflict error, changes a
//! fixture file, emits normal-operation progress, or formats the conflict
//! differently from `CONFLICT:<item name>`; elevated collisions must stop in
//! planning before any privileged operation runs.

//! copy-move-undo-redo: copy/move setup fails, either undo fails, a source or
//! destination hash changes at any point, redo cannot restore both actions,
//! unexpected fixture entries remain, or a transfer leaves unfinished recovery
//! staging/backup data behind. The original defect was that starting the move
//! pruned the completed copy journal record while copy history still referenced
//! it; undoing the move succeeded but undoing the copy failed to find its record.
//! Manual completion also must refuse a terminal record still referenced by
//! live undo/redo history without changing the journal or files.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iyeris_core::archive::{
    cancel_archive_operation, compress_files, compress_files_new, extract_archive,
    extract_archive_new,
};
use iyeris_core::directory::get_directory_contents;
use iyeris_core::elevated::{elevated_copy_batch, elevated_move_batch};
use iyeris_core::file_operations::{cancel_file_operation, copy_items, delete_item, move_items};
use iyeris_core::indexer;
use iyeris_core::lifecycle::{self, StartupReport};
use iyeris_core::recovery::{complete_transfer_recovery, list_transfer_recovery, RecoveryRecord};
use iyeris_core::search::search_files;
use iyeris_core::settings::{get_settings_sync, save_settings};
use iyeris_core::settings_v4::{self, ImportOutcome, ImportReport, Settings};
use iyeris_core::undo::{redo_action, undo_action};
use iyeris_core::watcher::{unwatch_directory, watch_directory, WatcherState};
use iyeris_core::{CoreError, EventSink, FixedPathProvider, NullSink, PathProvider, RecordingSink};
use serde_json::{json, Value};

use crate::artifact::redact;
use crate::fixture;
use crate::steps::Ctx;

fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string())
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn cases(ctx: &Ctx) -> PathBuf {
    ctx.root.join("cases")
}

fn make_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|error| format!("create {}: {error}", path.display()))
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        make_dir(parent)?;
    }
    fs::write(path, bytes).map_err(|error| format!("write {}: {error}", path.display()))
}

fn children(dir: &Path) -> Result<Vec<String>, String> {
    let read = fs::read_dir(dir).map_err(|error| format!("read {}: {error}", dir.display()))?;
    let mut names = Vec::new();
    for entry in read {
        let entry = entry.map_err(|error| error.to_string())?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

fn sha_of(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    Ok(fixture::sha256_bytes(&bytes))
}

fn event_counts(events: &[(String, Value)]) -> BTreeMap<String, u64> {
    let mut counts = BTreeMap::new();
    for (name, _) in events {
        *counts.entry(name.clone()).or_default() += 1;
    }
    counts
}

fn pairs_json(pairs: &[(String, String)]) -> Value {
    Value::Array(
        pairs
            .iter()
            .map(|(path, sha256)| json!({ "path": path, "sha256": sha256 }))
            .collect(),
    )
}

fn rel_paths(base: &Path, paths: &[String]) -> Vec<String> {
    let mut out: Vec<String> = paths
        .iter()
        .map(|path| fixture::rel(base, Path::new(path)))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn recovery_record_json(base: &Path, record: &RecoveryRecord) -> Value {
    json!({
        "id": record.id,
        "kind": record.kind,
        "status": record.status,
        "operationId": record.operation_id,
        "sourcePaths": rel_paths(base, &record.source_paths),
        "destinationPaths": rel_paths(base, &record.destination_paths),
        "stagingPaths": rel_paths(base, &record.staging_paths),
        "backupPaths": rel_paths(base, &record.backup_paths),
        "retainedPaths": rel_paths(base, &record.retained_paths),
    })
}

/// Maps a notify event kind to a stable group. macOS may report either
/// `Create` or a follow-up `Modify` for one file creation.
fn event_kind_group(value: &Value) -> String {
    let raw = value.as_str().unwrap_or("unknown");
    let family = raw.split('(').next().unwrap_or(raw);
    match family {
        "Create" | "Modify" => "file-change".to_string(),
        "Remove" => "remove".to_string(),
        "Access" | "Other" | "Any" => "other".to_string(),
        _ => "other".to_string(),
    }
}

/// The v3 fixtures planted before the single core startup run, plus what that
/// run did. Startup is process-global, so every startup check reads this.
pub struct Startup {
    provider: Arc<dyn PathProvider>,
    data: PathBuf,
    settings: Value,
    home_settings: Value,
    v3_sha256: BTreeMap<&'static str, String>,
    report: StartupReport,
}

const V3_SETTINGS: &str = "settings.json";
const V3_HOME_SETTINGS: &str = "home-settings.json";
const V4_SETTINGS: &str = "settings.v4.json";
const V4_HOME_SETTINGS: &str = "home-settings.v4.json";
const EXTRA_INDEX_LOCATION: &str = "/iyeris-e2e-fixture/extra-index";

/// Plants v3 settings, home settings, an index file, staging data, and a
/// journal under the app data directory, then runs core startup once.
pub fn run_startup(ctx: &Ctx) -> Result<Startup, String> {
    let data = ctx.root.join("app-data");
    let recovery_dir = data.join("transfer-recovery");
    make_dir(&recovery_dir)?;

    let settings = json!({
        "theme": "dark",
        "viewMode": "list",
        "sortBy": "size",
        "sortOrder": "desc",
        "enableIndexer": false,
        "additionalIndexLocations": [EXTRA_INDEX_LOCATION],
    });
    let settings_text = serde_json::to_string(&settings).map_err(|error| error.to_string())?;
    write_file(&data.join(V3_SETTINGS), settings_text.as_bytes())?;

    let home_settings = json!({
        "showRecents": false,
        "showDrives": false,
        "compactCards": true,
    });
    let home_text = serde_json::to_string(&home_settings).map_err(|error| error.to_string())?;
    write_file(&data.join(V3_HOME_SETTINGS), home_text.as_bytes())?;

    let v3_sha256 = BTreeMap::from([
        (V3_SETTINGS, sha_of(&data.join(V3_SETTINGS))?),
        (V3_HOME_SETTINGS, sha_of(&data.join(V3_HOME_SETTINGS))?),
    ]);

    let fake_index = data.join("file-index.json");
    write_file(&fake_index, b"{\"entries\":[],\"metadata\":{}}")?;

    let staging = cases(ctx).join("v3-recovery/staging/partial-upload.txt");
    write_file(&staging, b"v3 staging bytes\n")?;

    let journal = json!({
        "version": 1,
        "records": [{
            "id": "v3-recovery-1",
            "operationId": "v3-copy-1",
            "kind": "copy",
            "status": "inProgress",
            "createdAtMs": 1,
            "updatedAtMs": 2,
            "sourcePaths": [text(&ctx.work.join("source/notes.txt"))],
            "destinationPaths": [text(&cases(ctx).join("v3-recovery/restored.txt"))],
            "stagingPaths": [text(&staging)],
            "backupPaths": [],
            "retainedPaths": [],
            "errors": [],
        }],
    });
    let journal_text = serde_json::to_string(&journal).map_err(|error| error.to_string())?;
    write_file(&recovery_dir.join("journal.json"), journal_text.as_bytes())?;

    let cache = ctx.root.join("app-cache");
    let provider: Arc<dyn PathProvider> =
        Arc::new(FixedPathProvider::new(data.clone(), cache.clone()));
    let report = lifecycle::startup(provider.clone());

    Ok(Startup {
        provider,
        data,
        settings,
        home_settings,
        v3_sha256,
        report,
    })
}

/// Checks that core startup left the planted fixtures in the expected state.
pub fn lifecycle_startup(ctx: &Ctx, startup: &Startup) -> Result<Value, String> {
    let data = &startup.data;
    let recovery_dir = data.join("transfer-recovery");
    let settings = &startup.settings;
    let fake_index = data.join("file-index.json");
    let cache = ctx.root.join("app-cache");

    let unfinished = list_transfer_recovery()?;
    let (_, index_entries, _, _) = indexer::get_status();
    let readback = get_settings_sync(startup.provider.as_ref())?;
    let readback_value: Value =
        serde_json::from_str(&readback).map_err(|error| error.to_string())?;

    ensure(
        recovery_dir.is_dir(),
        "startup did not initialize the recovery directory",
    )?;
    ensure(
        !indexer::is_enabled(),
        "startup ignored enableIndexer=false",
    )?;
    ensure(
        !fake_index.exists(),
        "startup left the planted index file in place",
    )?;
    ensure(!cache.exists(), "startup created the cache directory")?;
    ensure(
        index_entries == 0,
        "startup populated the index despite enableIndexer=false",
    )?;
    ensure(
        readback_value == *settings,
        "startup rewrote the settings file",
    )?;

    Ok(json!({
        "settings": settings,
        "recoveryInitialized": true,
        "unfinishedRecords": unfinished.len(),
        "indexerEnabled": false,
        "indexEntries": index_entries,
        "indexFileRemoved": true,
        "cacheDirectoryCreated": false,
        "settingsUnchanged": true,
    }))
}

fn outcome_name(outcome: &ImportOutcome) -> &'static str {
    match outcome {
        ImportOutcome::Imported => "imported",
        ImportOutcome::AlreadyImported => "alreadyImported",
        ImportOutcome::NoV3File => "noV3File",
        ImportOutcome::V3Unreadable { .. } => "v3Unreadable",
    }
}

fn report_json(report: &ImportReport) -> Value {
    json!({
        "settings": outcome_name(&report.settings),
        "homeSettings": outcome_name(&report.home_settings),
    })
}

fn schema_version(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("read v4 file: {error}"))?;
    let value: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    Ok(value["schemaVersion"].clone())
}

/// Every planted v3 key must read back through the v4 loader with the same value.
fn ensure_round_trip(loaded: &Value, planted: &Value, file: &str) -> Result<Vec<String>, String> {
    let planted = planted
        .as_object()
        .ok_or_else(|| format!("planted {file} is not an object"))?;
    let mut keys = Vec::new();
    for (key, value) in planted {
        ensure(
            loaded.get(key) == Some(value),
            &format!("{file}: {key} did not round-trip through the v4 loader"),
        )?;
        keys.push(key.clone());
    }
    Ok(keys)
}

/// Checks the v4 files that startup imported from the planted v3 files: the
/// import outcome, schemaVersion 1, round-tripped values, unchanged v3 bytes,
/// and a repeat import that reports alreadyImported.
pub fn settings_v4_import(startup: &Startup) -> Result<Value, String> {
    let expected = ImportReport {
        settings: ImportOutcome::Imported,
        home_settings: ImportOutcome::Imported,
    };
    let imported = startup
        .report
        .import
        .as_ref()
        .ok_or("startup did not import the v3 settings")?;
    ensure(
        *imported == expected,
        "startup reported an unexpected import outcome",
    )?;

    let provider = startup.provider.as_ref();
    let settings_path = startup.data.join(V4_SETTINGS);
    let home_path = startup.data.join(V4_HOME_SETTINGS);
    ensure(settings_path.is_file(), "settings.v4.json was not written")?;
    ensure(home_path.is_file(), "home-settings.v4.json was not written")?;
    let schema = (schema_version(&settings_path)?, schema_version(&home_path)?);
    ensure(
        schema == (json!(1), json!(1)),
        "v4 files do not carry schemaVersion 1",
    )?;

    let loaded_settings = serde_json::to_value(settings_v4::load_settings(provider)?)
        .map_err(|error| error.to_string())?;
    let loaded_home = serde_json::to_value(settings_v4::load_home_settings(provider)?)
        .map_err(|error| error.to_string())?;
    let settings_fields = ensure_round_trip(&loaded_settings, &startup.settings, V3_SETTINGS)?;
    let home_fields = ensure_round_trip(&loaded_home, &startup.home_settings, V3_HOME_SETTINGS)?;

    for (name, sha256) in &startup.v3_sha256 {
        ensure(
            sha_of(&startup.data.join(name))? == *sha256,
            &format!("{name} changed during import"),
        )?;
    }

    let again = settings_v4::import_v3(provider)?;
    ensure(
        again
            == ImportReport {
                settings: ImportOutcome::AlreadyImported,
                home_settings: ImportOutcome::AlreadyImported,
            },
        "second import did not report alreadyImported",
    )?;

    Ok(json!({
        "import": report_json(imported),
        "secondImport": report_json(&again),
        "schemaVersion": 1,
        "settingsFields": settings_fields,
        "homeFields": home_fields,
        "v3Unchanged": true,
    }))
}

/// Plants malformed v3 settings in a separate fixture directory and imports it
/// with its own provider. Startup is not called again: recovery and the indexer
/// are process-global.
pub fn settings_v4_malformed_v3(ctx: &Ctx) -> Result<Value, String> {
    let data = ctx.root.join("settings-malformed");
    make_dir(&data)?;
    let v3 = data.join(V3_SETTINGS);
    write_file(&v3, b"{\"theme\": \"dark\",")?;
    let before = sha_of(&v3)?;

    let provider = FixedPathProvider::new(data.clone(), ctx.root.join("settings-malformed-cache"));
    let report = settings_v4::import_v3(&provider)?;
    ensure(
        matches!(report.settings, ImportOutcome::V3Unreadable { .. }),
        "malformed v3 settings did not report v3Unreadable",
    )?;
    ensure(
        report.home_settings == ImportOutcome::NoV3File,
        "missing v3 home settings did not report noV3File",
    )?;
    ensure(
        schema_version(&data.join(V4_SETTINGS))? == json!(1),
        "malformed import did not write a schemaVersion 1 file",
    )?;
    ensure(
        settings_v4::load_settings(&provider)? == Settings::default(),
        "malformed import did not write defaults",
    )?;
    ensure(
        sha_of(&v3)? == before,
        "malformed v3 settings file changed during import",
    )?;

    Ok(json!({
        "settings": outcome_name(&report.settings),
        "homeSettings": outcome_name(&report.home_settings),
        "defaultsWritten": true,
        "schemaVersion": 1,
        "v3Unchanged": true,
    }))
}

/// Plants a v4 settings file whose schemaVersion is newer than this build in a
/// separate fixture directory, then checks that load and save both refuse it
/// and that its bytes do not change.
pub fn settings_v4_future_schema(ctx: &Ctx) -> Result<Value, String> {
    let data = ctx.root.join("settings-future");
    make_dir(&data)?;
    let v4 = data.join(V4_SETTINGS);
    write_file(&v4, b"{\"schemaVersion\": 2, \"theme\": \"dark\"}")?;
    let before = sha_of(&v4)?;

    let provider = FixedPathProvider::new(data.clone(), ctx.root.join("settings-future-cache"));
    ensure(
        settings_v4::load_settings(&provider).is_err(),
        "load accepted a newer schemaVersion",
    )?;
    ensure(
        settings_v4::save_settings(&provider, &Settings::default()).is_err(),
        "save overwrote a newer schemaVersion",
    )?;
    ensure(sha_of(&v4)? == before, "newer schemaVersion file changed")?;

    Ok(json!({
        "schemaVersion": 2,
        "loadRefused": true,
        "saveRefused": true,
        "fileUnchanged": true,
    }))
}

/// Proves completion preserves staging bytes until manual review relocates
/// them outside the recorded recovery paths.
pub fn v3_recovery_journal(ctx: &Ctx) -> Result<Value, String> {
    let mut records = list_transfer_recovery()?;
    records.sort_by(|left, right| left.id.cmp(&right.id));

    let staging = cases(ctx).join("v3-recovery/staging/partial-upload.txt");
    let staging_before = staging.is_file();
    let record = records.iter().find(|record| record.id == "v3-recovery-1");
    let referenced = record.is_some_and(|record| {
        record
            .staging_paths
            .iter()
            .any(|path| Path::new(path) == staging.as_path())
    });
    let normalized: Vec<Value> = records
        .iter()
        .map(|record| recovery_record_json(&ctx.root, record))
        .collect();
    let stranded = staging_before && !referenced;
    if stranded {
        return Err("startup left v3 staging data with no unfinished recovery record".to_string());
    }

    let staging_bytes =
        fs::read(&staging).map_err(|error| format!("read staging data: {error}"))?;
    let refused = complete_transfer_recovery("v3-recovery-1".to_string());
    let refusal_display = match refused {
        Err(CoreError::Message(message)) => {
            let expected = format!(
                "Recovery data remains at {}; record stays unfinished",
                staging.display()
            );
            ensure(message == expected, "completion refusal display changed")?;
            ensure(
                message.contains(&staging.to_string_lossy().into_owned()),
                "completion refusal does not identify the staging path",
            )?;
            redact(&message, &ctx.root)
        }
        Err(error) => return Err(format!("completion returned the wrong error: {error}")),
        Ok(()) => return Err("completion accepted a record with staging data".to_string()),
    };
    ensure(
        fs::read(&staging).map_err(|error| error.to_string())? == staging_bytes,
        "refused completion changed the staging bytes",
    )?;
    ensure(
        list_transfer_recovery()?
            .iter()
            .any(|item| item.id == "v3-recovery-1"),
        "refused completion removed the unfinished record",
    )?;

    let invalid_id = complete_transfer_recovery("bad\0id".to_string());
    match invalid_id {
        Err(CoreError::Message(message)) if message == "Recovery record ID is invalid" => {}
        Err(error) => return Err(format!("invalid ID returned the wrong error: {error}")),
        Ok(()) => return Err("completion accepted an invalid record ID".to_string()),
    }

    // Manual review owns relocating retained bytes. The completion API itself
    // must leave the filesystem untouched.
    let relocated = cases(ctx).join("v3-recovery/reviewed/partial-upload.txt");
    make_dir(relocated.parent().expect("fixture path has a parent"))?;
    fs::rename(&staging, &relocated)
        .map_err(|error| format!("manually relocate staging data: {error}"))?;
    ensure(
        fs::read(&relocated).map_err(|error| error.to_string())? == staging_bytes,
        "manual relocation changed the staging bytes",
    )?;
    complete_transfer_recovery("v3-recovery-1".to_string())
        .map_err(|error| format!("complete reviewed recovery record: {error}"))?;

    let remaining = list_transfer_recovery()?;
    ensure(
        remaining.is_empty(),
        "recovery journal still lists a record after completion",
    )?;

    fs::remove_file(&relocated).map_err(|error| format!("remove reviewed fixture: {error}"))?;
    fs::remove_dir_all(cases(ctx).join("v3-recovery"))
        .map_err(|error| format!("remove v3-recovery fixture: {error}"))?;

    Ok(json!({
        "recordsBeforeCompletion": normalized,
        "stagingFilePresent": staging_before,
        "stagingReferenced": referenced,
        "completionRefusedWhileStagingExists": true,
        "refusalDisplay": refusal_display,
        "stagingBytesPreserved": true,
        "manualRelocationPreservedBytes": true,
        "completedAfterManualRelocation": true,
        "recordsAfterCompletion": remaining.len(),
    }))
}

/// Deletes a fixture file and then a fixture folder with the permanent delete API.
pub async fn delete_item_step(ctx: &Ctx) -> Result<Value, String> {
    let folder = cases(ctx).join("delete-target");
    make_dir(&folder.join("nested"))?;
    write_file(&folder.join("keep.txt"), b"delete me\n")?;
    write_file(&folder.join("nested/child.txt"), b"child\n")?;

    delete_item(text(&folder.join("keep.txt"))).await?;
    ensure(!folder.join("keep.txt").exists(), "deleted file remains")?;
    ensure(
        folder.join("nested/child.txt").is_file(),
        "deleting one file removed a sibling",
    )?;

    delete_item(text(&folder)).await?;
    ensure(!folder.exists(), "deleted folder remains")?;
    ensure(cases(ctx).is_dir(), "delete removed the fixture parent")?;

    Ok(json!({
        "deletedFile": fixture::rel(&ctx.root, &folder.join("keep.txt")),
        "deletedFolder": fixture::rel(&ctx.root, &folder),
        "trash": {
            "skipped": true,
            "reason": "trash writes to the real OS trash",
        },
    }))
}

/// Compresses a fixture folder and checks progress events and fixture hashes.
pub async fn archive_compress_step(ctx: &Ctx) -> Result<Value, String> {
    let source = cases(ctx).join("archive-src");
    make_dir(&source.join("nested"))?;
    make_dir(&source.join("empty"))?;
    write_file(&source.join("a.txt"), b"archive a\n")?;
    write_file(&source.join("nested/b.txt"), b"archive b\n")?;
    let output = cases(ctx).join("archive.zip");

    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    compress_files(
        vec![text(&source)],
        text(&output),
        Some("zip".to_string()),
        Some("e2e-compress".to_string()),
        None,
        sink,
    )
    .await?;
    let events = recorder.take();
    let counts = event_counts(&events);

    ensure(output.is_file(), "archive output is missing")?;
    ensure(
        counts.get("compress-progress").copied().unwrap_or(0) > 0,
        "compression emitted no compress-progress event",
    )?;
    ensure(
        counts.keys().all(|name| name == "compress-progress"),
        "compression emitted an unexpected event",
    )?;

    let pairs = fixture::file_pairs(&fixture::walk(&source, &source)?);
    ensure(
        pairs.len() == 2,
        "compression fixture has the wrong file count",
    )?;

    Ok(json!({
        "archive": fixture::rel(&ctx.root, &output),
        "files": pairs_json(&pairs),
        "events": counts,
    }))
}

/// Extracts the fixture archive and compares every restored file hash.
pub async fn archive_extract_step(ctx: &Ctx) -> Result<Value, String> {
    let source = cases(ctx).join("archive-src");
    let archive = cases(ctx).join("archive.zip");
    let destination = cases(ctx).join("archive-out");
    ensure(!destination.exists(), "archive destination already exists")?;

    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    let result = extract_archive(
        text(&archive),
        text(&destination),
        Some("e2e-extract".to_string()),
        None,
        sink,
    )
    .await;
    let events = recorder.take();
    let counts = event_counts(&events);
    result?;

    ensure(
        counts.get("extract-progress").copied().unwrap_or(0) > 0,
        "extraction emitted no extract-progress event",
    )?;
    ensure(
        counts.keys().all(|name| name == "extract-progress"),
        "extraction emitted an unexpected event",
    )?;

    let extracted = destination.join("archive-src");
    let expected = fixture::file_pairs(&fixture::walk(&source, &source)?);
    let actual = fixture::file_pairs(&fixture::walk(&extracted, &extracted)?);
    ensure(
        actual == expected,
        "extracted file hashes do not match the source",
    )?;
    ensure(
        extracted.join("empty").is_dir(),
        "extraction dropped the empty directory",
    )?;

    Ok(json!({
        "destination": fixture::rel(&ctx.root, &extracted),
        "files": pairs_json(&actual),
        "events": counts,
        "emptyDirectoryPreserved": true,
    }))
}

struct CreateOutputOnFirstProgressSink {
    path: PathBuf,
    bytes: Vec<u8>,
    attempted: AtomicBool,
    write_result: Mutex<Option<Result<(), String>>>,
    events: RecordingSink,
}

impl CreateOutputOnFirstProgressSink {
    fn new(path: PathBuf, bytes: Vec<u8>) -> Self {
        Self {
            path,
            bytes,
            attempted: AtomicBool::new(false),
            write_result: Mutex::new(None),
            events: RecordingSink::new(),
        }
    }

    fn write_result(&self) -> Option<Result<(), String>> {
        self.write_result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl EventSink for CreateOutputOnFirstProgressSink {
    fn emit(&self, event: &str, payload: Value) {
        self.events.emit(event, payload.clone());
        if event != "compress-progress"
            || payload.get("current").and_then(Value::as_u64) != Some(1)
            || self.attempted.swap(true, Ordering::AcqRel)
        {
            return;
        }
        let result = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.path)
            .and_then(|mut file| file.write_all(&self.bytes))
            .map_err(|error| format!("create progress-time collision: {error}"));
        *self
            .write_result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(result);
    }
}

fn note_failure(failures: &mut Vec<String>, result: Result<(), String>) {
    if let Err(message) = result {
        failures.push(message);
    }
}

fn expect_archive_destination_conflict(
    result: &Result<(), CoreError>,
    destination: &Path,
) -> Result<(), String> {
    let name = destination
        .file_name()
        .ok_or_else(|| "archive destination has no final name".to_string())?
        .to_string_lossy();
    match result {
        Err(CoreError::DestinationConflict(actual)) if actual == name.as_ref() => ensure(
            CoreError::DestinationConflict(actual.clone()).to_string()
                == format!("CONFLICT:{name}"),
            "archive destination conflict display changed",
        ),
        Err(error) => Err(format!(
            "expected a destination conflict for {name}, received {error}"
        )),
        Ok(()) => Err(format!(
            "archive operation replaced or reused occupied destination {name}"
        )),
    }
}

fn archive_race_status(result: &Result<(), CoreError>, destination: &Path) -> &'static str {
    let Some(name) = destination.file_name().map(|name| name.to_string_lossy()) else {
        return "other-error";
    };
    match result {
        Ok(()) => "success",
        Err(CoreError::DestinationConflict(actual)) if actual == name.as_ref() => "conflict",
        Err(_) => "other-error",
    }
}

/// Checks that archive APIs publish only into fresh file and directory paths.
pub async fn archive_no_replace_step(ctx: &Ctx) -> Result<Value, String> {
    let source = cases(ctx).join("archive-new-source");
    make_dir(&source)?;
    write_file(
        &source.join("first.txt"),
        b"first distinct archive source\n",
    )?;
    write_file(
        &source.join("second.txt"),
        b"second distinct archive source\n",
    )?;
    let source_paths = [source.join("first.txt"), source.join("second.txt")];
    let source_before = fixture::file_pairs(&fixture::walk(&source, &source)?);
    let archive = cases(ctx).join("archive-new-source.zip");
    compress_files(
        source_paths.iter().map(|path| text(path)).collect(),
        text(&archive),
        Some("zip".to_string()),
        Some("e2e-archive-new-fixture".to_string()),
        None,
        Arc::new(NullSink),
    )
    .await?;
    let archive_before = sha_of(&archive)?;
    let mut failures = Vec::new();

    let existing_output = cases(ctx).join("archive-new-existing.zip");
    let existing_output_bytes = b"existing archive bytes must win\n";
    write_file(&existing_output, existing_output_bytes)?;
    let existing_children_before = children(&cases(ctx))?;
    let existing_result = compress_files_new(
        source_paths.iter().map(|path| text(path)).collect(),
        text(&existing_output),
        Some("zip".to_string()),
        Some("e2e-archive-new-existing".to_string()),
        None,
        Arc::new(NullSink),
    )
    .await;
    note_failure(
        &mut failures,
        ensure(
            fs::read(&existing_output).map_err(|error| error.to_string())? == existing_output_bytes,
            "no-replace compression changed a pre-existing archive",
        ),
    );
    note_failure(
        &mut failures,
        expect_archive_destination_conflict(&existing_result, &existing_output),
    );
    note_failure(
        &mut failures,
        ensure(
            children(&cases(ctx))? == existing_children_before,
            "pre-existing archive collision left a staged output",
        ),
    );

    let raced_output = cases(ctx).join("archive-new-raced.zip");
    let raced_output_bytes = b"progress-time destination bytes must win\n".to_vec();
    let race_children_before = children(&cases(ctx))?;
    let race_sink = Arc::new(CreateOutputOnFirstProgressSink::new(
        raced_output.clone(),
        raced_output_bytes.clone(),
    ));
    let race_event_sink: Arc<dyn EventSink> = race_sink.clone();
    let raced_result = compress_files_new(
        source_paths.iter().map(|path| text(path)).collect(),
        text(&raced_output),
        Some("zip".to_string()),
        Some("e2e-archive-new-progress-race".to_string()),
        None,
        race_event_sink,
    )
    .await;
    note_failure(
        &mut failures,
        ensure(
            matches!(race_sink.write_result(), Some(Ok(()))),
            "progress sink did not create the competing archive output",
        ),
    );
    note_failure(
        &mut failures,
        ensure(
            fs::read(&raced_output).map_err(|error| error.to_string())? == raced_output_bytes,
            "no-replace compression replaced bytes created during progress",
        ),
    );
    note_failure(
        &mut failures,
        expect_archive_destination_conflict(&raced_result, &raced_output),
    );
    let mut race_children_expected = race_children_before;
    race_children_expected.push("archive-new-raced.zip".to_string());
    race_children_expected.sort();
    note_failure(
        &mut failures,
        ensure(
            children(&cases(ctx))? == race_children_expected,
            "progress-time archive collision left a staged output",
        ),
    );
    note_failure(
        &mut failures,
        ensure(
            fixture::file_pairs(&fixture::walk(&source, &source)?) == source_before,
            "no-replace compression changed its source files",
        ),
    );
    let progress_events = race_sink
        .events
        .take()
        .iter()
        .filter(|(name, _)| name == "compress-progress")
        .count();
    note_failure(
        &mut failures,
        ensure(
            progress_events > 0,
            "progress-time collision emitted no progress",
        ),
    );

    let empty_destination = cases(ctx).join("archive-new-existing-empty");
    make_dir(&empty_destination)?;
    let empty_before = children(&empty_destination)?;
    let empty_result = extract_archive_new(
        text(&archive),
        text(&empty_destination),
        Some("e2e-archive-new-empty".to_string()),
        None,
        Arc::new(NullSink),
    )
    .await;
    note_failure(
        &mut failures,
        expect_archive_destination_conflict(&empty_result, &empty_destination),
    );
    note_failure(
        &mut failures,
        ensure(
            children(&empty_destination)? == empty_before,
            "empty existing extraction destination was modified",
        ),
    );
    fs::remove_dir_all(&empty_destination)
        .map_err(|error| format!("remove empty destination fixture: {error}"))?;

    let populated_destination = cases(ctx).join("archive-new-existing-populated");
    make_dir(&populated_destination)?;
    let sentinel = populated_destination.join("keep.txt");
    let sentinel_bytes = b"existing destination bytes must win\n";
    write_file(&sentinel, sentinel_bytes)?;
    let populated_before = fixture::file_pairs(&fixture::walk(
        &populated_destination,
        &populated_destination,
    )?);
    let populated_result = extract_archive_new(
        text(&archive),
        text(&populated_destination),
        Some("e2e-archive-new-populated".to_string()),
        None,
        Arc::new(NullSink),
    )
    .await;
    note_failure(
        &mut failures,
        expect_archive_destination_conflict(&populated_result, &populated_destination),
    );
    note_failure(
        &mut failures,
        ensure(
            fixture::file_pairs(&fixture::walk(
                &populated_destination,
                &populated_destination,
            )?) == populated_before,
            "populated existing extraction destination was modified",
        ),
    );
    note_failure(
        &mut failures,
        ensure(
            fs::read(&sentinel).map_err(|error| error.to_string())? == sentinel_bytes,
            "existing extraction destination bytes changed",
        ),
    );
    fs::remove_dir_all(&populated_destination)
        .map_err(|error| format!("remove populated destination fixture: {error}"))?;

    let missing_parent = cases(ctx).join("archive-new-missing-parent");
    let missing_destination = missing_parent.join("destination");
    let missing_result = extract_archive_new(
        text(&archive),
        text(&missing_destination),
        Some("e2e-archive-new-missing-parent".to_string()),
        None,
        Arc::new(NullSink),
    )
    .await;
    note_failure(
        &mut failures,
        ensure(
            missing_result.is_err(),
            "fresh extraction created a missing parent directory",
        ),
    );
    note_failure(
        &mut failures,
        ensure(
            !missing_parent.exists(),
            "fresh extraction left a missing-parent directory behind",
        ),
    );
    if missing_parent.exists() {
        fs::remove_dir_all(&missing_parent)
            .map_err(|error| format!("remove missing-parent fixture: {error}"))?;
    }

    let invalid_archive = cases(ctx).join("archive-new-invalid.zip");
    write_file(&invalid_archive, b"not a zip archive\n")?;
    let failed_destination = cases(ctx).join("archive-new-failed-extraction");
    let failed_result = extract_archive_new(
        text(&invalid_archive),
        text(&failed_destination),
        Some("e2e-archive-new-failed-extraction".to_string()),
        None,
        Arc::new(NullSink),
    )
    .await;
    note_failure(
        &mut failures,
        ensure(
            failed_result.is_err(),
            "invalid archive unexpectedly extracted successfully",
        ),
    );
    note_failure(
        &mut failures,
        ensure(
            fs::symlink_metadata(&failed_destination).is_err(),
            "failed fresh extraction left a destination or partial output",
        ),
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        let real_parent = cases(ctx).join("archive-new-real-parent");
        let symlink_parent = cases(ctx).join("archive-new-symlink-parent");
        make_dir(&real_parent)?;
        symlink(&real_parent, &symlink_parent)
            .map_err(|error| format!("create parent symlink fixture: {error}"))?;
        let symlink_destination = symlink_parent.join("destination");
        let symlink_result = extract_archive_new(
            text(&archive),
            text(&symlink_destination),
            Some("e2e-archive-new-symlink-parent".to_string()),
            None,
            Arc::new(NullSink),
        )
        .await;
        note_failure(
            &mut failures,
            ensure(
                symlink_result.is_ok(),
                "fresh extraction rejected an existing parent symlink",
            ),
        );
        if symlink_destination.is_dir() {
            note_failure(
                &mut failures,
                ensure(
                    fixture::file_pairs(&fixture::walk(
                        &symlink_destination,
                        &symlink_destination,
                    )?) == source_before,
                    "parent-symlink extraction produced different files",
                ),
            );
            fs::remove_dir_all(&symlink_destination)
                .map_err(|error| format!("remove symlink destination fixture: {error}"))?;
        } else {
            failures.push("parent-symlink extraction left no destination".to_string());
        }
        fs::remove_file(&symlink_parent)
            .map_err(|error| format!("remove parent symlink fixture: {error}"))?;
        fs::remove_dir(&real_parent)
            .map_err(|error| format!("remove real parent fixture: {error}"))?;
    }

    let race_destination = cases(ctx).join("archive-new-concurrent-destination");
    let (first_result, second_result) = tokio::join!(
        extract_archive_new(
            text(&archive),
            text(&race_destination),
            Some("e2e-archive-new-race-first".to_string()),
            None,
            Arc::new(NullSink),
        ),
        extract_archive_new(
            text(&archive),
            text(&race_destination),
            Some("e2e-archive-new-race-second".to_string()),
            None,
            Arc::new(NullSink),
        ),
    );
    let mut race_outcomes = vec![
        archive_race_status(&first_result, &race_destination).to_string(),
        archive_race_status(&second_result, &race_destination).to_string(),
    ];
    race_outcomes.sort();
    note_failure(
        &mut failures,
        ensure(
            race_outcomes == ["conflict", "success"],
            "concurrent fresh extraction did not produce one winner and one destination conflict",
        ),
    );
    if race_destination.is_dir() {
        note_failure(
            &mut failures,
            ensure(
                fixture::file_pairs(&fixture::walk(&race_destination, &race_destination)?)
                    == source_before,
                "concurrent fresh extraction left partial or unexpected files",
            ),
        );
        fs::remove_dir_all(&race_destination)
            .map_err(|error| format!("remove concurrent destination fixture: {error}"))?;
    } else {
        failures.push("concurrent extraction did not leave a destination".to_string());
    }
    note_failure(
        &mut failures,
        ensure(
            sha_of(&archive)? == archive_before,
            "extraction changed its source archive",
        ),
    );

    if !failures.is_empty() {
        return Err(failures.join("; "));
    }
    Ok(json!({
        "preexistingArchivePreserved": true,
        "progressCollisionPreserved": true,
        "sourceFilesPreserved": true,
        "stagedOutputs": 0,
        "progressCollisionEvents": progress_events,
        "emptyDestinationRejected": true,
        "populatedDestinationRejected": true,
        "existingDestinationBytesPreserved": true,
        "missingParentCreated": false,
        "failedExtractionDestinationRemoved": true,
        "existingParentSymlinkAccepted": cfg!(unix),
        "concurrentExtractionOutcomes": race_outcomes,
        "sourceArchivePreserved": true,
    }))
}

struct CancelAtFirstProgressSink {
    event_name: &'static str,
    operation_id: String,
    events: RecordingSink,
    request_sender: tokio::sync::mpsc::UnboundedSender<std::sync::mpsc::Sender<Result<(), String>>>,
    requested: AtomicBool,
    cancelled: AtomicBool,
    failure: Mutex<Option<String>>,
}

impl CancelAtFirstProgressSink {
    fn new(
        event_name: &'static str,
        operation_id: &str,
    ) -> (Arc<Self>, tokio::task::JoinHandle<()>) {
        let (request_sender, mut request_receiver) =
            tokio::sync::mpsc::unbounded_channel::<std::sync::mpsc::Sender<Result<(), String>>>();
        let cancel_id = operation_id.to_string();
        let listener = tokio::spawn(async move {
            if let Some(reply) = request_receiver.recv().await {
                let result = cancel_archive_operation(cancel_id)
                    .await
                    .map_err(|error| error.to_string());
                let _ = reply.send(result);
            }
        });
        let sink = Arc::new(Self {
            event_name,
            operation_id: operation_id.to_string(),
            events: RecordingSink::new(),
            request_sender,
            requested: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            failure: Mutex::new(None),
        });
        (sink, listener)
    }

    fn remember_failure(&self, failure: String) {
        *self
            .failure
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(failure);
    }

    async fn finish(&self, listener: tokio::task::JoinHandle<()>) -> Result<(), String> {
        if !self.requested.load(Ordering::Acquire) {
            listener.abort();
            return Err(format!(
                "{} did not emit its first progress event",
                self.event_name
            ));
        }
        listener
            .await
            .map_err(|error| format!("archive cancellation listener failed: {error}"))?;
        if let Some(error) = self
            .failure
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
        {
            return Err(error);
        }
        ensure(
            self.cancelled.load(Ordering::Acquire),
            "archive cancellation was not acknowledged",
        )
    }

    fn assert_one_first_progress(&self) -> Result<usize, String> {
        let events = self.events.take();
        ensure(
            events.len() == 1,
            &format!("expected one progress event, received {}", events.len()),
        )?;
        let (event, payload) = &events[0];
        ensure(
            event == self.event_name,
            &format!("received unexpected archive event {event}"),
        )?;
        ensure(
            payload.get("operationId").and_then(Value::as_str) == Some(self.operation_id.as_str()),
            "progress event has the wrong operation ID",
        )?;
        ensure(
            payload.get("current").and_then(Value::as_u64) == Some(1),
            "cancellation did not start at the first archive entry",
        )?;
        Ok(events.len())
    }
}

impl EventSink for CancelAtFirstProgressSink {
    fn emit(&self, event: &str, payload: Value) {
        self.events.emit(event, payload.clone());
        if event != self.event_name
            || payload.get("operationId").and_then(Value::as_str)
                != Some(self.operation_id.as_str())
            || payload.get("current").and_then(Value::as_u64) != Some(1)
            || self.requested.swap(true, Ordering::AcqRel)
        {
            return;
        }

        let (reply, response) = std::sync::mpsc::channel();
        if self.request_sender.send(reply).is_err() {
            self.remember_failure("archive cancellation listener stopped early".into());
            return;
        }
        match response.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => self.cancelled.store(true, Ordering::Release),
            Ok(Err(error)) => self.remember_failure(error),
            Err(error) => self.remember_failure(format!(
                "archive cancellation was not acknowledged after progress: {error}"
            )),
        }
    }
}

fn expect_archive_cancelled(
    result: Result<(), CoreError>,
    operation: &str,
) -> Result<String, String> {
    let error = match result {
        Ok(()) => return Err(format!("progress-cancelled {operation} completed")),
        Err(error) => error,
    };
    let typed = matches!(&error, CoreError::Cancelled);
    let message = error.to_string();
    ensure(
        typed,
        &format!("cancelled {operation} returned the wrong error: {message}"),
    )?;
    ensure(
        message == "Operation cancelled",
        &format!("cancelled {operation} display changed: {message}"),
    )?;
    Ok(message)
}

async fn archive_progress_cancellation_case(
    ctx: &Ctx,
    label: &str,
    format: &str,
    extension: &str,
) -> Result<Value, String> {
    let source = cases(ctx).join(format!("archive-progress-source-{label}"));
    make_dir(&source)?;
    let source_paths = [
        source.join("first.txt"),
        source.join("second.txt"),
        source.join("third.txt"),
    ];
    for (path, contents) in source_paths.iter().zip([
        b"first archive payload\n".as_slice(),
        b"second archive payload\n".as_slice(),
        b"third archive payload\n".as_slice(),
    ]) {
        write_file(path, contents)?;
    }
    let source_before = fixture::file_pairs(&fixture::walk(&source, &source)?);

    let archive = cases(ctx).join(format!("archive-progress-source-{label}.{extension}"));
    compress_files(
        source_paths.iter().map(|path| text(path)).collect(),
        text(&archive),
        Some(format.to_string()),
        Some(format!("e2e-archive-cancel-build-{label}")),
        None,
        Arc::new(NullSink),
    )
    .await
    .map_err(|error| format!("prepare {format} cancellation archive: {error}"))?;
    let archive_before = sha_of(&archive)?;

    let output = cases(ctx).join(format!("archive-progress-output-{label}.{extension}"));
    let output_bytes = format!("preserve existing {format} output\n").into_bytes();
    write_file(&output, &output_bytes)?;
    let output_children_before = children(&cases(ctx))?;
    let compress_id = format!("e2e-archive-cancel-progress-compress-{label}");
    let (compress_control, compress_listener) =
        CancelAtFirstProgressSink::new("compress-progress", &compress_id);
    let compress_sink: Arc<dyn EventSink> = compress_control.clone();
    let compression = compress_files(
        source_paths.iter().map(|path| text(path)).collect(),
        text(&output),
        Some(format.to_string()),
        Some(compress_id),
        None,
        compress_sink,
    )
    .await;
    compress_control.finish(compress_listener).await?;
    let compression_message = expect_archive_cancelled(compression, "compression")?;
    let compression_events = compress_control.assert_one_first_progress()?;
    ensure(
        fixture::file_pairs(&fixture::walk(&source, &source)?) == source_before,
        &format!("cancelled {format} compression changed its source"),
    )?;
    ensure(
        fs::read(&output).map_err(|error| error.to_string())? == output_bytes,
        &format!("cancelled {format} compression changed its existing output"),
    )?;
    ensure(
        children(&cases(ctx))? == output_children_before,
        &format!("cancelled {format} compression left a partial or temporary output"),
    )?;

    let destination = cases(ctx).join(format!("archive-progress-destination-{label}"));
    make_dir(&destination)?;
    let sentinel = destination.join("keep.txt");
    let sentinel_bytes = format!("preserve existing {format} destination\n").into_bytes();
    write_file(&sentinel, &sentinel_bytes)?;
    let destination_before = fixture::file_pairs(&fixture::walk(&destination, &destination)?);
    let destination_children_before = children(&destination)?;
    let extract_id = format!("e2e-archive-cancel-progress-extract-{label}");
    let (extract_control, extract_listener) =
        CancelAtFirstProgressSink::new("extract-progress", &extract_id);
    let extract_sink: Arc<dyn EventSink> = extract_control.clone();
    let extraction = extract_archive(
        text(&archive),
        text(&destination),
        Some(extract_id),
        None,
        extract_sink,
    )
    .await;
    extract_control.finish(extract_listener).await?;
    let extraction_message = expect_archive_cancelled(extraction, "extraction")?;
    let extraction_events = extract_control.assert_one_first_progress()?;
    ensure(
        sha_of(&archive)? == archive_before,
        &format!("cancelled {format} extraction changed its source archive"),
    )?;
    ensure(
        fixture::file_pairs(&fixture::walk(&destination, &destination)?) == destination_before,
        &format!("cancelled {format} extraction left partial output"),
    )?;
    ensure(
        children(&destination)? == destination_children_before,
        &format!("cancelled {format} extraction left partial entries"),
    )?;
    ensure(
        fs::read(&sentinel).map_err(|error| error.to_string())? == sentinel_bytes,
        &format!("cancelled {format} extraction changed its existing destination entry"),
    )?;

    Ok(json!({
        "format": format,
        "compression": {
            "typedCancelled": true,
            "message": compression_message,
            "sourceUnchanged": true,
            "existingOutputUnchanged": true,
            "partialOutputs": 0,
            "progressEvents": compression_events,
        },
        "extraction": {
            "typedCancelled": true,
            "message": extraction_message,
            "sourceUnchanged": true,
            "existingDestinationUnchanged": true,
            "partialOutputs": 0,
            "progressEvents": extraction_events,
        },
    }))
}

/// Pre-cancels archive operations and checks their typed errors and cleanup.
pub async fn archive_cancellation_step(ctx: &Ctx) -> Result<Value, String> {
    let source = cases(ctx).join("archive-src");
    let output = cases(ctx).join("archive.zip");
    ensure(source.is_dir(), "archive cancellation source is missing")?;
    ensure(output.is_file(), "archive cancellation output is missing")?;

    let source_before = fixture::file_pairs(&fixture::walk(&source, &source)?);
    let output_before =
        fs::read(&output).map_err(|error| format!("read existing archive output: {error}"))?;
    let output_children_before = children(&cases(ctx))?;
    let compress_id = "e2e-archive-cancel-compress";
    cancel_archive_operation(compress_id.to_string()).await?;

    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    let compression = compress_files(
        vec![text(&source)],
        text(&output),
        Some("zip".to_string()),
        Some(compress_id.to_string()),
        None,
        sink,
    )
    .await;
    let (compression_typed, compression_message) = match compression {
        Ok(()) => return Err("pre-cancelled archive compression completed".to_string()),
        Err(error) => (matches!(error, CoreError::Cancelled), error.to_string()),
    };
    ensure(
        compression_typed,
        &format!("cancelled compression returned the wrong error: {compression_message}"),
    )?;
    ensure(
        compression_message == "Operation cancelled",
        &format!("cancelled compression display changed: {compression_message}"),
    )?;
    ensure(
        fixture::file_pairs(&fixture::walk(&source, &source)?) == source_before,
        "cancelled compression changed its source",
    )?;
    ensure(
        fs::read(&output).map_err(|error| error.to_string())? == output_before,
        "cancelled compression changed the existing archive output",
    )?;
    ensure(
        children(&cases(ctx))? == output_children_before,
        "cancelled compression left a partial or temporary output",
    )?;
    ensure(
        recorder.take().is_empty(),
        "cancelled compression emitted progress events",
    )?;

    let destination = cases(ctx).join("archive-cancel-out");
    make_dir(&destination)?;
    let sentinel = destination.join("keep.txt");
    write_file(&sentinel, b"preserve existing destination\n")?;
    let destination_before: Vec<Value> = fixture::walk(&ctx.root, &destination)?
        .iter()
        .map(fixture::Entry::to_json)
        .collect();
    let archive_before =
        fs::read(&output).map_err(|error| format!("read archive source: {error}"))?;
    let extract_id = "e2e-archive-cancel-extract";
    cancel_archive_operation(extract_id.to_string()).await?;

    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    let extraction = extract_archive(
        text(&output),
        text(&destination),
        Some(extract_id.to_string()),
        None,
        sink,
    )
    .await;
    let (extraction_typed, extraction_message) = match extraction {
        Ok(()) => return Err("pre-cancelled archive extraction completed".to_string()),
        Err(error) => (matches!(error, CoreError::Cancelled), error.to_string()),
    };
    ensure(
        extraction_typed,
        &format!("cancelled extraction returned the wrong error: {extraction_message}"),
    )?;
    ensure(
        extraction_message == "Operation cancelled",
        &format!("cancelled extraction display changed: {extraction_message}"),
    )?;
    ensure(
        fs::read(&output).map_err(|error| error.to_string())? == archive_before,
        "cancelled extraction changed its source archive",
    )?;
    let destination_after: Vec<Value> = fixture::walk(&ctx.root, &destination)?
        .iter()
        .map(fixture::Entry::to_json)
        .collect();
    ensure(
        destination_after == destination_before,
        "cancelled extraction changed its existing destination or left partial output",
    )?;
    ensure(
        fs::read(&sentinel).map_err(|error| error.to_string())?
            == b"preserve existing destination\n",
        "cancelled extraction changed the existing destination file",
    )?;
    ensure(
        recorder.take().is_empty(),
        "cancelled extraction emitted progress events",
    )?;

    let zip_progress = archive_progress_cancellation_case(ctx, "zip", "zip", "zip").await?;
    let tar_progress =
        archive_progress_cancellation_case(ctx, "tar-gz", "tar.gz", "tar.gz").await?;
    let seven_zip_progress = archive_progress_cancellation_case(ctx, "7z", "7z", "7z").await?;

    Ok(json!({
        "compression": {
            "typedCancelled": compression_typed,
            "message": compression_message,
            "sourceUnchanged": true,
            "existingOutputUnchanged": true,
            "partialOutputs": 0,
            "progressEvents": 0,
        },
        "extraction": {
            "typedCancelled": extraction_typed,
            "message": extraction_message,
            "sourceUnchanged": true,
            "existingDestinationUnchanged": true,
            "partialOutputs": 0,
            "progressEvents": 0,
        },
        "progressCancellation": {
            "zip": zip_progress,
            "tarGz": tar_progress,
            "sevenZip": seven_zip_progress,
        },
    }))
}

/// Lists the fixture source directory and checks names and progress events.
pub async fn directory_listing_step(ctx: &Ctx) -> Result<Value, String> {
    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    let items = get_directory_contents(
        text(&ctx.source),
        Some("e2e-directory".to_string()),
        Some(false),
        None,
        sink,
    )
    .await?;
    let events = recorder.take();
    let counts = event_counts(&events);

    let mut names: Vec<String> = items.iter().map(|item| item.name.clone()).collect();
    names.sort();
    ensure(
        names == fixture::source_children(),
        "directory listing names do not match the fixture",
    )?;
    ensure(
        counts.get("directory-contents-progress") == Some(&1),
        "directory listing did not emit exactly one progress event",
    )?;
    ensure(
        counts
            .keys()
            .all(|name| name == "directory-contents-progress"),
        "directory listing emitted an unexpected event",
    )?;

    Ok(json!({ "entries": names, "events": counts }))
}

/// Watches a fixture directory, creates a file, and waits for one change event.
pub async fn watcher_step(ctx: &Ctx) -> Result<Value, String> {
    let watched = cases(ctx).join("watch-target");
    make_dir(&watched)?;

    let state = WatcherState::default();
    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    watch_directory(text(&watched), "e2e-watcher".to_string(), &state, sink)?;
    write_file(&watched.join("watched.txt"), b"watch\n")?;

    let mut events: Vec<(String, Value)> = Vec::new();
    let mut received = false;
    for _ in 0..50 {
        events.extend(recorder.take());
        if events.iter().any(|(name, _)| name == "directory-changed") {
            received = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    unwatch_directory("e2e-watcher".to_string(), &state)?;
    ensure(
        received,
        "watcher did not emit directory-changed within five seconds",
    )?;

    let changed = events
        .iter()
        .find(|(name, _)| name == "directory-changed")
        .ok_or("watcher event disappeared after the poll")?;
    let event_kind = event_kind_group(&changed.1["eventKind"]);
    let path_matched = changed.1["eventPaths"].as_array().is_some_and(|paths| {
        paths.iter().any(|path| {
            path.as_str()
                .and_then(|value| Path::new(value).file_name())
                .and_then(|name| name.to_str())
                == Some("watched.txt")
        })
    });
    let mut event_names: Vec<String> = events.iter().map(|(name, _)| name.clone()).collect();
    event_names.sort();
    event_names.dedup();

    ensure(
        event_names == vec!["directory-changed".to_string()],
        "watcher emitted an unexpected event name",
    )?;
    ensure(path_matched, "watcher did not report the created file")?;
    ensure(
        event_kind == "file-change",
        "watcher did not report a file creation",
    )?;

    Ok(json!({
        "received": true,
        "eventNames": event_names,
        "eventKindGroup": event_kind,
        "pathMatched": path_matched,
        "unwatched": true,
    }))
}

/// Runs a non-index filename search over the fixture and records relative paths.
pub async fn search_step(ctx: &Ctx) -> Result<Value, String> {
    let results = search_files(
        text(&ctx.source),
        "notes".to_string(),
        None,
        Some("e2e-search".to_string()),
        Some(false),
    )
    .await?;
    let mut paths: Vec<String> = results
        .iter()
        .map(|result| fixture::rel(&ctx.root, Path::new(&result.path)))
        .collect();
    paths.sort();

    let expected = vec![
        "work/source/notes.txt".to_string(),
        "work/source/photos/2024/copy-of-notes.txt".to_string(),
    ];
    ensure(
        paths == expected,
        "filename search returned unexpected paths",
    )?;

    Ok(json!({ "query": "notes", "results": paths, "count": paths.len() }))
}

/// Saves settings through core, reads them back, and checks the emitted payload.
pub async fn settings_roundtrip_step(ctx: &Ctx) -> Result<Value, String> {
    let provider: Arc<dyn PathProvider> = Arc::new(FixedPathProvider::new(
        ctx.root.join("app-data"),
        ctx.root.join("app-cache"),
    ));
    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    let payload = json!({
        "theme": "light",
        "viewMode": "list",
        "enableIndexer": false,
    });
    let payload_text = serde_json::to_string(&payload).map_err(|error| error.to_string())?;

    let result =
        save_settings(provider.clone(), sink, payload_text, None, None, None, None).await?;
    let readback = get_settings_sync(provider.as_ref())?;
    let read_value: Value = serde_json::from_str(&readback).map_err(|error| error.to_string())?;
    let events = recorder.take();

    ensure(
        result.status == "saved",
        "settings save did not report saved",
    )?;
    ensure(
        read_value == result.settings,
        "read-back settings differ from the save result",
    )?;
    ensure(
        read_value["theme"] == json!("light"),
        "read-back theme is missing",
    )?;
    ensure(
        read_value["viewMode"] == json!("list"),
        "read-back view mode is missing",
    )?;
    ensure(
        read_value["_revision"] == json!(1),
        "settings revision is not deterministic",
    )?;
    ensure(
        events.len() == 1 && events[0].0 == "settings-changed",
        "settings save did not emit exactly one settings-changed event",
    )?;
    let event_payload = events[0]
        .1
        .as_str()
        .ok_or("settings-changed payload is not a string")?;
    let reported: Value = serde_json::from_str(event_payload).map_err(|error| error.to_string())?;
    ensure(
        reported == read_value,
        "settings-changed payload differs from read-back",
    )?;

    Ok(json!({
        "status": result.status,
        "settings": read_value,
        "events": event_counts(&events),
        "revision": 1,
    }))
}

/// Pre-cancels a copy operation and checks that it reports cancellation and
/// leaves the fixture tree untouched.
pub async fn cancellation_step(ctx: &Ctx) -> Result<Value, String> {
    let source = cases(ctx).join("cancel/payload.txt");
    write_file(&source, b"cancel payload\n")?;
    let destination = cases(ctx).join("cancel-dest");
    make_dir(&destination)?;

    cancel_file_operation("e2e-cancelled".to_string(), "e2e".to_string()).await?;
    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    let result = copy_items(
        vec![text(&source)],
        text(&destination),
        None,
        None,
        Some("e2e-cancelled".to_string()),
        sink,
    )
    .await;
    let (copy_cancelled, copy_message) = match result {
        Ok(()) => return Err("pre-cancelled copy completed".to_string()),
        Err(error) => (matches!(&error, CoreError::Cancelled), error.to_string()),
    };
    let events = recorder.take();

    ensure(
        copy_cancelled,
        &format!("pre-cancelled copy returned the wrong error: {copy_message}"),
    )?;
    ensure(
        sha_of(&source)? == fixture::sha256_bytes(b"cancel payload\n"),
        "cancelled copy changed its source",
    )?;
    ensure(
        children(&destination)?.is_empty(),
        "cancelled copy wrote into its destination",
    )?;
    ensure(events.is_empty(), "cancelled copy emitted progress events")?;

    let move_source = cases(ctx).join("cancel-move/payload.txt");
    write_file(&move_source, b"cancel move payload\n")?;
    let move_destination = cases(ctx).join("cancel-move-dest");
    make_dir(&move_destination)?;
    cancel_file_operation("e2e-cancelled-move".to_string(), "e2e".to_string()).await?;
    let recorder = Arc::new(RecordingSink::new());
    let sink: Arc<dyn EventSink> = recorder.clone();
    let result = move_items(
        vec![text(&move_source)],
        text(&move_destination),
        None,
        None,
        Some("e2e-cancelled-move".to_string()),
        sink,
    )
    .await;
    let (move_cancelled, move_message) = match result {
        Ok(()) => return Err("pre-cancelled move completed".to_string()),
        Err(error) => (matches!(&error, CoreError::Cancelled), error.to_string()),
    };
    let move_events = recorder.take();
    ensure(
        move_cancelled,
        &format!("pre-cancelled move returned the wrong error: {move_message}"),
    )?;
    ensure(
        sha_of(&move_source)? == fixture::sha256_bytes(b"cancel move payload\n"),
        "cancelled move changed its source",
    )?;
    ensure(
        children(&move_destination)?.is_empty(),
        "cancelled move wrote into its destination",
    )?;
    ensure(
        move_events.is_empty(),
        "cancelled move emitted progress events",
    )?;

    Ok(json!({
        "copy": {
            "typedCancelled": copy_cancelled,
            "message": copy_message,
            "destinationEntries": [],
            "sourceUnchanged": true,
            "progressEvents": 0,
        },
        "move": {
            "typedCancelled": move_cancelled,
            "message": move_message,
            "destinationEntries": [],
            "sourceUnchanged": true,
            "progressEvents": 0,
        },
    }))
}

struct CancelFileAtFirstProgressSink {
    operation_id: String,
    operation: &'static str,
    events: RecordingSink,
    request_sender: tokio::sync::mpsc::UnboundedSender<std::sync::mpsc::Sender<Result<(), String>>>,
    requested: AtomicBool,
    cancelled: AtomicBool,
    failure: Mutex<Option<String>>,
}

impl CancelFileAtFirstProgressSink {
    fn new(
        operation: &'static str,
        operation_id: &str,
    ) -> (Arc<Self>, tokio::task::JoinHandle<()>) {
        let (request_sender, mut request_receiver) =
            tokio::sync::mpsc::unbounded_channel::<std::sync::mpsc::Sender<Result<(), String>>>();
        let cancel_id = operation_id.to_string();
        let listener = tokio::spawn(async move {
            if let Some(reply) = request_receiver.recv().await {
                let result = cancel_file_operation(cancel_id, "e2e".to_string())
                    .await
                    .map_err(|error| error.to_string());
                let _ = reply.send(result);
            }
        });
        let sink = Arc::new(Self {
            operation_id: operation_id.to_string(),
            operation,
            events: RecordingSink::new(),
            request_sender,
            requested: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            failure: Mutex::new(None),
        });
        (sink, listener)
    }

    fn remember_failure(&self, failure: String) {
        *self
            .failure
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(failure);
    }

    async fn finish(&self, listener: tokio::task::JoinHandle<()>) -> Result<(), String> {
        if !self.requested.load(Ordering::Acquire) {
            listener.abort();
            return Err(format!(
                "{} copy/move did not emit its first progress event",
                self.operation
            ));
        }
        listener
            .await
            .map_err(|error| format!("file-operation cancellation listener failed: {error}"))?;
        if let Some(error) = self
            .failure
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
        {
            return Err(error);
        }
        ensure(
            self.cancelled.load(Ordering::Acquire),
            "file-operation cancellation was not acknowledged",
        )
    }

    fn assert_first_progress(&self) -> Result<usize, String> {
        let events = self.events.take();
        ensure(
            events.len() == 1,
            &format!("expected one progress event, received {}", events.len()),
        )?;
        let (event, payload) = &events[0];
        ensure(
            event == "file-operation-progress",
            &format!("received unexpected file-operation event {event}"),
        )?;
        ensure(
            payload.get("operationId").and_then(Value::as_str) == Some(self.operation_id.as_str()),
            "progress event has the wrong operation ID",
        )?;
        ensure(
            payload.get("operation").and_then(Value::as_str) == Some(self.operation),
            "progress event has the wrong operation kind",
        )?;
        ensure(
            payload.get("current").and_then(Value::as_u64) == Some(1),
            "cancellation did not follow the first published item",
        )?;
        ensure(
            payload.get("total").and_then(Value::as_u64) == Some(2),
            "cancellation fixture did not contain two planned items",
        )?;
        Ok(events.len())
    }
}

impl EventSink for CancelFileAtFirstProgressSink {
    fn emit(&self, event: &str, payload: Value) {
        self.events.emit(event, payload.clone());
        if event != "file-operation-progress"
            || payload.get("operationId").and_then(Value::as_str)
                != Some(self.operation_id.as_str())
            || payload.get("operation").and_then(Value::as_str) != Some(self.operation)
            || payload.get("current").and_then(Value::as_u64) != Some(1)
            || self.requested.swap(true, Ordering::AcqRel)
        {
            return;
        }

        let (reply, response) = std::sync::mpsc::channel();
        if self.request_sender.send(reply).is_err() {
            self.remember_failure("file-operation cancellation listener stopped early".into());
            return;
        }
        match response.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => self.cancelled.store(true, Ordering::Release),
            Ok(Err(error)) => self.remember_failure(error),
            Err(error) => self.remember_failure(format!(
                "file-operation cancellation was not acknowledged after progress: {error}"
            )),
        }
    }
}

async fn cancel_transfer_after_first_progress(
    ctx: &Ctx,
    operation: &'static str,
) -> Result<Value, String> {
    let fixture_root = cases(ctx).join(format!("cancel-after-progress-{operation}"));
    let source_root = fixture_root.join("source");
    let destination = fixture_root.join("destination");
    make_dir(&source_root)?;
    make_dir(&destination)?;

    let first_source = source_root.join("first.txt");
    let second_source = source_root.join("second.txt");
    let first_source_bytes = format!("{operation} first source bytes\n");
    let second_source_bytes = format!("{operation} second source bytes\n");
    write_file(&first_source, first_source_bytes.as_bytes())?;
    write_file(&second_source, second_source_bytes.as_bytes())?;

    let first_destination = destination.join("first.txt");
    let old_destination_bytes = format!("{operation} original destination bytes\n");
    write_file(&first_destination, old_destination_bytes.as_bytes())?;

    let operation_id = format!("e2e-cancel-after-progress-{operation}");
    let (sink, listener) = CancelFileAtFirstProgressSink::new(operation, &operation_id);
    let event_sink: Arc<dyn EventSink> = sink.clone();
    let sources = vec![text(&first_source), text(&second_source)];
    let result = match operation {
        "copy" => {
            copy_items(
                sources,
                text(&destination),
                Some("overwrite".to_string()),
                None,
                Some(operation_id),
                event_sink,
            )
            .await
        }
        "move" => {
            move_items(
                sources,
                text(&destination),
                Some("overwrite".to_string()),
                None,
                Some(operation_id),
                event_sink,
            )
            .await
        }
        _ => return Err(format!("unsupported cancellation fixture: {operation}")),
    };
    sink.finish(listener).await?;
    let error = match result {
        Ok(()) => return Err(format!("progress-cancelled {operation} completed")),
        Err(error) => error,
    };
    ensure(
        matches!(&error, CoreError::Cancelled),
        &format!("cancelled {operation} returned the wrong error: {error}"),
    )?;
    ensure(
        error.to_string() == "Operation cancelled",
        "file-operation cancellation display changed",
    )?;
    let progress_events = sink.assert_first_progress()?;

    ensure(
        sha_of(&first_source)? == fixture::sha256_bytes(first_source_bytes.as_bytes())
            && sha_of(&second_source)? == fixture::sha256_bytes(second_source_bytes.as_bytes()),
        &format!("cancelled {operation} changed a source file"),
    )?;
    ensure(
        sha_of(&first_destination)? == fixture::sha256_bytes(old_destination_bytes.as_bytes()),
        &format!("cancelled {operation} did not restore overwritten destination bytes"),
    )?;
    ensure(
        children(&destination)? == ["first.txt"],
        &format!("cancelled {operation} left a partial output or backup"),
    )?;

    Ok(json!({
        "typedCancelled": true,
        "display": "Operation cancelled",
        "firstItemPublishedBeforeCancel": true,
        "sourceFilesPreserved": true,
        "overwrittenDestinationRestored": true,
        "partialOutputs": 0,
        "progressEvents": progress_events,
    }))
}

/// Cancels multi-item copy and move after the first item is published and
/// checks rollback and overwrite restoration.
pub async fn copy_move_cancellation_rollback_step(ctx: &Ctx) -> Result<Value, String> {
    let copy = cancel_transfer_after_first_progress(ctx, "copy").await?;
    let moved = cancel_transfer_after_first_progress(ctx, "move").await?;
    let move_operation_id = "e2e-cancel-after-progress-move";
    let move_record = list_transfer_recovery()?
        .into_iter()
        .find(|record| record.operation_id.as_deref() == Some(move_operation_id))
        .ok_or("cancelled move recovery record was not retained")?;
    ensure(
        move_record.kind == "move" && move_record.status == "needsAttention",
        "cancelled move recovery record lost its review status",
    )?;
    for path in move_record
        .staging_paths
        .iter()
        .chain(&move_record.backup_paths)
        .chain(&move_record.retained_paths)
    {
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Ok(_) => {
                return Err(format!(
                    "cancelled move recovery path remains after rollback: {path}"
                ));
            }
            Err(error) => {
                return Err(format!(
                    "cannot verify cancelled move recovery path {path}: {error}"
                ));
            }
        }
    }
    Ok(json!({
        "copy": copy,
        "move": moved,
        "moveRecoveryRecordRetained": true,
        "moveRecoveryStatus": "needsAttention",
        "moveRecoveryPathsRemain": 0,
    }))
}

fn expect_destination_conflict(
    result: Result<(), CoreError>,
    item_name: &str,
    operation: &str,
) -> Result<String, String> {
    match result {
        Ok(()) => Err(format!(
            "{operation} accepted an unresolved destination conflict"
        )),
        Err(CoreError::DestinationConflict(actual)) if actual == item_name => {
            let error = CoreError::DestinationConflict(actual);
            let message = error.to_string();
            ensure(
                message == format!("CONFLICT:{item_name}"),
                &format!("{operation} conflict display changed: {message}"),
            )?;
            Ok(message)
        }
        Err(error) => Err(format!(
            "{operation} returned the wrong typed conflict: {error}"
        )),
    }
}

fn prepare_collision(
    ctx: &Ctx,
    operation: &str,
) -> Result<(PathBuf, PathBuf, String, String), String> {
    let root = cases(ctx).join(format!("typed-conflicts/{operation}"));
    let source_dir = root.join("source");
    let destination = root.join("destination");
    make_dir(&source_dir)?;
    make_dir(&destination)?;
    let source = source_dir.join("payload.txt");
    let existing = destination.join("payload.txt");
    let source_bytes = format!("{operation} source\n").into_bytes();
    let existing_bytes = format!("{operation} destination\n").into_bytes();
    write_file(&source, &source_bytes)?;
    write_file(&existing, &existing_bytes)?;
    Ok((
        source,
        existing,
        fixture::sha256_bytes(&source_bytes),
        fixture::sha256_bytes(&existing_bytes),
    ))
}

/// Checks typed conflicts at normal and elevated batch-planning boundaries.
/// Elevated collisions are unresolved during planning, before any privilege
/// helper or native elevation prompt can run.
pub async fn typed_transfer_errors_step(ctx: &Ctx) -> Result<Value, String> {
    let (copy_source, copy_destination, copy_source_sha, copy_destination_sha) =
        prepare_collision(ctx, "copy")?;
    let copy_events = Arc::new(RecordingSink::new());
    let copy_sink: Arc<dyn EventSink> = copy_events.clone();
    let copy_result = copy_items(
        vec![text(&copy_source)],
        text(
            copy_destination
                .parent()
                .ok_or("copy destination has no parent")?,
        ),
        None,
        None,
        Some("e2e-typed-copy-conflict".to_string()),
        copy_sink,
    )
    .await;
    let copy_display = expect_destination_conflict(copy_result, "payload.txt", "copy")?;
    let copy_progress = copy_events.take();
    ensure(copy_progress.is_empty(), "copy conflict emitted progress")?;
    ensure(
        sha_of(&copy_source)? == copy_source_sha
            && sha_of(&copy_destination)? == copy_destination_sha,
        "copy conflict changed a fixture file",
    )?;

    let (move_source, move_destination, move_source_sha, move_destination_sha) =
        prepare_collision(ctx, "move")?;
    let move_events = Arc::new(RecordingSink::new());
    let move_sink: Arc<dyn EventSink> = move_events.clone();
    let move_result = move_items(
        vec![text(&move_source)],
        text(
            move_destination
                .parent()
                .ok_or("move destination has no parent")?,
        ),
        None,
        None,
        Some("e2e-typed-move-conflict".to_string()),
        move_sink,
    )
    .await;
    let move_display = expect_destination_conflict(move_result, "payload.txt", "move")?;
    let move_progress = move_events.take();
    ensure(move_progress.is_empty(), "move conflict emitted progress")?;
    ensure(
        sha_of(&move_source)? == move_source_sha
            && sha_of(&move_destination)? == move_destination_sha,
        "move conflict changed a fixture file",
    )?;

    let (
        elevated_copy_source,
        elevated_copy_destination,
        elevated_copy_source_sha,
        elevated_copy_destination_sha,
    ) = prepare_collision(ctx, "elevated-copy-batch")?;
    let elevated_copy_result = elevated_copy_batch(
        vec![text(&elevated_copy_source)],
        text(
            elevated_copy_destination
                .parent()
                .ok_or("elevated copy destination has no parent")?,
        ),
        None,
        None,
    )
    .await;
    let elevated_copy_display =
        expect_destination_conflict(elevated_copy_result, "payload.txt", "elevated copy batch")?;
    ensure(
        sha_of(&elevated_copy_source)? == elevated_copy_source_sha
            && sha_of(&elevated_copy_destination)? == elevated_copy_destination_sha,
        "elevated copy planner conflict changed a fixture file",
    )?;

    let (
        elevated_move_source,
        elevated_move_destination,
        elevated_move_source_sha,
        elevated_move_destination_sha,
    ) = prepare_collision(ctx, "elevated-move-batch")?;
    let elevated_move_result = elevated_move_batch(
        vec![text(&elevated_move_source)],
        text(
            elevated_move_destination
                .parent()
                .ok_or("elevated move destination has no parent")?,
        ),
        None,
        None,
    )
    .await;
    let elevated_move_display =
        expect_destination_conflict(elevated_move_result, "payload.txt", "elevated move batch")?;
    ensure(
        sha_of(&elevated_move_source)? == elevated_move_source_sha
            && sha_of(&elevated_move_destination)? == elevated_move_destination_sha,
        "elevated move planner conflict changed a fixture file",
    )?;

    Ok(json!({
        "copy": { "display": copy_display, "sourceUnchanged": true, "destinationUnchanged": true, "progressEvents": 0 },
        "move": { "display": move_display, "sourceUnchanged": true, "destinationUnchanged": true, "progressEvents": 0 },
        "elevatedCopyBatch": { "display": elevated_copy_display, "sourceUnchanged": true, "destinationUnchanged": true, "stoppedInPlanner": true },
        "elevatedMoveBatch": { "display": elevated_move_display, "sourceUnchanged": true, "destinationUnchanged": true, "stoppedInPlanner": true },
    }))
}

/// Exercises both undo and redo paths after copy and move history share the
/// live recovery journal.
pub async fn copy_move_undo_redo_history(ctx: &Ctx) -> Result<Value, String> {
    let root = cases(ctx).join("copy-move-undo-redo");
    let copies = root.join("copies");
    let moved = root.join("moved");
    make_dir(&copies)?;
    make_dir(&moved)?;
    let payload = root.join("payload.txt");
    let bytes = b"known issue payload\n";
    write_file(&payload, bytes)?;

    let sink: Arc<dyn EventSink> = Arc::new(NullSink);
    copy_items(
        vec![text(&payload)],
        text(&copies),
        None,
        None,
        Some("e2e-known-copy".to_string()),
        sink.clone(),
    )
    .await?;
    let source_sha = sha_of(&payload)?;
    let copied = copies.join("payload.txt");
    ensure(
        copied.is_file() && sha_of(&copied)? == source_sha,
        "copy setup did not preserve the source hash",
    )?;

    move_items(
        vec![text(&copied)],
        text(&moved),
        None,
        None,
        Some("e2e-known-move".to_string()),
        sink,
    )
    .await?;
    ensure(
        !copied.exists() && sha_of(&moved.join("payload.txt"))? == source_sha,
        "move setup did not preserve the copied hash",
    )?;

    let journal_path = ctx.root.join("app-data/transfer-recovery/journal.json");
    let journal_before =
        fs::read(&journal_path).map_err(|error| format!("read recovery journal: {error}"))?;
    let journal: Value = serde_json::from_slice(&journal_before)
        .map_err(|error| format!("parse recovery journal: {error}"))?;
    let copy_record_id = journal["records"]
        .as_array()
        .and_then(|records| {
            records.iter().find_map(|record| {
                (record["operationId"] == "e2e-known-copy")
                    .then(|| record["id"].as_str())
                    .flatten()
            })
        })
        .ok_or("copy journal record was not preserved after move")?;
    match complete_transfer_recovery(copy_record_id.to_string()) {
        Err(CoreError::Message(message))
            if message == "Recovery record is owned by undo history and cannot be completed" => {}
        Err(error) => {
            return Err(format!(
                "history-owned completion returned the wrong error: {error}"
            ))
        }
        Ok(()) => return Err("completion accepted a record owned by undo history".to_string()),
    }
    ensure(
        fs::read(&journal_path).map_err(|error| error.to_string())? == journal_before,
        "refused history-owned completion changed the journal",
    )?;
    ensure(
        sha_of(&payload)? == source_sha && sha_of(&moved.join("payload.txt"))? == source_sha,
        "refused history-owned completion changed source or destination files",
    )?;

    undo_action().await?;
    ensure(
        copied.is_file() && sha_of(&copied)? == source_sha,
        "undo move did not restore the copied hash",
    )?;
    ensure(
        children(&moved)?.is_empty(),
        "undo move left an item in the moved directory",
    )?;

    undo_action().await?;
    ensure(
        !copied.exists() && sha_of(&payload)? == source_sha,
        "undo copy did not remove the destination and preserve the source",
    )?;
    let retained_workspaces = children(&copies)?;
    ensure(
        retained_workspaces.len() == 1 && retained_workspaces[0].starts_with(".iyeris-undo-"),
        "undo copy did not retain exactly one redo workspace",
    )?;
    let retained_content = copies.join(&retained_workspaces[0]).join("content");
    ensure(
        sha_of(&retained_content)? == source_sha,
        "undo copy retained different bytes for redo",
    )?;
    let copy_recovery = list_transfer_recovery()?
        .into_iter()
        .find(|record| record.operation_id.as_deref() == Some("e2e-known-copy"))
        .ok_or("copy undo did not leave its retained workspace journaled")?;
    ensure(
        copy_recovery
            .retained_paths
            .iter()
            .any(|path| Path::new(path) == retained_content.as_path()),
        "copy undo journal omitted the retained redo workspace",
    )?;
    ensure(children(&moved)?.is_empty(), "undo copy left moved output")?;

    redo_action().await?;
    ensure(
        copied.is_file() && sha_of(&copied)? == source_sha,
        "redo copy did not restore the copied hash",
    )?;
    redo_action().await?;
    let moved_file = moved.join("payload.txt");
    ensure(
        !copied.exists() && moved_file.is_file() && sha_of(&moved_file)? == source_sha,
        "redo move did not restore the moved hash",
    )?;
    ensure(
        sha_of(&payload)? == source_sha,
        "copy/move history changed the original source",
    )?;
    let unfinished = list_transfer_recovery()?;
    let unfinished_operations: Vec<String> = unfinished
        .iter()
        .filter(|record| {
            matches!(
                record.operation_id.as_deref(),
                Some("e2e-known-copy" | "e2e-known-move")
            )
        })
        .map(|record| record.id.clone())
        .collect();
    ensure(
        unfinished_operations.is_empty(),
        "copy/move history left unfinished recovery records",
    )?;

    Ok(json!({
        "sourceSha256": source_sha,
        "undoMoveRestoredHash": true,
        "undoCopyRemovedOutput": true,
        "redoCopyRestoredHash": true,
        "redoMoveRestoredHash": true,
        "sourceUnchanged": true,
        "unfinishedOperationRecords": unfinished_operations,
        "copies": children(&copies)?,
        "moved": children(&moved)?,
    }))
}
