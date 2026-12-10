/*!
Linux SocketCAN adapter implementation.

Speaks CAN natively through the kernel's SocketCAN subsystem (`AF_CAN` raw
sockets), which is useful for development against `vcan` loopback interfaces
and for gateways that expose a CAN interface directly. Requires no external
crates: the socket is driven through `libc`.

Linux only; on other platforms every method returns an unsupported error.
*/

use crate::{CanBus, CanFrame, CanId, Error, Result};
use async_trait::async_trait;
use std::time::{Duration, Instant};
use tracing::debug;

const CAN_FRAME_SIZE: usize = 16;
const SOL_CAN_RAW: i32 = 1;
const CAN_RAW_RECV_OWN_MSGS: i32 = 4;
const AF_CAN: i32 = 29;
const SOCK_RAW: i32 = 3;
const SOL_SOCKET: i32 = 1;
const SO_RCVTIMEO: i32 = 20;

/// Linux SocketCAN adapter bound to one interface (e.g. `can0`, `vcan0`).
pub struct SocketCanLink {
    interface: String,
    fd: Option<i32>,
    connected: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawCanFrame {
    can_id: u32,
    len: u8,
    _pad: [u8; 3],
    data: [u8; 8],
}

impl SocketCanLink {
    /// Creates an unbound `SocketCanLink` for the given interface name.
    pub fn with_interface(interface: &str) -> Result<Self> {
        if !std::path::Path::new("/proc/net/dev").exists() {
            return Err(Error::unsupported("SocketCAN is only available on Linux"));
        }
        Ok(Self {
            interface: interface.to_string(),
            fd: None,
            connected: false,
        })
    }

    fn open_socket(&mut self) -> Result<()> {
        let c_interface = std::ffi::CString::new(self.interface.clone()).map_err(|_| {
            Error::unsupported(format!("invalid CAN interface name '{}'", self.interface))
        })?;
        let if_index = unsafe { libc::if_nametoindex(c_interface.as_ptr()) };
        if if_index == 0 {
            return Err(Error::unsupported(format!(
                "CAN interface '{}' does not exist; create it with `ip link add dev {} type vcan` (requires root) or use an existing SocketCAN interface",
                self.interface, self.interface
            )));
        }

        let fd = unsafe { libc::socket(AF_CAN, SOCK_RAW | libc::SOCK_NONBLOCK, libc::CAN_RAW) };
        if fd < 0 {
            return Err(Error::unsupported(format!(
                "failed to open a raw CAN socket ({})",
                std::io::Error::last_os_error()
            )));
        }

        let addr = libc::sockaddr_can {
            can_family: AF_CAN as u16,
            can_ifindex: if_index as i32,
            can_addr: unsafe { std::mem::zeroed() },
        };

        let bind_result = unsafe {
            libc::bind(
                fd,
                &addr as *const libc::sockaddr_can as *const libc::sockaddr,
                std::mem::size_of::<libc::sockaddr_can>() as u32,
            )
        };
        if bind_result < 0 {
            unsafe { libc::close(fd) };
            return Err(Error::unsupported(format!(
                "failed to bind to '{}': {}",
                self.interface,
                std::io::Error::last_os_error()
            )));
        }

        // Never receive our own transmissions back on the same socket.
        let own_msgs: i32 = 0;
        unsafe {
            libc::setsockopt(
                fd,
                SOL_CAN_RAW,
                CAN_RAW_RECV_OWN_MSGS,
                &own_msgs as *const i32 as *const libc::c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }

        self.fd = Some(fd);
        Ok(())
    }

    fn fd(&self) -> Result<i32> {
        self.fd
            .ok_or_else(|| Error::link("SocketCAN socket is not open"))
    }
}

#[async_trait]
impl super::LinkLayer for SocketCanLink {
    async fn connect(&mut self) -> Result<()> {
        self.open_socket()?;

        let timeout = libc::timeval {
            tv_sec: 0,
            tv_usec: 100_000,
        };
        unsafe {
            libc::setsockopt(
                self.fd.unwrap(),
                SOL_SOCKET,
                SO_RCVTIMEO,
                &timeout as *const libc::timeval as *const libc::c_void,
                std::mem::size_of::<libc::timeval>() as u32,
            );
        }

        self.connected = true;
        debug!("SocketCAN connected to {}", self.interface);
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<()> {
        if let Some(fd) = self.fd.take() {
            unsafe { libc::close(fd) };
        }
        self.connected = false;
        debug!("SocketCAN disconnected from {}", self.interface);
        Ok(())
    }

    async fn send_frame(&mut self, frame: &CanFrame) -> Result<()> {
        let fd = self.fd()?;
        if frame.data.len() > 8 {
            return Err(Error::invalid_frame("CAN frame payload exceeds 8 bytes"));
        }

        let raw = RawCanFrame {
            can_id: frame.id.id(),
            len: frame.data.len() as u8,
            _pad: [0; 3],
            data: {
                let mut data = [0u8; 8];
                data[..frame.data.len()].copy_from_slice(&frame.data);
                data
            },
        };

        let written = unsafe {
            libc::write(
                fd,
                &raw as *const RawCanFrame as *const libc::c_void,
                CAN_FRAME_SIZE,
            )
        };
        if written < 0 {
            return Err(Error::link(format!(
                "SocketCAN write failed: {}",
                std::io::Error::last_os_error()
            )));
        }
        Ok(())
    }

    async fn receive_frame(&mut self) -> Result<CanFrame> {
        let fd = self.fd()?;
        let deadline = Instant::now() + Duration::from_secs(1);

        loop {
            let mut raw = RawCanFrame {
                can_id: 0,
                len: 0,
                _pad: [0; 3],
                data: [0; 8],
            };
            let read = unsafe {
                libc::read(
                    fd,
                    &mut raw as *mut RawCanFrame as *mut libc::c_void,
                    CAN_FRAME_SIZE,
                )
            };

            if read as usize == CAN_FRAME_SIZE {
                let len = raw.len.min(8) as usize;
                return Ok(CanFrame::new(
                    CanId::new(raw.can_id),
                    raw.data[..len].to_vec(),
                ));
            }

            let err = std::io::Error::last_os_error();
            if err.kind() != std::io::ErrorKind::WouldBlock
                && err.kind() != std::io::ErrorKind::TimedOut
            {
                return Err(Error::link(format!("SocketCAN read failed: {}", err)));
            }

            if Instant::now() >= deadline {
                return Err(Error::Timeout);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn set_can_bus(&mut self, bus: CanBus) -> Result<()> {
        // Each SocketCAN interface is bound to exactly one bus speed, selected
        // when the interface is configured (`ip link set can0 type can bitrate ...`).
        let _ = bus;
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected
    }
}

impl Drop for SocketCanLink {
    fn drop(&mut self) {
        if let Some(fd) = self.fd.take() {
            unsafe { libc::close(fd) };
        }
    }
}
