//! SocketCAN loopback integration test.
//!
//! Requires a SocketCAN interface. The test tries to create `vcan0` (needs
//! root); when that is not possible it skips with a message so the suite
//! still passes on machines without CAN tooling.

use faraday_core::link::socketcan::SocketCanLink;
use faraday_core::link::LinkLayer;
use faraday_core::{CanFrame, CanId};

fn ensure_vcan(interface: &str) -> bool {
    let check = Command::new("ip")
        .args(["link", "show", interface])
        .output();
    if matches!(&check, Ok(out) if out.status.success()) {
        return true;
    }
    matches!(
        Command::new("ip")
            .args(["link", "add", "dev", interface, "type", "vcan"])
            .output(),
        Ok(out) if out.status.success()
    )
}

use std::process::Command;

#[tokio::test]
async fn socketcan_loopback_delivers_frames_between_sockets() {
    let interface = "vcan0";
    if !ensure_vcan(interface) {
        eprintln!(
            "skipping SocketCAN loopback test: '{}' unavailable (no root / no kernel vcan module)",
            interface
        );
        return;
    }

    let mut sender = SocketCanLink::with_interface(interface).expect("sender socket");
    let mut receiver = SocketCanLink::with_interface(interface).expect("receiver socket");
    sender.connect().await.expect("sender connect");
    receiver.connect().await.expect("receiver connect");

    let frame = CanFrame::new(
        CanId::new(0x7E0),
        vec![0x02, 0x10, 0x03, 0x55, 0x55, 0x55, 0x55, 0x55],
    );
    sender.send_frame(&frame).await.expect("send");

    let received = receiver.receive_frame().await.expect("receive");
    assert_eq!(received.id, frame.id);
    assert_eq!(received.data, frame.data);

    sender.disconnect().await.unwrap();
    receiver.disconnect().await.unwrap();
}

#[tokio::test]
async fn missing_interface_fails_with_actionable_error() {
    let mut link = SocketCanLink::with_interface("faraday-nonexistent-can").unwrap();
    let err = link.connect().await.expect_err("must fail");
    let message = err.to_string();
    assert!(
        message.contains("does not exist"),
        "error should name the missing interface: {message}"
    );
    assert!(
        message.contains("ip link add"),
        "error should suggest the fix: {message}"
    );
}
