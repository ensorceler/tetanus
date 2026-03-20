use std::{ error::Error, net::SocketAddr, sync::Arc, time::{ Duration, Instant } };
use tokio::{ net::UdpSocket, time::timeout };
use tracing::{ debug, error, info, instrument, warn };

use crate::{ blocklist::BlockList, config::Config, stats::{ QueryRecord, QueryStatus, Stats } };

pub struct DnsServer {
    pub config: Config,
    blocklist: BlockList,
    socket: Arc<UdpSocket>,
    pub stats: Stats,
}

impl DnsServer {
    pub fn new(
        config: Config,
        blocklist: BlockList,
        socket: Arc<UdpSocket>,
        stats: Stats
    ) -> DnsServer {
        let dns = DnsServer {
            config: config,
            blocklist: blocklist,
            socket: socket,
            stats: stats,
        };
        return dns;
    }

    #[instrument(skip(self, buffer), fields(origin = %origin_address))]
    pub async fn process_request(
        &self,
        len_bytes_read: usize,
        buffer: Vec<u8>,
        origin_address: SocketAddr
    ) {
        let started_at = Instant::now();
        // parsing message from buffer
        let message_result = hickory_proto::op::Message::from_vec(&buffer);

        let mut stats_record = QueryRecord::default();
        stats_record.status = QueryStatus::Failed;

        if let Err(e) = message_result {
            error!(err = %e, "failed to parse DNS message");
            return;
        }
        let mut message = message_result.unwrap();

        if let Some(q) = message.query() {
            let domain_name = q.name.to_string().trim_end_matches(".").to_owned();
            debug!(domain = %domain_name, message_type = %message.message_type(), "query received");

            // domain, origin, query_type added
            stats_record.domain = domain_name.clone();
            stats_record.origin = origin_address.to_string().clone();
            stats_record.query_type = q.query_type().to_string();

            //
            if self.blocklist.domains.contains(&domain_name) {
                info!(domain = %domain_name, "blocked");
                message.set_message_type(hickory_proto::op::MessageType::Response);
                message.set_response_code(hickory_proto::op::ResponseCode::NXDomain);

                match message.to_vec() {
                    Ok(msg_buf) => {
                        if let Err(e) = self.socket.send_to(&msg_buf, origin_address).await {
                            error!(err = %e, "failed to send NXDOMAIN response");
                        }
                        debug!("sent NXDOMAIN response");
                        stats_record.status = QueryStatus::Blocked;
                        stats_record.latency_ms = started_at.elapsed().as_millis() as u64;
                        self.stats.record(stats_record);
                    }
                    Err(e) => {
                        error!(err = %e, "failed to serialize block response");
                        stats_record.status = QueryStatus::Failed;
                        stats_record.latency_ms = started_at.elapsed().as_millis() as u64;
                        self.stats.record(stats_record);
                    }
                }

                return;
            }

            debug!(domain = %domain_name, "forwarding");

            let forward_query_result = self.forward_query(
                len_bytes_read,
                &buffer,
                origin_address
            ).await;

            if let Err(e) = forward_query_result {
                error!(err = %e, "failed to forward query");

                message.set_message_type(hickory_proto::op::MessageType::Response);
                message.set_response_code(hickory_proto::op::ResponseCode::ServFail);
                if let Ok(buf) = message.to_vec() {
                    let _ = self.socket.send_to(&buf, origin_address).await;
                }

                stats_record.status = QueryStatus::Failed;
                stats_record.latency_ms = started_at.elapsed().as_millis() as u64;
                self.stats.record(stats_record);

                return;
            }

            stats_record.status = QueryStatus::Forwarded;
            stats_record.latency_ms = started_at.elapsed().as_millis() as u64;
            self.stats.record(stats_record);
        } else {
            warn!("received message with no query");
            stats_record.status = QueryStatus::Failed;
            stats_record.latency_ms = started_at.elapsed().as_millis() as u64;
            self.stats.record(stats_record);
            return;
        }
    }

    #[instrument(skip(self, buffer), fields(upstream = %self.config.remote_address()))]
    async fn forward_query(
        &self,
        len_bytes_read: usize,
        buffer: &Vec<u8>,
        origin_address: SocketAddr
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let upstream_sock = UdpSocket::bind("0.0.0.0:0").await?;
        upstream_sock.connect(self.config.remote_address()).await?;
        upstream_sock.send(&buffer[..len_bytes_read]).await?;
        debug!(upstream = %self.config.remote_address(), "forwarded query");

        let mut upstream_buffer = [0u8; 65536];
        let n1 = match
            timeout(Duration::from_secs(2), upstream_sock.recv(&mut upstream_buffer)).await
        {
            Ok(Ok(n)) => n,
            Ok(Err(e)) => {
                return Err(e.into());
            }
            Err(_) => {
                return Err("upstream timeout: no response within 2s".into());
            }
        };
        debug!(bytes = n1, "received upstream response");

        self.socket.send_to(&upstream_buffer[..n1], origin_address).await?;
        debug!(client = %origin_address, "sent response to client");
        Ok(())
    }
}
