//! Failure modes for v4 instance locking, exercised only under the E2E temp root.
//!
//! - Two processes can both acquire one profile, the child fails to keep its
//!   guard through the hold handshake, or release does not permit reacquire.
//! - A distinct profile shares the first profile's lock namespace.
//! - The persistent lock file is removed, truncated, or changed while locking.
//! - A stale lock file prevents a new process from starting after release.
//! - Symlink or non-regular lock paths are followed or accepted.
//! - The subprocess accidentally uses the user's real profile.

use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};

use iyeris_core::lifecycle;
use iyeris_core::seams::FixedPathProvider;
use iyeris_core::CoreError;
use serde_json::{json, Value};

use crate::steps::Ctx;

const PROBE_ARGUMENT: &str = "--iyeris-v4-instance-lock-probe";
const LOCK_FILE_NAME: &str = ".iyeris-v4-instance.lock";
const CONTENTION_MESSAGE: &str = "Another IYERIS v4 instance is already running";
const LOCK_SENTINEL: &[u8] = b"fixture data must survive instance locking\n";

/// Dispatches the fixture-only subprocess mode before the regular E2E run.
pub fn run_probe_from_args() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new(PROBE_ARGUMENT)) {
        return None;
    }
    let Some(profile) = args.next() else {
        eprintln!("instance probe needs a fixture profile path");
        return Some(2);
    };
    let Some(cache) = args.next() else {
        eprintln!("instance probe needs a fixture cache path");
        return Some(2);
    };
    Some(run_probe(PathBuf::from(profile), PathBuf::from(cache)))
}

fn run_probe(profile: PathBuf, cache: PathBuf) -> i32 {
    let paths = FixedPathProvider::new(profile, cache);
    let guard = match lifecycle::acquire_instance(&paths) {
        Ok(guard) => guard,
        Err(error) => {
            eprintln!("instance probe could not acquire fixture lock: {error}");
            return 1;
        }
    };

    let stdout = std::io::stdout();
    let mut output = stdout.lock();
    if writeln!(output, "READY")
        .and_then(|()| output.flush())
        .is_err()
    {
        return 3;
    }
    drop(output);

    let mut request = String::new();
    let stdin = std::io::stdin();
    match stdin.lock().read_line(&mut request) {
        Ok(1..) if request.trim_end() == "release" => {}
        Ok(_) => {
            eprintln!("instance probe received no release request");
            return 3;
        }
        Err(error) => {
            eprintln!("instance probe could not read release request: {error}");
            return 3;
        }
    }
    drop(guard);

    let stdout = std::io::stdout();
    let mut output = stdout.lock();
    if writeln!(output, "RELEASED")
        .and_then(|()| output.flush())
        .is_err()
    {
        return 3;
    }
    0
}

struct ChildGuard {
    child: Child,
    finished: bool,
}

impl ChildGuard {
    fn spawn(profile: &Path, cache: &Path) -> Result<Self, String> {
        let executable =
            std::env::current_exe().map_err(|error| format!("resolve E2E executable: {error}"))?;
        let child = Command::new(executable)
            .arg(PROBE_ARGUMENT)
            .arg(profile)
            .arg(cache)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("spawn fixture instance probe: {error}"))?;
        Ok(Self {
            child,
            finished: false,
        })
    }

    fn wait(&mut self) -> Result<ExitStatus, String> {
        let status = self
            .child
            .wait()
            .map_err(|error| format!("wait for fixture instance probe: {error}"))?;
        self.finished = true;
        Ok(status)
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if !self.finished {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string())
    }
}

fn ensure_lock_file_unchanged(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("inspect persistent lock file: {error}"))?;
    ensure(
        metadata.is_file() && !metadata.file_type().is_symlink(),
        "persistent instance lock path is not a regular file",
    )?;
    ensure(
        fs::read(path).map_err(|error| format!("read persistent lock file: {error}"))?
            == LOCK_SENTINEL,
        "instance locking changed existing lock-file bytes",
    )
}

