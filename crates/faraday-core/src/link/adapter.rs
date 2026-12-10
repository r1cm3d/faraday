/*!
Adapter detection and dispatch for STN and ELM327 command sets.

`open_adapter` opens a serial port, asks the adapter to identify itself,
and returns the concrete driver that owns the port. STN-based adapters
(vLinker FS, OBDLink) get the full command set including MS-CAN switching;
plain ELM327 adapters are served by the generic ELM327 link with HS-CAN
only and an actionable error when MS-CAN is requested.
*/

use super::elm327::Elm327;
use super::vlinker::VLinkerFs;
use super::LinkLayer;
use crate::{CanBus, CanFrame, Result};
use async_trait::async_trait;
use tracing::info;

/// Which command set an adapter speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterKind {
    /// STN1170/STN2120 family (vLinker FS, OBDLink): full command set, MS-CAN switching.
    Stn,
    /// Original ELM327 command set: HS-CAN only.
    Elm327,
}

/// Identity information returned by adapter probing.
#[derive(Debug, Clone)]
pub struct AdapterInfo {
    /// The detected command set.
    pub kind: AdapterKind,
    /// The raw identification string the adapter reported.
    pub identity: String,
}

impl AdapterInfo {
    /// Human-readable capability summary used in logs and errors.
    pub fn capabilities(&self) -> &'static str {
        match self.kind {
            AdapterKind::Stn => "STN command set: HS-CAN + MS-CAN switching",
            AdapterKind::Elm327 => "ELM327 command set: HS-CAN only",
        }
    }
}

/// Classifies an adapter from its `STI` and `ATI` responses.
///
/// STN-based adapters identify through `STI` (vLinker, OBDLink, "STN..." chips).
/// Plain ELM327 adapters answer `?` to `STI` and identify through `ATI`.
/// Anything else produces an actionable error naming what was seen.
pub fn classify_identity(sti: &str, ati: &str) -> Result<AdapterInfo> {
    for (source, response) in [("STI", sti), ("ATI", ati)] {
        let upper = response.to_uppercase();
        if upper.contains("STN") || upper.contains("VLINKER") || upper.contains("OBDLINK") {
            return Ok(AdapterInfo {
                kind: AdapterKind::Stn,
                identity: response.trim().to_string(),
            });
        }
        let _ = source;
    }

    let ati_upper = ati.to_uppercase();
    if ati_upper.contains("ELM327")
        || sti
            .trim()
            .eq_ignore_ascii_case("OBDII to RS232 Interpreter")
    {
        return Ok(AdapterInfo {
            kind: AdapterKind::Elm327,
            identity: if ati.trim().is_empty() {
                sti.trim().to_string()
            } else {
                ati.trim().to_string()
            },
        });
    }

    Err(crate::Error::unsupported(format!(
        "unrecognized adapter identity (STI: {:?}, ATI: {:?}); faraday supports STN-based adapters (vLinker FS, OBDLink) and ELM327-compatible adapters",
        sti.trim(),
        ati.trim()
    )))
}

/// A connected adapter of the detected kind.
pub enum AdapterLink {
    /// STN-based adapter (vLinker FS, OBDLink, ...).
    Stn(VLinkerFs),
    /// Generic ELM327-compatible adapter.
    Elm327(Elm327),
}

impl AdapterLink {
    /// Returns the detected adapter kind.
    pub fn kind(&self) -> AdapterKind {
        match self {
            AdapterLink::Stn(_) => AdapterKind::Stn,
            AdapterLink::Elm327(_) => AdapterKind::Elm327,
        }
    }
}

#[async_trait]
impl LinkLayer for AdapterLink {
    async fn connect(&mut self) -> Result<()> {
        match self {
            AdapterLink::Stn(link) => link.connect().await,
            AdapterLink::Elm327(link) => link.connect().await,
        }
    }

    async fn disconnect(&mut self) -> Result<()> {
        match self {
            AdapterLink::Stn(link) => link.disconnect().await,
            AdapterLink::Elm327(link) => link.disconnect().await,
        }
    }

    async fn send_frame(&mut self, frame: &CanFrame) -> Result<()> {
        match self {
            AdapterLink::Stn(link) => link.send_frame(frame).await,
            AdapterLink::Elm327(link) => link.send_frame(frame).await,
        }
    }

    async fn receive_frame(&mut self) -> Result<CanFrame> {
        match self {
            AdapterLink::Stn(link) => link.receive_frame().await,
            AdapterLink::Elm327(link) => link.receive_frame().await,
        }
    }

    async fn set_can_bus(&mut self, bus: CanBus) -> Result<()> {
        match self {
            AdapterLink::Stn(link) => link.set_can_bus(bus).await,
            AdapterLink::Elm327(link) => link.set_can_bus(bus).await,
        }
    }

    fn is_connected(&self) -> bool {
        match self {
            AdapterLink::Stn(link) => link.is_connected(),
            AdapterLink::Elm327(link) => link.is_connected(),
        }
    }
}

/// Opens the adapter at `path`, detects its command set, runs the matching
/// initialization, and returns the ready link.
///
/// STN adapters (vLinker FS, OBDLink) are detected via their `STI` identity and
/// get MS-CAN switching; plain ELM327 adapters fall back to the generic ELM327
/// link with HS-CAN only. Unrecognized identities fail with an actionable error
/// instead of a timeout.
pub async fn open_adapter(path: &str) -> Result<AdapterLink> {
    let mut candidate = VLinkerFs::with_port_name(path)?;
    let info = match candidate.probe().await {
        Ok(info) => info,
        Err(e) => {
            return Err(crate::Error::unsupported(format!(
                "adapter at {} did not respond to identification commands: {}",
                path, e
            )))
        }
    };

    match info.kind {
        AdapterKind::Stn => {
            candidate.connect().await?;
            info!(
                "Detected STN adapter: {} ({})",
                info.identity,
                info.capabilities()
            );
            Ok(AdapterLink::Stn(candidate))
        }
        AdapterKind::Elm327 => {
            drop(candidate);
            let mut elm = Elm327::with_port_name(path)?;
            elm.connect().await?;
            info!(
                "Detected ELM327 adapter: {} ({})",
                info.identity,
                info.capabilities()
            );
            Ok(AdapterLink::Elm327(elm))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_stn_identities() {
        for identity in ["vLinker FS v1.2", "STN1170 v4.2.4", "OBDLink EX", "STN2120"] {
            let info = classify_identity(identity, "ELM327 v1.5").unwrap();
            assert_eq!(info.kind, AdapterKind::Stn, "identity: {identity}");
        }
    }

    #[test]
    fn classifies_elm327_identity() {
        let info = classify_identity("?", "ELM327 v1.5").unwrap();
        assert_eq!(info.kind, AdapterKind::Elm327);
        assert_eq!(info.identity, "ELM327 v1.5");
    }

    #[test]
    fn classifies_generic_elm_response() {
        let info = classify_identity("OBDII to RS232 Interpreter", "").unwrap();
        assert_eq!(info.kind, AdapterKind::Elm327);
    }

    #[test]
    fn rejects_unrecognized_identity_with_actionable_error() {
        let err = classify_identity("WeirdAdapter 9000", "WeirdAdapter 9000").unwrap_err();
        let message = err.to_string();
        assert!(
            message.contains("unrecognized adapter identity"),
            "{message}"
        );
        assert!(
            message.contains("STN"),
            "error must name supported kinds: {message}"
        );
        assert!(
            message.contains("ELM327"),
            "error must name supported kinds: {message}"
        );
    }
}
