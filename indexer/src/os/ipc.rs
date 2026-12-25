//! Cross-platform daemon IPC:
//! - Unix: Unix domain socket (`<data_dir>/findex-index.sock`) + `SIGTERM` stop
//! - Windows: Named Pipe (`\\.\pipe\findex-index-<fnv1a64>`) + JSON `{"op":"stop"}` graceful stop

#[cfg(unix)]
pub use unix_ipc::{IpcListener, IpcStream, connect, stop, waiting};
#[cfg(windows)]
pub use win_ipc::{IpcListener, IpcStream, connect, stop, waiting};

#[cfg(unix)]
mod unix_ipc {
    use std::io;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::os::unix::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    pub type IpcStream = UnixStream;

    pub struct IpcListener {
        inner: UnixListener,
    }

    fn sock_path(dir: &Path) -> PathBuf {
        dir.join("findex-index.sock")
    }

    impl IpcListener {
        pub fn bind(dir: &Path) -> io::Result<Self> {
            let sock = sock_path(dir);
            let _ = std::fs::remove_file(&sock);
            Ok(Self { inner: UnixListener::bind(&sock)? })
        }

        pub fn accept(&self) -> io::Result<IpcStream> {
            self.inner.accept().map(|(s, _)| s)
        }
    }

    pub fn waiting(conn: &IpcStream) -> bool {
        let mut b = 0u8;
        let n = unsafe {
            libc::recv(
                std::os::fd::AsRawFd::as_raw_fd(conn),
                (&raw mut b).cast(),
                1,
                libc::MSG_PEEK | libc::MSG_DONTWAIT,
            )
        };
        n < 0 && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock
    }

    pub fn connect(dir: &Path) -> io::Result<IpcStream> {
        let sock = sock_path(dir);
        match UnixStream::connect(&sock) {
            Ok(s) => return Ok(s),
            Err(e) if e.kind() == io::ErrorKind::InvalidInput => {
                return Err(io::Error::new(e.kind(), format!("{}: {e}", sock.display())));
            }
            Err(_) => {}
        }
        let log = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("daemon.log"))?;
        let mut cmd = std::process::Command::new(std::env::current_exe()?);
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        cmd.env("MallocSpaceEfficient", "1");
        cmd.env("FINDEX_INDEX_DIR", dir);
        cmd.arg("serve")
            .stdin(std::process::Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?;
        for _ in 0..1500 {
            std::thread::sleep(Duration::from_millis(2));
            if let Ok(s) = UnixStream::connect(&sock) {
                return Ok(s);
            }
        }
        UnixStream::connect(&sock)
    }

    pub fn stop(dir: &Path) -> Result<(), String> {
        let path = dir.join("socket.lock");
        let Ok(lock) = std::fs::File::open(&path) else { return Ok(()) };
        let mut killed = None;
        for _ in 0..300 {
            if crate::os::try_lock(&lock) {
                return Ok(());
            }
            if killed.is_none() {
                killed = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .filter(|&p| p > 1);
                if let Some(pid) = killed {
                    unsafe { libc::kill(pid, libc::SIGTERM) };
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(match killed {
            Some(pid) => format!("daemon {pid} did not exit"),
            None => "a daemon is running but did not record its pid; stop it by hand".into(),
        })
    }
}

#[cfg(windows)]
mod win_ipc {
    use std::io::{self, Read, Write};
    use std::net::Shutdown;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_GENERIC_READ, FILE_GENERIC_WRITE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        PeekNamedPipe,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const PIPE_BUF: u32 = 64 * 1024;

    pub struct IpcStream {
        handle: Arc<OwnedHandle>,
    }

    impl IpcStream {
        pub fn try_clone(&self) -> io::Result<Self> {
            Ok(Self { handle: Arc::clone(&self.handle) })
        }

        pub fn shutdown(&self, _how: Shutdown) -> io::Result<()> {
            Ok(())
        }
    }

    impl Read for &IpcStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut read = 0u32;
            let ok = unsafe {
                ReadFile(
                    self.handle.as_raw_handle() as HANDLE,
                    buf.as_mut_ptr(),
                    buf.len().min(u32::MAX as usize) as u32,
                    &mut read,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() == Some(109) {
                    return Ok(0);
                }
                return Err(err);
            }
            Ok(read as usize)
        }
    }

    impl Read for IpcStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            (&*self).read(buf)
        }
    }

    impl Write for &IpcStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let mut written = 0u32;
            let ok = unsafe {
                WriteFile(
                    self.handle.as_raw_handle() as HANDLE,
                    buf.as_ptr(),
                    buf.len().min(u32::MAX as usize) as u32,
                    &mut written,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(written as usize)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Write for IpcStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            (&*self).write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    pub struct IpcListener {
        pipe: Vec<u16>,
    }

    impl IpcListener {
        pub fn bind(dir: &Path) -> io::Result<Self> {
            let name = crate::os::pipe_name(dir);
            Ok(Self { pipe: crate::os::windows::to_wide_nul(&name) })
        }

        pub fn accept(&self) -> io::Result<IpcStream> {
            let h = unsafe {
                CreateNamedPipeW(
                    self.pipe.as_ptr(),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    PIPE_UNLIMITED_INSTANCES,
                    PIPE_BUF,
                    PIPE_BUF,
                    0,
                    std::ptr::null(),
                )
            };
            if h == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            let ok = unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) };
            if ok == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32) {
                    unsafe { windows_sys::Win32::Foundation::CloseHandle(h) };
                    return Err(err);
                }
            }
            let owned = unsafe { OwnedHandle::from_raw_handle(h as _) };
            Ok(IpcStream { handle: Arc::new(owned) })
        }
    }

    pub fn waiting(conn: &IpcStream) -> bool {
        let mut avail = 0u32;
        let ok = unsafe {
            PeekNamedPipe(
                conn.handle.as_raw_handle() as HANDLE,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut avail,
                std::ptr::null_mut(),
            )
        };
        ok != 0 && avail == 0
    }

    fn connect_existing(pipe_name: &str) -> io::Result<IpcStream> {
        let wide = crate::os::windows::to_wide_nul(pipe_name);
        let h = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_GENERIC_READ | FILE_GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let owned = unsafe { OwnedHandle::from_raw_handle(h as _) };
        Ok(IpcStream { handle: Arc::new(owned) })
    }

    pub fn connect(dir: &Path) -> io::Result<IpcStream> {
        let name = crate::os::pipe_name(dir);
        if let Ok(s) = connect_existing(&name) {
            return Ok(s);
        }
        std::fs::create_dir_all(dir).ok();
        let log = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("daemon.log"))?;
        std::process::Command::new(std::env::current_exe()?)
            .arg("serve")
            .env("FINDEX_INDEX_DIR", dir)
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .stdin(std::process::Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?;
        for _ in 0..500 {
            std::thread::sleep(Duration::from_millis(10));
            if let Ok(s) = connect_existing(&name) {
                return Ok(s);
            }
        }
        connect_existing(&name)
    }

    pub fn stop(dir: &Path) -> Result<(), String> {
        let name = crate::os::pipe_name(dir);
        if let Ok(mut s) = connect_existing(&name) {
            let _ = s.write_all(b"{\"op\":\"stop\"}\n");
            let _ = s.flush();
        }
        let lock_path = dir.join("socket.lock");
        let Ok(lock) = std::fs::File::open(&lock_path) else { return Ok(()) };
        for _ in 0..100 {
            if crate::os::try_lock(&lock) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err("findex-index daemon did not exit in time".into())
    }
}
