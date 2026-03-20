use std::{ error::Error, fs, sync::Arc };

use tokio::{ io::{ AsyncReadExt, AsyncWriteExt }, net::{ UnixListener, UnixStream } };
use tracing::error;

use crate::{ config::Config, dns::DnsServer, stats::StatsSnapshot };

pub async fn start_ipc_server(dns_server: Arc<DnsServer>) -> Result<(), Box<dyn Error>> {
    let path = dns_server.config.uds_path();

    // always clean up old socket file first
    let _ = fs::remove_file(path);

    let listener = UnixListener::bind(path)?;

    loop {
        let (mut stream, _) = listener.accept().await?;

        let dns = Arc::clone(&dns_server);
        let stats_snapshot = tokio::task::spawn_blocking(move || dns.stats.snapshot()).await?;

        match serde_json::to_string_pretty(&stats_snapshot) {
            Ok(json) => {
                let _ = stream.write_all(json.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
            Err(e) => {
                error!(err = %e, "failed to serialize snapshot");
            }
        }
    }
}

pub async fn fetch_snapshot(config: Config) -> Result<StatsSnapshot, Box<dyn Error>> {
    let path = config.uds_path();

    let mut stream = UnixStream::connect(path).await?;

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await?;

    // deserialize
    let stats: StatsSnapshot = serde_json::from_slice(&buf)?;

    Ok(stats)
}
