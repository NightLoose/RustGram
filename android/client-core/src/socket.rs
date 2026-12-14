// SPDX-License-Identifier: GPL-2.0-or-later
//! One nonblocking stream per tgnet connection. Android's existing network
//! thread owns the handle and polls a borrowed descriptor with epoll.
use std::io;
use std::net::TcpStream;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};

const MAX_RECORD: usize = 2 * 1024 * 1024;

#[derive(Default)]
pub struct Tcp {
    stream: Option<TcpStream>,
    tail: Vec<u8>,
    offset: usize,
    count_bytes: bool,
}

fn errno(e: io::Error) -> i32 {
    e.raw_os_error().unwrap_or(libc::EIO)
}

fn send(fd: RawFd, data: &[u8]) -> Result<usize, i32> {
    loop {
        // SAFETY: data is valid for this synchronous call. SIGPIPE is disabled per send.
        let n = unsafe { libc::send(fd, data.as_ptr().cast(), data.len(), libc::MSG_NOSIGNAL) };
        if n > 0 {
            return Ok(n as usize);
        }
        if n == 0 {
            return Err(libc::EPIPE);
        }
        match errno(io::Error::last_os_error()) {
            libc::EINTR => continue,
            libc::EAGAIN => return Ok(0),
            code => return Err(code),
        }
    }
}

impl Tcp {
    fn fd(&self) -> Result<RawFd, i32> {
        self.stream
            .as_ref()
            .map(AsRawFd::as_raw_fd)
            .ok_or(libc::EBADF)
    }

    fn pending(&self) -> bool {
        self.offset < self.tail.len()
    }

    fn submit(&mut self, data: &[u8], report: bool) -> Result<usize, i32> {
        if self.pending() {
            return Err(libc::EBUSY);
        }
        if data.is_empty() || data.len() > MAX_RECORD {
            return Err(libc::EINVAL);
        }
        let written = send(self.fd()?, data)?;
        // The caller reuses a shared network buffer immediately. Keep precisely
        // the bytes not accepted by the kernel, including any split header.
        if written < data.len() {
            self.tail.extend_from_slice(&data[written..]);
            self.count_bytes = report;
        }
        Ok(written)
    }

    fn flush(&mut self) -> Result<usize, i32> {
        if !self.pending() {
            return Ok(0);
        }
        let n = send(self.fd()?, &self.tail[self.offset..])?;
        self.offset += n;
        if !self.pending() {
            self.offset = 0;
            self.tail.clear();
            if self.tail.capacity() > 64 * 1024 {
                self.tail = Vec::new();
            }
        }
        Ok(if self.count_bytes { n } else { 0 })
    }

    unsafe fn open(
        &mut self,
        address: *const libc::sockaddr,
        len: u32,
        large: bool,
    ) -> Result<i32, i32> {
        if address.is_null() || self.stream.is_some() {
            return Err(libc::EINVAL);
        }
        let family = match len as usize {
            n if n == size_of::<libc::sockaddr_in>() => libc::AF_INET,
            n if n == size_of::<libc::sockaddr_in6>() => libc::AF_INET6,
            _ => return Err(libc::EINVAL),
        };
        // SAFETY: caller supplies a sockaddr_in or sockaddr_in6 of the given size.
        if unsafe { address.cast::<libc::sa_family_t>().read_unaligned() } as i32 != family {
            return Err(libc::EAFNOSUPPORT);
        }
        let fd = unsafe {
            libc::socket(
                family,
                libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
                0,
            )
        };
        if fd < 0 {
            return Err(errno(io::Error::last_os_error()));
        }
        // SAFETY: fd is newly opened, with exactly one owner even on error.
        let stream = unsafe { TcpStream::from_raw_fd(fd) };
        let _ = stream.set_nodelay(true);
        if large {
            for opt in [libc::SO_SNDBUF, libc::SO_RCVBUF] {
                set_buffer(fd, opt, 4 * 1024 * 1024);
            }
        }
        if unsafe { libc::connect(fd, address, len as libc::socklen_t) } < 0 {
            let code = errno(io::Error::last_os_error());
            if code != libc::EINPROGRESS && code != libc::EINTR {
                return Err(code);
            }
        }
        self.stream = Some(stream);
        Ok(fd)
    }
}

fn set_buffer(fd: RawFd, option: i32, size: i32) {
    unsafe {
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            option,
            (&raw const size).cast(),
            size_of::<i32>() as libc::socklen_t,
        );
    }
}

