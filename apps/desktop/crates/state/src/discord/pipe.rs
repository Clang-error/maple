use discord_rich_presence::error::Error;
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

/// The crate's Windows client with a bounded `recv`: any program can open Discord's pipe name
/// first, and the crate's own reader would allocate whatever length that program claims.
pub(super) struct Pipe(DiscordIpcClient);

impl Pipe {
    pub(super) fn new(client_id: &str) -> Self {
        Self(DiscordIpcClient::new(client_id))
    }
}

impl DiscordIpc for Pipe {
    fn get_client_id(&self) -> &str {
        self.0.get_client_id()
    }

    fn connect_ipc(&mut self) -> Result<(), Error> {
        self.0.connect_ipc()
    }

    fn write(&mut self, data: &[u8]) -> Result<(), Error> {
        self.0.write(data)
    }

    fn recv(&mut self) -> Result<(u32, serde_json::Value), Error> {
        super::recv_bounded(self)
    }

    fn read(&mut self, buffer: &mut [u8]) -> Result<(), Error> {
        self.0.read(buffer)
    }

    fn close(&mut self) -> Result<(), Error> {
        self.0.close()
    }
}
