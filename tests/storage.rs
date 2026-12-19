//! File policy, retention, rotation and failure handling.

use rats_logging::{
    Config, Destination, Error, FailureStage, FilePolicy, Format, LevelFilter, Logger, tracing,
};
mod support;

use std::{
    fs,
    num::NonZeroU64,
    path::Path,
    time::{Duration, SystemTime},
};

fn open(path: &Path, policy: FilePolicy) -> Result<Logger, Error> {
    Logger::new(Config::new(
        "files",
        LevelFilter::INFO,
        vec![Destination::file(Format::Json, path, policy)],
    ))
}

fn archive_names(path: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("current.log.rats.") && !name.ends_with(".lock"))
        .collect();
    names.sort();
    names
}

#[test]
fn rotates_by_size_reuses_original_file_and_keeps_at_most_two_archives() {
    let dir = support::private_dir();
    let path = dir.path().join("current.log");
    let policy = FilePolicy {
        max_bytes: NonZeroU64::new(210),
        retain_count: Some(2),
        ..FilePolicy::default()
    };
    for start in [0, 3] {
        let logger = open(&path, policy.clone()).unwrap();
        logger.in_scope(|| {
            for sequence in start..start + 3 {
                tracing::info!(sequence, "rotation-test");
            }
        });
        logger.shutdown().unwrap();
    }
    let names = archive_names(dir.path());
    assert_eq!(names.len(), 2);
    let paths = names.iter().map(|name| dir.path().join(name)).chain([path]);
    for (sequence, path) in (3..6).zip(paths) {
        let bytes = fs::read(path).unwrap();
        assert!(bytes.len() <= 210);
        let record: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(record["fields"]["sequence"], sequence);
    }
}

#[test]
fn rotates_an_existing_file_from_a_previous_utc_day_and_prunes_by_age() {
    let dir = support::private_dir();
    let path = dir.path().join("current.log");
    let logger = open(&path, FilePolicy::default()).unwrap();
    logger.in_scope(|| tracing::warn!("previous UTC day"));
    logger.shutdown().unwrap();
    let old = SystemTime::now() - Duration::from_secs(48 * 3600);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let logger = open(
        &path,
        FilePolicy {
            daily: true,
            retain_age: Some(Duration::from_secs(24 * 3600)),
            ..FilePolicy::default()
        },
    )
    .unwrap();
    logger.in_scope(|| tracing::warn!("today"));
    logger.shutdown().unwrap();
    assert!(archive_names(dir.path()).is_empty());
    let contents = fs::read_to_string(path).unwrap();
    assert!(contents.contains("today"));
    assert!(!contents.contains("previous"));
}

#[test]
fn rejects_oversize_record_without_writing_a_fragment() {
    let dir = support::private_dir();
    let path = dir.path().join("current.log");
    let logger = open(
        &path,
        FilePolicy {
            max_bytes: NonZeroU64::new(10),
            ..FilePolicy::default()
        },
    )
    .unwrap();
    logger.in_scope(|| tracing::info!("oversized"));
    assert!(matches!(logger.shutdown(), Err(Error::Sink(f)) if f.stage == FailureStage::Write));
    assert_eq!(logger.stats().write_failures, 1);
    assert!(fs::read(path).unwrap().is_empty());
}

#[test]
fn refuses_two_active_instances_in_the_same_namespace() {
    let dir = support::private_dir();
    let path = dir.path().join("current.log");
    let first = open(&path, FilePolicy::default()).unwrap();
    assert!(matches!(
        open(&path, FilePolicy::default()),
        Err(Error::Destination { .. })
    ));
    first.shutdown().unwrap();
    assert!(open(&path, FilePolicy::default()).is_ok());
}

#[test]
#[cfg(unix)]
fn creates_private_files_and_refuses_broad_permissions_links_and_writable_directories() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let dir = support::private_dir();
    let path = dir.path().join("current.log");
    let logger = open(&path, FilePolicy::default()).unwrap();
    logger.shutdown().unwrap();
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(
        dir.path()
            .join("current.log.rats.lock")
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let alias = dir.path().join("alias.log");
    symlink(&path, &alias).unwrap();
    assert!(matches!(
        open(&alias, FilePolicy::default()),
        Err(Error::Destination { .. })
    ));
    let hard = dir.path().join("hard.log");
    fs::hard_link(&path, &hard).unwrap();
    assert!(matches!(
        open(&path, FilePolicy::default()),
        Err(Error::Destination { .. })
    ));
    fs::remove_file(hard).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(
        matches!(open(&path, FilePolicy::default()), Err(Error::Destination { source, .. })
        if source.kind() == std::io::ErrorKind::PermissionDenied)
    );
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o777)).unwrap();
    assert!(
        matches!(open(&path, FilePolicy::default()), Err(Error::Destination { source, .. })
        if source.kind() == std::io::ErrorKind::PermissionDenied)
    );
}

#[test]
#[cfg(feature = "compression")]
fn compresses_archives_using_the_same_retention_namespace() {
    use std::io::Read;
    let dir = support::private_dir();
    let path = dir.path().join("current.log");
    let logger = open(
        &path,
        FilePolicy {
            max_bytes: NonZeroU64::new(200),
            retain_count: Some(1),
            gzip: true,
            ..FilePolicy::default()
        },
    )
    .unwrap();
    logger.in_scope(|| {
        for index in 0..3_u32 {
            tracing::warn!(index, "archive");
        }
    });
    logger.shutdown().unwrap();
    let names = archive_names(dir.path());
    assert_eq!(names.len(), 1);
    assert!(names[0].ends_with(".gz"));
    let archive = fs::File::open(dir.path().join(&names[0])).unwrap();
    let mut decoded = String::new();
    flate2::read::GzDecoder::new(archive)
        .read_to_string(&mut decoded)
        .unwrap();
    let event: serde_json::Value = serde_json::from_str(&decoded).unwrap();
    assert_eq!(event["fields"]["index"], 1);
}
