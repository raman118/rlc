//! Linux x86-64 probe worker. The parent passes one opened file and validates
//! the complete response before printing anything from the worker.
use anyhow::{bail, ensure, Context, Result};
use rlc_core::{MediaInfo, StreamInfo, StreamKind, TimeBase};
use rlc_demux::{Demuxer, FfmpegDemuxer};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::{
        fd::{AsFd, AsRawFd, FromRawFd},
        unix::fs::OpenOptionsExt,
    },
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

pub const WORKER: &str = "__info-worker";
const VERSION: &str = "RLC-INFO-1";
const MAX_RESPONSE: usize = 32 * 1024;
const MAX_STREAMS: usize = 128;
const WALL_LIMIT: Duration = Duration::from_secs(12);
const REAP_LIMIT: Duration = Duration::from_secs(1);

pub fn probe(path: &Path) -> Result<MediaInfo> {
    ensure!(path.metadata()?.is_file(), "media must be a regular file");
    let media = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)?;
    ensure!(media.metadata()?.is_file(), "media must be a regular file");

    // The worker's file-size limit bounds writes and the parent can wait before
    // reading, so neither side can deadlock on a full IPC pipe.
    // SAFETY: The name is NUL-terminated, and a successful fd is uniquely owned.
    let fd = unsafe { libc::memfd_create(c"rlc-info".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error()).context("create probe response buffer");
    }
    // SAFETY: memfd_create returned a fresh descriptor.
    let mut response = unsafe { File::from_raw_fd(fd) };

    let mut command = worker_command(&std::env::current_exe()?);
    let launcher = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::from(media))
        .stdout(Stdio::from(response.try_clone()?))
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("launch isolated probe worker via {launcher}"))?;
    let status = supervise(&mut child, WALL_LIMIT)?;
    ensure!(
        status.success(),
        "isolated probe via {launcher} failed ({status})"
    );
    response.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    response
        .take(MAX_RESPONSE as u64 + 1)
        .read_to_end(&mut bytes)?;
    decode(&bytes)
}

fn worker_command(executable: &Path) -> Command {
    if Path::new("/.flatpak-info").is_file() {
        // The portal forwards stdin/stdout and ties the child to the launcher.
        let mut command = Command::new("/usr/bin/flatpak-spawn");
        command
            .args([
                "--sandbox",
                "--no-network",
                "--watch-bus",
                "--clear-env",
                "--directory=/",
                "--",
            ])
            .arg(executable)
            .arg(WORKER);
        return command;
    }
    let mut command = Command::new("/usr/bin/bwrap");
    command.env_clear().args([
        "--unshare-user",
        "--unshare-net",
        "--unshare-pid",
        "--unshare-ipc",
        "--unshare-uts",
        "--die-with-parent",
        "--new-session",
        "--cap-drop",
        "ALL",
        "--chdir",
        "/",
    ]);
    for dir in ["/usr/lib", "/usr/lib64", "/lib", "/lib64"] {
        command.args(["--ro-bind-try", dir, dir]);
    }
    command.args(["--ro-bind-try", "/etc/ld.so.cache", "/etc/ld.so.cache"]);
    command.arg("--ro-bind").arg(executable).arg("/worker");
    // The packaged ELF and its private libraries already share this layout.
    if let Some(libs) = executable
        .parent()
        .map(|dir| dir.join("lib"))
        .filter(|dir| dir.is_dir())
    {
        command.arg("--ro-bind").arg(libs).args([
            "/runtime",
            "--setenv",
            "LD_LIBRARY_PATH",
            "/runtime",
        ]);
    }
    command.args(["--", "/worker", WORKER]);
    command
}

fn supervise(child: &mut Child, limit: Duration) -> Result<ExitStatus> {
    match wait_until(child, limit) {
        Ok(Some(status)) => return Ok(status),
        Ok(None) => {}
        Err(error) => {
            let _ = child.kill();
            let _ = wait_until(child, REAP_LIMIT);
            return Err(error).context("wait for isolated probe");
        }
    }
    // Both launch methods tie the sandbox worker to the launcher process.
    let _ = child.kill();
    ensure!(
        wait_until(child, REAP_LIMIT)?.is_some(),
        "isolated probe could not be reaped"
    );
    bail!("isolated probe exceeded wall-time limit");
}

fn wait_until(child: &mut Child, limit: Duration) -> io::Result<Option<ExitStatus>> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        thread::sleep(remaining.min(Duration::from_millis(10)));
    }
}

