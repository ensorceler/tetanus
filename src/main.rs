use std::{ env, error::Error, path::PathBuf, sync::Arc };
use tokio::{ net::UdpSocket };
use tracing::{ info, error };
use tracing_subscriber::EnvFilter;

use crate::{
    blocklist::BlockList,
    config::Config,
    dns::DnsServer,
    ipc::start_ipc_server,
    stats::Stats,
    tui::run_tui,
};

pub mod blocklist;
pub mod config;
pub mod dns;
pub mod ipc;
pub mod stats;
pub mod tui;

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();

    let config: Config;

    match dotenvy::dotenv() {
        Ok(_) => {
            match Config::from_env() {
                Ok(c) => {
                    config = c;
                }
                Err(e) => {
                    println!("Error: could not load config {:?}", e);
                    std::process::exit(1);
                }
            }
        }
        Err(e) => {
            println!("Error: could not load the env {}", e);
            std::process::exit(1);
        }
    }

    match args.get(1).map(|s| s.as_str()) {
        Some("status") => {
            if let Err(e) = run_tui(config.clone()).await {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        Some("serve") => {
            if let Err(e) = run(config.clone()).await {
                eprintln!("fatal: {e}");
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!("usage: tetanus <serve|status>");
            std::process::exit(1);
        }
    }
}

async fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let file_appender = tracing_appender::rolling::daily("logs", "tetanus.log");
    let (non_blocking, _log_guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber
        ::fmt()
        .with_writer(non_blocking)
        .with_env_filter(EnvFilter::from_default_env().add_directive("tetanus=debug".parse()?))
        .init();

    let blocklist = BlockList::build(PathBuf::from("blocklist.txt"))?;

    let client_sock = Arc::new(UdpSocket::bind(config.local_address()).await?);
    let cl_sock = Arc::clone(&client_sock);

    let stats = Stats::new(blocklist.domains.len() as u64);

    let dns_server = Arc::new(DnsServer::new(config, blocklist, client_sock, stats));

    let dns_for_ipc = Arc::clone(&dns_server);

    tokio::spawn(async move {
        if let Err(e) = start_ipc_server(dns_for_ipc).await {
            error!("Error: ipc server : {}", e);
        };
    });

    loop {
        // client socket receive method
        let mut buf = [0u8; 65536];
        let (n, origin) = cl_sock.recv_from(&mut buf).await?;
        info!(origin = %origin, bytes = n, "query received");
        let dns = Arc::clone(&dns_server);
        tokio::spawn(async move {
            dns.process_request(n, buf[..n].to_vec(), origin).await;
        });
    }
}