fn result(x: Result<usize, i32>) -> i32 {
    x.map_or_else(|e| -e, |n| n as i32)
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_tcp_new() -> *mut Tcp {
    Box::into_raw(Box::default())
}

// All handle functions are called serially by the owner on its network thread.
// No callback crosses a Rust borrow. The borrowed fd expires at close/free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_tcp_free(tcp: *mut Tcp) {
    if !tcp.is_null() {
        drop(unsafe { Box::from_raw(tcp) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_tcp_close(tcp: &mut Tcp) {
    *tcp = Tcp::default();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_tcp_open(
    tcp: &mut Tcp,
    address: *const libc::sockaddr,
    len: u32,
    large: bool,
) -> i32 {
    unsafe { tcp.open(address, len, large) }.unwrap_or_else(|e| -e)
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_tcp_error(tcp: &Tcp) -> i32 {
    let Some(stream) = &tcp.stream else {
        return libc::EBADF;
    };
    match stream.take_error() {
        Ok(None) => 0,
        Ok(Some(e)) | Err(e) => errno(e),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_tcp_read(tcp: &Tcp, buffer: *mut u8, len: u32) -> i32 {
    if buffer.is_null() || len == 0 || len as usize > MAX_RECORD {
        return -libc::EINVAL;
    }
    let Ok(fd) = tcp.fd() else {
        return -libc::EBADF;
    };
    loop {
        // SAFETY: networkBuffer has writable space for len bytes (possibly uninitialised).
        let n = unsafe { libc::recv(fd, buffer.cast(), len as usize, 0) };
        if n >= 0 {
            return n as i32;
        }
        let code = errno(io::Error::last_os_error());
        if code != libc::EINTR {
            return -code;
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_tcp_submit(
    tcp: &mut Tcp,
    src: *const u8,
    len: u32,
    report: bool,
) -> i32 {
    if src.is_null() || len as usize > MAX_RECORD {
        return -libc::EINVAL;
    }
    let bytes = unsafe { std::slice::from_raw_parts(src, len as usize) };
    result(tcp.submit(bytes, report))
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_tcp_pending(tcp: &Tcp) -> bool {
    tcp.pending()
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_tcp_flush(tcp: &mut Tcp) -> i32 {
    result(tcp.flush())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    fn pair() -> (Tcp, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = libc::sockaddr_in {
            sin_family: libc::AF_INET as _,
            sin_port: listener.local_addr().unwrap().port().to_be(),
            sin_addr: libc::in_addr {
                s_addr: u32::from_ne_bytes([127, 0, 0, 1]),
            },
            sin_zero: [0; 8],
        };
        let mut tcp = Tcp::default();
        let fd = unsafe {
            tgc_tcp_open(
                &mut tcp,
                (&raw const address).cast(),
                size_of_val(&address) as u32,
                false,
            )
        };
        assert!(fd >= 0);
        assert_ne!(
            unsafe { libc::fcntl(fd, libc::F_GETFL) } & libc::O_NONBLOCK,
            0
        );
        let (peer, _) = listener.accept().unwrap();
        assert_eq!(tgc_tcp_error(&tcp), 0);
        (tcp, peer)
    }

    #[test]
    fn recv_would_block_then_data_and_end() {
        let (mut tcp, mut peer) = pair();
        let mut bytes = [0u8; 16];
        let read =
            |buf: &mut [u8]| unsafe { tgc_tcp_read(&tcp, buf.as_mut_ptr(), buf.len() as u32) };
        assert_eq!(read(&mut bytes), -libc::EAGAIN);
        peer.write_all(b"rust").unwrap();
        drop(peer);
        let until = Instant::now() + Duration::from_secs(4);
        let mut got = 0;
        loop {
            assert!(Instant::now() < until);
            match read(&mut bytes[got..]) {
                0 => break,
                n if n == -libc::EAGAIN => std::thread::yield_now(),
                n if n > 0 => got += n as usize,
                n => panic!("recv {n}"),
            }
        }
        assert_eq!(&bytes[..got], b"rust");
        tgc_tcp_close(&mut tcp);
        assert_eq!(tgc_tcp_error(&tcp), libc::EBADF);
    }

    #[test]
    fn partial_writes_preserve_exact_wire_bytes() {
        let (mut tcp, mut peer) = pair();
        set_buffer(tcp.fd().unwrap(), libc::SO_SNDBUF, 4096);
        let data: Vec<_> = (0..MAX_RECORD).map(|i| (i % 251) as u8).collect();
        let mut count = tcp.submit(&data, true).unwrap();
        assert!(tcp.pending());
        assert_eq!(tcp.submit(b"later", true), Err(libc::EBUSY));
        peer.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
        let reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            peer.read_to_end(&mut bytes).unwrap();
            bytes
        });
        let until = Instant::now() + Duration::from_secs(10);
        while tcp.pending() {
            assert!(Instant::now() < until);
            count += tcp.flush().unwrap();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(count, data.len());
        tgc_tcp_close(&mut tcp);
        assert_eq!(reader.join().unwrap(), data);
    }

    #[test]
    fn close_discards_old_tail() {
        let (mut tcp, _peer) = pair();
        set_buffer(tcp.fd().unwrap(), libc::SO_SNDBUF, 4096);
        tcp.submit(&vec![42; MAX_RECORD], false).unwrap();
        assert!(tcp.pending());
        tgc_tcp_close(&mut tcp);
        assert!(!tcp.pending());
        assert_eq!(tcp.flush(), Ok(0));
        assert_eq!(tcp.submit(b"before connect", true), Err(libc::EBADF));
    }
}