pub fn worker() -> Result<()> {
    // Close anything beyond the selected input and response descriptors,
    // including when someone invokes the internal entry point directly.
    // SAFETY: This entry point runs in its own process before it opens any files.
    if unsafe { libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) } != 0 {
        return Err(io::Error::last_os_error()).context("close inherited probe descriptors");
    }
    let stdin = io::stdin();
    let media = File::from(stdin.as_fd().try_clone_to_owned()?);
    ensure!(
        media.metadata()?.is_file(),
        "probe input must be a regular file"
    );
    // SAFETY: media owns this descriptor and F_GETFL has no third argument.
    let flags = unsafe { libc::fcntl(media.as_raw_fd(), libc::F_GETFL) };
    ensure!(
        flags >= 0 && flags & libc::O_ACCMODE == libc::O_RDONLY,
        "probe input must be read-only"
    );
    lock_down()?;
    let demuxer = FfmpegDemuxer::open_regular_file(media, || false)?;
    io::stdout().lock().write_all(&encode(demuxer.info())?)?;
    Ok(())
}

fn lock_down() -> Result<()> {
    for (resource, limit) in [
        (libc::RLIMIT_AS, 1024 * 1024 * 1024),
        (libc::RLIMIT_CPU, 8),
        (libc::RLIMIT_NOFILE, 8),
        (libc::RLIMIT_FSIZE, MAX_RESPONSE as libc::rlim_t),
        (libc::RLIMIT_CORE, 0),
    ] {
        let limits = libc::rlimit {
            rlim_cur: limit,
            rlim_max: limit,
        };
        // SAFETY: limits is initialized and remains valid for the syscall.
        if unsafe { libc::setrlimit(resource, &limits) } != 0 {
            return Err(io::Error::last_os_error()).context("set probe resource limit");
        }
    }

    // Linux x86-64 audit architecture, syscall numbers from libc. Only the
    // already-loaded parser and Rust runtime are allowed to run after this point.
    // Deny filesystem opens, sockets, process creation, and exec.
    let mut filter = vec![
        instruction(0x20, 0, 0, 4), // seccomp_data.arch
        instruction(0x15, 1, 0, 0xc000_003e),
        instruction(0x06, 0, 0, 0x8000_0000), // KILL_PROCESS
        instruction(0x20, 0, 0, 0),           // seccomp_data.nr
    ];
    for call in [
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_writev,
        libc::SYS_close,
        libc::SYS_lseek,
        libc::SYS_mmap,
        libc::SYS_mprotect,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_brk,
        libc::SYS_madvise,
        libc::SYS_rt_sigaction,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigreturn,
        libc::SYS_futex,
        libc::SYS_clock_gettime,
        libc::SYS_getpid,
        libc::SYS_gettid,
        libc::SYS_getrandom,
        libc::SYS_sigaltstack,
        libc::SYS_exit,
        libc::SYS_exit_group,
    ] {
        filter.push(instruction(0x15, 0, 1, call as u32));
        filter.push(instruction(0x06, 0, 0, 0x7fff_0000)); // ALLOW
    }
    filter.push(instruction(0x06, 0, 0, 0x0005_0000 | libc::EPERM as u32));
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: The program and its backing filter stay live until prctl returns.
    unsafe {
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
            || libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program) != 0
        {
            return Err(io::Error::last_os_error()).context("install probe seccomp filter");
        }
    }
    Ok(())
}

fn instruction(code: u16, jt: u8, jf: u8, k: u32) -> libc::sock_filter {
    libc::sock_filter { code, jt, jf, k }
}

fn encode(info: &MediaInfo) -> Result<Vec<u8>> {
    let mut response = Vec::new();
    writeln!(response, "{VERSION}")?;
    writeln!(response, "{}", token(&info.container)?)?;
    writeln!(response, "{}", info.duration_us.unwrap_or(-1))?;
    ensure!(info.streams.len() <= MAX_STREAMS, "too many probe streams");
    for stream in &info.streams {
        let kind = match stream.kind {
            StreamKind::Audio => "a",
            StreamKind::Video => "v",
            StreamKind::Subtitle => "s",
            StreamKind::Other => "o",
        };
        writeln!(
            response,
            "{}\t{}\t{}\t{}\t{}",
            stream.index,
            kind,
            token(&stream.codec)?,
            stream.time_base.numerator,
            stream.time_base.denominator,
        )?;
    }
    writeln!(response, "END")?;
    ensure!(response.len() <= MAX_RESPONSE, "probe response too large");
    Ok(response)
}