/// Runs a real two-process lock contention and release sequence using only
/// temporary paths supplied through `FixedPathProvider`.
pub fn instance_lock_step(ctx: &Ctx) -> Result<Value, String> {
    let root = ctx.root.join("instance-lock-fixture");
    let profile = root.join("profile-one");
    let other_profile = root.join("profile-two");
    let cache = root.join("cache-one");
    fs::create_dir_all(&profile).map_err(|error| format!("create fixture profile: {error}"))?;

    let lock_path = profile.join(LOCK_FILE_NAME);
    fs::write(&lock_path, LOCK_SENTINEL)
        .map_err(|error| format!("plant fixture lock-file sentinel: {error}"))?;

    let mut child = ChildGuard::spawn(&profile, &cache)?;
    let stdout = child
        .child
        .stdout
        .take()
        .ok_or("fixture instance probe has no stdout")?;
    let mut output = BufReader::new(stdout);
    let mut ready = String::new();
    output
        .read_line(&mut ready)
        .map_err(|error| format!("wait for fixture instance lock: {error}"))?;
    ensure(
        ready == "READY\n",
        &format!(
            "fixture process did not acquire the v4 lock: {}",
            ready.trim()
        ),
    )?;

    let provider = FixedPathProvider::new(profile.clone(), cache.clone());
    let contention = lifecycle::acquire_instance(&provider);
    let contention_rejected = match &contention {
        Err(CoreError::Message(message)) => message == CONTENTION_MESSAGE,
        _ => false,
    };
    let contention_display = contention
        .as_ref()
        .err()
        .map(ToString::to_string)
        .unwrap_or_else(|| "lock unexpectedly acquired".to_string());
    if let Ok(guard) = contention {
        drop(guard);
    }

    let other_paths = FixedPathProvider::new(other_profile.clone(), root.join("cache-two"));
    let separate_profile_allowed = match lifecycle::acquire_instance(&other_paths) {
        Ok(guard) => {
            drop(guard);
            true
        }
        Err(_) => false,
    };

    let mut stdin = child
        .child
        .stdin
        .take()
        .ok_or("fixture instance probe has no stdin")?;
    stdin
        .write_all(b"release\n")
        .and_then(|()| stdin.flush())
        .map_err(|error| format!("release fixture instance probe: {error}"))?;
    drop(stdin);

    let mut released = String::new();
    output
        .read_line(&mut released)
        .map_err(|error| format!("wait for fixture lock release: {error}"))?;
    ensure(
        released == "RELEASED\n",
        &format!(
            "fixture process did not release its lock: {}",
            released.trim()
        ),
    )?;
    ensure(
        child.wait()?.success(),
        "fixture instance probe exited unsuccessfully",
    )?;

    ensure(
        contention_rejected,
        &format!("same-profile contention returned {contention_display}"),
    )?;
    ensure(
        separate_profile_allowed,
        "distinct profile could not acquire its independent lock",
    )?;
    ensure_lock_file_unchanged(&lock_path)?;

    // The file persists, but an OS lock does not: a later launch must be able
    // to acquire the same profile after the prior process exits.
    let reacquired = lifecycle::acquire_instance(&provider)
        .map_err(|error| format!("reacquire after subprocess release: {error}"))?;
    drop(reacquired);
    ensure_lock_file_unchanged(&lock_path)?;

    let nonregular_profile = root.join("profile-nonregular");
    let nonregular_path = nonregular_profile.join(LOCK_FILE_NAME);
    fs::create_dir_all(&nonregular_path)
        .map_err(|error| format!("create non-regular lock fixture: {error}"))?;
    let nonregular_provider = FixedPathProvider::new(nonregular_profile, root.join("cache-three"));
    ensure(
        lifecycle::acquire_instance(&nonregular_provider).is_err(),
        "non-regular lock path was accepted",
    )?;

    #[cfg(unix)]
    let symlink_rejected = {
        use std::os::unix::fs::symlink;

        let symlink_profile = root.join("profile-symlink");
        fs::create_dir_all(&symlink_profile)
            .map_err(|error| format!("create symlink profile fixture: {error}"))?;
        let target = root.join("user-file-target");
        fs::write(&target, b"user bytes must remain intact\n")
            .map_err(|error| format!("create symlink target fixture: {error}"))?;
        symlink(&target, symlink_profile.join(LOCK_FILE_NAME))
            .map_err(|error| format!("create lock symlink fixture: {error}"))?;
        let symlink_provider = FixedPathProvider::new(symlink_profile, root.join("cache-four"));
        let rejected = lifecycle::acquire_instance(&symlink_provider).is_err();
        ensure(
            fs::read(&target).map_err(|error| format!("read symlink target fixture: {error}"))?
                == b"user bytes must remain intact\n",
            "instance lock changed a symlink target",
        )?;
        ensure(rejected, "symlink lock path was accepted")?;
        true
    };
    #[cfg(not(unix))]
    let symlink_rejected = false;

    Ok(json!({
        "contentionRejected": true,
        "contentionDisplay": contention_display,
        "separateProfileAllowed": true,
        "lockFilePersisted": true,
        "existingLockBytesPreserved": true,
        "reacquiredAfterRelease": true,
        "nonRegularPathRejected": true,
        "symlinkPathRejected": symlink_rejected,
        "usesFixtureProfile": true,
    }))
}
