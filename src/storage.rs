use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    num::NonZeroU64,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use time::{Date, OffsetDateTime};

use crate::Error;

/// Storage mechanisms selected by the application for a file destination.
///
/// The parent directory must already exist. The application owns and controls
/// that directory and its ancestors, including the namespace used for rotation.
#[derive(Clone, Debug, Default)]
pub struct FilePolicy {
    /// Rotate before an accepted record would exceed this size.
    ///
    /// A single record larger than the limit fails without writing a fragment.
    pub max_bytes: Option<NonZeroU64>,
    /// Rotate a nonempty active file when its UTC date changes.
    pub daily: bool,
    /// Keep at most this many archives, excluding the active file.
    pub retain_count: Option<usize>,
    /// Remove archives older than this age at startup and on writes.
    pub retain_age: Option<Duration>,
    /// Compress rotated archives with gzip.
    #[cfg(feature = "compression")]
    pub gzip: bool,
}

impl FilePolicy {
    pub(crate) fn validate(&self, path: &Path) -> Result<(), Error> {
        if path.file_name().is_none() {
            return Err(Error::Config("file destination needs a file name"));
        }
        if (self.retain_count.is_some() || self.retain_age.is_some())
            && !(self.daily || self.max_bytes.is_some())
        {
            return Err(Error::Config("retention requires rotation"));
        }
        #[cfg(feature = "compression")]
        if self.gzip && !(self.daily || self.max_bytes.is_some()) {
            return Err(Error::Config("compression requires rotation"));
        }
        Ok(())
    }
}

pub(crate) struct LogFile {
    path: PathBuf,
    prefix: OsString,
    policy: FilePolicy,
    active: Option<File>,
    bytes: u64,
    day: Date,
    next_archive: u64,
    next_prune: Option<SystemTime>,
    _lease: File,
}

impl LogFile {
    pub(crate) fn open(path: PathBuf, policy: FilePolicy) -> io::Result<Self> {
        let parent = parent(&path);
        let directory = parent.symlink_metadata()?;
        if !directory.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "log parent must be a real directory",
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if directory.permissions().mode() & 0o022 != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "log parent is writable by others",
                ));
            }
        }

        let mut prefix = path.file_name().unwrap().to_os_string();
        prefix.push(".rats.");
        let mut lease_name = prefix.clone();
        lease_name.push("lock");
        let lease = open_private(&parent.join(lease_name))?;
        lease.try_lock()?;

        let active = open_private(&path)?;
        let metadata = active.metadata()?;
        let mut log = Self {
            path,
            prefix,
            policy,
            active: Some(active),
            bytes: metadata.len(),
            day: OffsetDateTime::from(metadata.modified()?).date(),
            next_archive: 1,
            next_prune: None,
            _lease: lease,
        };
        if log.policy.daily || log.policy.max_bytes.is_some() {
            let archives = log.archives()?;
            if let Some(last) = archives.last() {
                log.next_archive = last
                    .number
                    .checked_add(1)
                    .ok_or_else(|| io::Error::other("log archive sequence exhausted"))?;
            }
            log.prune(archives)?;
        }
        Ok(log)
    }

    fn archives(&self) -> io::Result<Vec<Archive>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(parent(&self.path))? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(suffix) = name
                .as_encoded_bytes()
                .strip_prefix(self.prefix.as_encoded_bytes())
            else {
                continue;
            };
            let sequence = suffix.strip_suffix(b".gz").unwrap_or(suffix);
            if sequence.len() != 20
                || !sequence.iter().all(u8::is_ascii_digit)
                || !entry.file_type()?.is_file()
            {
                continue;
            }
            let Ok(number) = std::str::from_utf8(sequence).unwrap().parse::<u64>() else {
                continue;
            };
            entries.push(Archive {
                number,
                path: entry.path(),
                modified: entry.metadata()?.modified()?,
            });
        }
        entries.sort_unstable_by_key(|entry| entry.number);
        Ok(entries)
    }

    fn prune(&mut self, archives: Vec<Archive>) -> io::Result<()> {
        let now = SystemTime::now();
        let remove = archives
            .len()
            .saturating_sub(self.policy.retain_count.unwrap_or(archives.len()));
        self.next_prune = None;
        for (index, archive) in archives.into_iter().enumerate() {
            let expires = self
                .policy
                .retain_age
                .and_then(|age| archive.modified.checked_add(age));
            if index < remove || expires.is_some_and(|expires| now >= expires) {
                fs::remove_file(archive.path)?;
            } else if let Some(expires) = expires {
                self.next_prune = Some(self.next_prune.map_or(expires, |next| next.min(expires)));
            }
        }
        Ok(())
    }

    fn rollover(&mut self, day: Date) -> io::Result<()> {
        let sequence = self.next_archive;
        let next = sequence
            .checked_add(1)
            .ok_or_else(|| io::Error::other("log archive sequence exhausted"))?;
        let mut name = self.prefix.clone();
        name.push(format!("{sequence:020}"));
        let archive = parent(&self.path).join(&name);
        self.flush()?;
        match archive.symlink_metadata() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "log archive already exists",
                ));
            }
        }
        fs::rename(&self.path, &archive)?;
        self.active = None;
        self.bytes = 0;
        self.day = day;
        self.next_archive = next;

        #[cfg(feature = "compression")]
        if self.policy.gzip {
            name.push(".gz");
            compress(&archive, &parent(&self.path).join(name))?;
        }

        self.prune(self.archives()?)?;
        Ok(())
    }
}

impl Write for LogFile {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let size = line.len() as u64;
        let limit = self.policy.max_bytes.map(NonZeroU64::get);
        if limit.is_some_and(|max| size > max) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "encoded record exceeds file size limit",
            ));
        }
        let today = OffsetDateTime::now_utc().date();
        if self.bytes > 0
            && ((self.policy.daily && self.day != today)
                || limit.is_some_and(|max| self.bytes.saturating_add(size) > max))
        {
            self.rollover(today)?;
        }
        if self
            .next_prune
            .is_some_and(|deadline| SystemTime::now() >= deadline)
        {
            self.prune(self.archives()?)?;
        }
        if self.active.is_none() {
            self.active = Some(open_private(&self.path)?);
        }
        let active = self.active.as_mut().unwrap();
        match active.write_all(line) {
            Ok(()) => {
                self.bytes = self.bytes.saturating_add(size);
                self.day = today;
                Ok(line.len())
            }
            Err(error) => {
                if let Ok(metadata) = active.metadata() {
                    self.bytes = metadata.len();
                }
                Err(error)
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(active) = &self.active {
            active.sync_data()?;
        }
        Ok(())
    }
}

struct Archive {
    number: u64,
    path: PathBuf,
    modified: SystemTime,
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn open_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).append(true).create(true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
        options
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        let file = options.open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file()
            || metadata.nlink() != 1
            || metadata.permissions().mode() & 0o077 != 0
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "log needs a private regular file",
            ));
        }
        Ok(file)
    }
    #[cfg(not(unix))]
    {
        match path.symlink_metadata() {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "log needs a regular file",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        options.open(path)
    }
}

#[cfg(feature = "compression")]
fn compress(source: &Path, destination: &Path) -> io::Result<()> {
    let mut input = File::open(source)?;
    let mut output = tempfile::NamedTempFile::new_in(parent(destination))?;
    let mut encoder = flate2::write::GzEncoder::new(&mut output, flate2::Compression::fast());
    io::copy(&mut input, &mut encoder)?;
    encoder.finish()?.as_file().sync_all()?;
    output.persist_noclobber(destination)?;
    fs::remove_file(source)
}
