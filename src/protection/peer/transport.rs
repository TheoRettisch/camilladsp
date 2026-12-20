//! Test framing only. One inherited packet socket, no listener.
use super::*;
use carmilla_ipc::{Object, Publisher, Reader};
use nix::libc;
use std::io::{self, Write};
use std::mem::{size_of, zeroed};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};

pub(super) struct Socket(File);

impl Socket {
    pub fn inherited() -> Res<Self> {
        let fd = std::env::var("CARMILLA_TEST_FD")?.parse::<RawFd>()?;
        let option = |name| {
            let mut value = 0i32;
            let mut len = size_of::<i32>() as libc::socklen_t;
            // SAFETY: value and len are live writable integers. Both requested
            // socket options return a single int.
            let result = unsafe {
                libc::getsockopt(
                    fd,
                    libc::SOL_SOCKET,
                    name,
                    (&mut value as *mut i32).cast(),
                    &mut len,
                )
            };
            (result == 0).then_some(value)
        };
        if fd < 3
            || option(libc::SO_DOMAIN) != Some(libc::AF_UNIX)
            || option(libc::SO_TYPE) != Some(libc::SOCK_SEQPACKET)
        {
            return Err("expected private seqpacket".into());
        }
        // SAFETY: the launcher transfers this validated endpoint once.
        Ok(Self(unsafe { <File as FromRawFd>::from_raw_fd(fd) }))
    }

    pub fn recv(&self) -> Res<(Request, Vec<File>)> {
        let mut data = [0u8; 4096];
        let mut control = [0u64; 32];
        let mut iov = libc::iovec {
            iov_base: data.as_mut_ptr().cast(),
            iov_len: data.len(),
        };
        // SAFETY: all-zero msghdr has no buffers. Both supplied buffers and
        // the iovec remain live, aligned and exclusively borrowed until return.
        let mut msg: libc::msghdr = unsafe { zeroed() };
        msg.msg_iov = &mut iov;
        msg.msg_iovlen = 1;
        msg.msg_control = control.as_mut_ptr().cast();
        msg.msg_controllen = size_of_val(&control);
        // SAFETY: recvmsg initializes the headers, bounds and received fds.
        let n = unsafe { libc::recvmsg(self.0.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC) };
        if n <= 0 {
            return Err("control lost".into());
        }
        let mut files = Vec::new();
        // SAFETY: only traverse kernel-returned headers in control. SCM_RIGHTS
        // consists of aligned, fresh descriptor numbers, each transferred once.
        unsafe {
            let mut h = libc::CMSG_FIRSTHDR(&msg);
            while !h.is_null() {
                if (*h).cmsg_level != libc::SOL_SOCKET || (*h).cmsg_type != libc::SCM_RIGHTS {
                    return Err("unexpected ancillary data".into());
                }
                let count = ((*h).cmsg_len - libc::CMSG_LEN(0) as usize) / size_of::<RawFd>();
                for i in 0..count {
                    files.push(File::from_raw_fd(
                        *libc::CMSG_DATA(h).cast::<RawFd>().add(i),
                    ));
                }
                h = libc::CMSG_NXTHDR(&msg, h);
            }
        }
        if msg.msg_flags & (libc::MSG_TRUNC | libc::MSG_CTRUNC) != 0 {
            return Err("truncated packet".into());
        }
        Ok((serde_json::from_slice(&data[..n as usize])?, files))
    }

    pub fn reply(&self, seq: u64, status: &str, facts: Value, files: &[&File]) -> Res<()> {
        let mut bytes =
            serde_json::to_vec(&json!({"v":1,"seq":seq,"status":status,"facts":facts}))?;
        if bytes.len() > 4096 || files.len() > 10 {
            return Err("oversized reply".into());
        }
        let mut iov = libc::iovec {
            iov_base: bytes.as_mut_ptr().cast(),
            iov_len: bytes.len(),
        };
        let mut control = [0u64; 16];
        // SAFETY: msghdr starts empty. The aligned control array has room for
        // one header and ten fds. sendmsg borrows them only for this call.
        unsafe {
            let mut msg: libc::msghdr = zeroed();
            msg.msg_iov = &mut iov;
            msg.msg_iovlen = 1;
            if !files.is_empty() {
                let n = (size_of::<RawFd>() * files.len()) as u32;
                msg.msg_control = control.as_mut_ptr().cast();
                msg.msg_controllen = libc::CMSG_SPACE(n) as usize;
                let h = libc::CMSG_FIRSTHDR(&msg);
                (*h).cmsg_level = libc::SOL_SOCKET;
                (*h).cmsg_type = libc::SCM_RIGHTS;
                (*h).cmsg_len = libc::CMSG_LEN(n) as usize;
                for (i, f) in files.iter().enumerate() {
                    *libc::CMSG_DATA(h).cast::<RawFd>().add(i) = f.as_raw_fd();
                }
            }
            if libc::sendmsg(self.0.as_raw_fd(), &msg, libc::MSG_NOSIGNAL) != bytes.len() as isize {
                return Err(io::Error::last_os_error().into());
            }
        }
        Ok(())
    }
}

pub(super) fn edge(file: &File) -> Res<u64> {
    let info = std::fs::read_to_string(format!("/proc/self/fdinfo/{}", file.as_raw_fd()))?;
    let field = |key: &str| {
        info.lines()
            .find_map(|s| s.strip_prefix(key))
            .map(str::trim)
            .ok_or("missing eventfd field")
    };
    let flags = i32::from_str_radix(field("flags:")?, 8)?;
    if flags & libc::O_NONBLOCK == 0
        || field("eventfd-count:")? != "0"
        || field("eventfd-semaphore:")? != "0"
    {
        return Err("expected fresh nonblocking eventfd".into());
    }
    Ok(field("eventfd-id:")?.parse()?)
}

pub(super) struct Page<const K: usize> {
    publisher: Publisher<K>,
    reader: Reader<K>,
    pub words: [u64; K],
    pub wake: Option<File>,
}

impl<const K: usize> Page<K> {
    pub fn new(magic: u64, scope: &Scope) -> Res<Self> {
        let publisher = Publisher::new()?;
        let file = publisher.reader();
        let reader = Reader::open(file, Object::of(file)?, magic)?;
        let mut words = [0; K];
        words[1..5].copy_from_slice(&[magic, scope.binding, scope.dsp, scope.pipeline]);
        Ok(Self {
            publisher,
            reader,
            words,
            wake: None,
        })
    }
    pub fn file(&self) -> &File {
        self.publisher.reader()
    }
    pub fn registration(&self) -> Res<Value> {
        let id = Object::of(self.file())?;
        Ok(
            json!({"magic":std::str::from_utf8(&self.words[1].to_le_bytes())?,
            "device":id.device.to_string(),"inode":id.inode.to_string()}),
        )
    }
    pub fn intact(&self) -> bool {
        self.reader.copy() == Ok(self.words)
    }
    pub fn publish(&mut self, fields: &[u64]) -> bool {
        self.words[5..].copy_from_slice(fields);
        let Some(stamp) = self.publisher.publish(&self.words) else {
            return false;
        };
        self.words[0] = stamp;
        if let Some(fd) = &mut self.wake
            && !SUPPRESS.get()
        {
            return matches!(fd.write(&1u64.to_ne_bytes()), Ok(8));
        }
        true
    }
}