fn token(value: &str) -> Result<&str> {
    ensure!(
        !value.is_empty()
            && value.len() <= 128
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-,.".contains(&b)),
        "invalid probe identifier"
    );
    Ok(value)
}

fn decode(bytes: &[u8]) -> Result<MediaInfo> {
    ensure!(bytes.len() <= MAX_RESPONSE, "probe response too large");
    let text = std::str::from_utf8(bytes)?;
    let mut lines = text
        .strip_suffix("\nEND\n")
        .context("incomplete probe response")?
        .split('\n');
    ensure!(
        lines.next() == Some(VERSION),
        "unknown probe protocol version"
    );
    let container = token(lines.next().context("missing container identifier")?)?.to_owned();
    let duration = lines
        .next()
        .context("missing probe duration")?
        .parse::<i64>()?;
    ensure!(duration >= -1, "invalid probe duration");
    let mut streams = Vec::new();
    for line in lines {
        let fields: Vec<_> = line.splitn(6, '\t').collect();
        let [index, kind, codec, numerator, denominator] = fields[..] else {
            bail!("invalid probe stream record")
        };
        let index = index.parse::<usize>()?;
        ensure!(
            index == streams.len() && index < MAX_STREAMS,
            "invalid probe stream index"
        );
        let kind = match kind {
            "a" => StreamKind::Audio,
            "v" => StreamKind::Video,
            "s" => StreamKind::Subtitle,
            "o" => StreamKind::Other,
            _ => bail!("invalid probe stream kind"),
        };
        let numerator = numerator.parse::<i32>()?;
        let denominator = denominator.parse::<i32>()?;
        ensure!(numerator >= 0 && denominator > 0, "invalid probe time base");
        streams.push(StreamInfo {
            index,
            kind,
            codec: token(codec)?.to_owned(),
            time_base: TimeBase {
                numerator,
                denominator,
            },
            duration_us: None,
            start_us: None,
            language: None,
        });
    }
    Ok(MediaInfo {
        container,
        duration_us: (duration >= 0).then_some(duration),
        streams,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESPONSE: &str = "RLC-INFO-1\nmatroska,webm\n100000\n0\tv\tffv1\t1\t1000\nEND\n";

    #[test]
    fn response_round_trip_and_reject_invalid_records() {
        let info = decode(RESPONSE.as_bytes()).unwrap();
        assert_eq!(info.duration_us, Some(100_000));
        assert_eq!(info.streams[0].kind, StreamKind::Video);
        assert_eq!(encode(&info).unwrap(), RESPONSE.as_bytes());
        for (original, invalid) in [
            (VERSION, "RLC-INFO-2"),
            ("END\n", ""),
            ("END\n", "END\ntrailing\n"),
            ("0\tv\tffv1", "1\tv\tffv1"),
            ("0\tv\tffv1", "0\tv\t\x1b[31m"),
            ("\t1000\n", "\t0\n"),
        ] {
            assert!(decode(RESPONSE.replace(original, invalid).as_bytes()).is_err());
        }
        assert!(decode(&vec![b'x'; MAX_RESPONSE + 1]).is_err());
    }

    #[test]
    fn supervisor_reaps_timeout_and_reports_signal_exit() {
        let mut stalled = Command::new("/usr/bin/sleep").arg("30").spawn().unwrap();
        let error = supervise(&mut stalled, Duration::from_millis(20)).unwrap_err();
        assert!(error.to_string().contains("wall-time limit"));
        assert!(stalled.try_wait().unwrap().is_some());

        let mut dead = Command::new("/bin/sh")
            .args(["-c", "kill -KILL $$"])
            .spawn()
            .unwrap();
        assert!(!supervise(&mut dead, REAP_LIMIT).unwrap().success());
    }

    #[test]
    fn worker_filter_denies_file_open_and_socket_creation() {
        const TEST_CHILD: &str = "RLC_TEST_PROBE_FILTER_CHILD";
        if std::env::var_os(TEST_CHILD).is_some() {
            lock_down().unwrap();
            assert_eq!(
                File::open("/etc/passwd").unwrap_err().raw_os_error(),
                Some(libc::EPERM)
            );
            // SAFETY: socket accepts scalar arguments and no memory addresses.
            let result = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
            assert_eq!(result, -1);
            assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::EPERM));
            std::process::exit(0);
        }
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "isolated_info::tests::worker_filter_denies_file_open_and_socket_creation",
            ])
            .env(TEST_CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
    }
}
