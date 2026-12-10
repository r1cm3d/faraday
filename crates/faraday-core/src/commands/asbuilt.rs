/*!
As-built configuration read commands.

Reads raw block data from vehicle modules via UDS ReadDataByIdentifier,
with automatic CAN bus switching (HS-CAN vs MS-CAN) per module.
*/

use super::CommandExecutor;
use crate::{
    protocol::uds::{DataIdentifier, DiagnosticSession, Uds},
    transport::IsoTpTransport,
    Module, Result,
};
use tracing::info;

impl<T: IsoTpTransport> CommandExecutor<T> {
    /// Read a raw as-built configuration block from a module via UDS DID.
    ///
    /// Switches the CAN bus to the correct speed for the module, enters
    /// extended diagnostic session, then reads the given DID.
    pub async fn read_asbuilt_block(&mut self, module: Module, did: u16) -> Result<Vec<u8>> {
        info!("Reading as-built block DID {:04X} from {:?}", did, module);

        self.ensure_session(module, DiagnosticSession::Extended)
            .await?;

        let data = {
            let mut uds = Uds::new(&mut self.transport);
            uds.read_data_by_identifier(
                module.request_id(),
                module.response_id(),
                DataIdentifier(did),
            )
            .await?
        };
        self.sessions_mut().touch();
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CanBus, CanId};
    use async_trait::async_trait;
    use std::sync::{Arc, Mutex};

    struct MockTransport {
        bus_calls: Arc<Mutex<Vec<CanBus>>>,
        block_data: Vec<u8>,
        last_request: Vec<u8>,
    }

    impl MockTransport {
        fn new(block_data: Vec<u8>) -> Self {
            Self {
                bus_calls: Arc::new(Mutex::new(Vec::new())),
                block_data,
                last_request: Vec::new(),
            }
        }
    }

    #[async_trait]
    impl IsoTpTransport for MockTransport {
        async fn send(&mut self, _req: CanId, _resp: CanId, data: &[u8]) -> Result<()> {
            self.last_request = data.to_vec();
            Ok(())
        }

        async fn receive(&mut self, _req: CanId, _resp: CanId) -> Result<Vec<u8>> {
            let request = &self.last_request;
            match request.first().copied() {
                Some(0x10) => Ok(vec![0x50, request[1], 0x00, 0x19, 0x01, 0xF4]),
                Some(0x22) => {
                    let mut resp = vec![0x62, request[1], request[2]];
                    resp.extend_from_slice(&self.block_data);
                    Ok(resp)
                }
                Some(0x3E) => Ok(vec![0x7E, 0x00]),
                Some(service) => Ok(vec![0x7F, service, 0x11]),
                None => Err(crate::Error::protocol("no request sent")),
            }
        }

        async fn request_response(
            &mut self,
            req: CanId,
            resp: CanId,
            data: &[u8],
        ) -> Result<Vec<u8>> {
            self.send(req, resp, data).await?;
            self.receive(req, resp).await
        }

        async fn set_timeout(&mut self, _timeout: std::time::Duration) {}

        async fn set_can_bus(&mut self, bus: CanBus) -> Result<()> {
            self.bus_calls.lock().unwrap().push(bus);
            Ok(())
        }
    }

    #[tokio::test]
    async fn read_asbuilt_block_switches_to_mscan_for_bcm() {
        let raw_data = vec![0x00, 0x00, 0x00, 0x04, 0x03, 0x00, 0x00, 0x00];
        let transport = MockTransport::new(raw_data.clone());
        let bus_calls = transport.bus_calls.clone();
        let mut executor = CommandExecutor::new(transport);

        let result = executor
            .read_asbuilt_block(Module::Bcm, 0x0701)
            .await
            .unwrap();

        assert_eq!(result, raw_data);
        assert_eq!(bus_calls.lock().unwrap()[0], CanBus::MsCan);
    }

    #[tokio::test]
    async fn read_asbuilt_block_uses_hscan_for_pcm() {
        let raw_data = vec![0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00];
        let transport = MockTransport::new(raw_data.clone());
        let bus_calls = transport.bus_calls.clone();
        let mut executor = CommandExecutor::new(transport);

        let result = executor
            .read_asbuilt_block(Module::Pcm, 0xE001)
            .await
            .unwrap();

        assert_eq!(result, raw_data);
        assert_eq!(bus_calls.lock().unwrap()[0], CanBus::HsCan);
    }
}
