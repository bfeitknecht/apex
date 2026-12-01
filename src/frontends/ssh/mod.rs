//! Public SSH frontend: every session gets its own portfolio instance.
//!
//! The server only serves the portfolio. It provides no system shell, no `exec`,
//! no SFTP and no forwarding. A PTY is required to start a session.
//!
//! Configuration is read from the environment:
//!
//! - `APEX_SSH_HOST_KEY`: path to an existing unencrypted Ed25519 host key.
//! - `APEX_SSH_LISTEN`: bind address, `0.0.0.0:2222` by default.
//! - `APEX_SSH_PUBLIC`: `1` accepts any client, `0` requires an allowlist.
//! - `APEX_SSH_AUTHORIZED_KEYS`: one OpenSSH public key per line, key-only mode.
//! - `APEX_SSH_USER`: username key-only mode accepts, `apex` by default.

mod decoder;
mod session;
mod settings;

use std::env;
use std::error::Error;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use russh::server::{self, Auth, ChannelOpenHandle, Msg, Server as _, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId, Pty};
use tokio::sync::{mpsc, OwnedSemaphorePermit, Semaphore};

use session::{Input, Size};
use settings::Settings;

/// Concurrent sessions per server process.
const MAX_SESSIONS: usize = 32;

/// Limits of the terminal size. A hostile client can request any size.
const MIN_WIDTH: u32 = 20;
const MAX_WIDTH: u32 = 240;
const MIN_HEIGHT: u32 = 8;
const MAX_HEIGHT: u32 = 120;

/// Input allowed in one SSH packet before the channel is closed.
const MAX_INPUT: usize = 8192;

struct Server {
    settings: Arc<Settings>,
    slots: Arc<Semaphore>,
}

struct Client {
    settings: Arc<Settings>,
    slots: Arc<Semaphore>,
    permit: Option<OwnedSemaphorePermit>,
    channel: Option<ChannelId>,
    size: Option<Size>,
    input: Option<mpsc::Sender<Input>>,
}

impl server::Server for Server {
    type Handler = Client;

    fn new_client(&mut self, _: Option<SocketAddr>) -> Client {
        Client {
            settings: self.settings.clone(),
            slots: self.slots.clone(),
            permit: None,
            channel: None,
            size: None,
            input: None,
        }
    }

    fn handle_session_error(&mut self, error: russh::Error) {
        eprintln!("SSH session: {error}");
    }
}

impl server::Handler for Client {
    type Error = russh::Error;

    async fn auth_none(&mut self, _user: &str) -> Result<Auth, Self::Error> {
        Ok(decide(self.settings.public))
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(decide(self.settings.allows(user, key.public_key)))
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.channel.is_some() {
            drop(reply);
            return Ok(());
        }
        if let Ok(permit) = self.slots.clone().try_acquire_owned() {
            self.permit = Some(permit);
            self.channel = Some(channel.id());
            reply.accept().await;
        } else {
            drop(reply);
        }
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _: &str,
        width: u32,
        height: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.channel != Some(channel) || self.input.is_some() {
            session.channel_failure(channel)?;
        } else {
            self.size = Some(dimensions(width, height));
            session.channel_success(channel)?;
        }
        Ok(())
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let ready = self.channel == Some(channel) && self.input.is_none();
        let Some(size) = self.size.filter(|_| ready) else {
            session.channel_failure(channel)?;
            return Ok(());
        };
        let (sender, receiver) = mpsc::channel(32);
        self.input = Some(sender);
        let handle = session.handle();
        session.channel_success(channel)?;
        tokio::spawn(async move {
            if let Err(error) = session::run(handle, channel, size, receiver).await {
                eprintln!("SSH terminal: {error}");
            }
        });
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        _: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_failure(channel)?;
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        channel: ChannelId,
        _: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_failure(channel)?;
        Ok(())
    }

    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.channel == Some(channel) {
            if let Some(sender) = &self.input {
                if data.len() > MAX_INPUT || sender.try_send(Input::Bytes(data.to_vec())).is_err() {
                    session.close(channel)?;
                    self.input = None;
                }
            }
        }
        Ok(())
    }

    async fn window_change_request(
        &mut self,
        channel: ChannelId,
        width: u32,
        height: u32,
        _: u32,
        _: u32,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.channel == Some(channel) {
            let size = dimensions(width, height);
            self.size = Some(size);
            if let Some(sender) = &self.input {
                let _ = sender.try_send(Input::Resize(size));
            }
        }
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        channel: ChannelId,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.channel == Some(channel) {
            self.input = None;
        }
        Ok(())
    }

    async fn channel_close(
        &mut self,
        channel: ChannelId,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.channel == Some(channel) {
            self.input = None;
            self.channel = None;
            self.permit = None;
        }
        Ok(())
    }
}

fn decide(accept: bool) -> Auth {
    if accept {
        Auth::Accept
    } else {
        Auth::reject()
    }
}

/// Clamp a client-requested terminal size into the range the UI supports.
fn dimensions(width: u32, height: u32) -> Size {
    (
        width.clamp(MIN_WIDTH, MAX_WIDTH) as u16,
        height.clamp(MIN_HEIGHT, MAX_HEIGHT) as u16,
    )
}

/// Bind and serve until the process is stopped.
async fn serve() -> Result<(), Box<dyn Error>> {
    let path = env::var("APEX_SSH_HOST_KEY")
        .map_err(|_| "Set APEX_SSH_HOST_KEY to an existing unencrypted Ed25519 SSH host key")?;
    let host_key = russh::keys::load_secret_key(&path, None)?;
    let fingerprint = host_key
        .public_key()
        .fingerprint(russh::keys::HashAlg::Sha256);
    let settings = Settings::from_env()?;

    eprintln!("SSH host key: {fingerprint}");
    let access = if settings.public {
        "public access; any username".to_string()
    } else {
        format!("key-only access; user {}", settings.user)
    };
    eprintln!("Apex SSH listening on {} ({access})", settings.listen);

    let listen = settings.listen.clone();
    let config = server::Config {
        keys: vec![host_key],
        inactivity_timeout: Some(Duration::from_secs(900)),
        auth_rejection_time: Duration::from_secs(1),
        ..Default::default()
    };
    let mut server = Server {
        settings: Arc::new(settings),
        slots: Arc::new(Semaphore::new(MAX_SESSIONS)),
    };
    server.run_on_address(Arc::new(config), listen).await?;
    Ok(())
}

/// Run the SSH frontend on a fresh Tokio runtime.
pub fn run() -> Result<(), Box<dyn Error>> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(serve())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_dimensions_are_clamped() {
        assert_eq!(dimensions(0, 0), (MIN_WIDTH as u16, MIN_HEIGHT as u16));
        assert_eq!(
            dimensions(10_000, 10_000),
            (MAX_WIDTH as u16, MAX_HEIGHT as u16)
        );
        assert_eq!(dimensions(80, 24), (80, 24));
    }
}
