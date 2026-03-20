use std::{ collections::HashSet, error::Error, path::PathBuf };
use tracing::warn;

#[derive(Debug)]
pub struct BlockList {
    pub domains: HashSet<String>,
}

impl BlockList {
    pub fn build(filepath: PathBuf) -> Result<BlockList, Box<dyn Error>> {
        let content = std::fs::read_to_string(&filepath)
            .map_err(|e| format!("failed to read blocklist {:?}: {}", filepath, e))?;

        let domains: HashSet<String> = content
            .lines()
            .filter_map(|line| {
                let line = line.trim();

                // skip empty lines and comments
                if line.is_empty() || line.starts_with('#') {
                    return None;
                }

                // hosts file format: "0.0.0.0 domain.com"
                if line.starts_with("0.0.0.0") || line.starts_with("127.0.0.1") {
                    return line.split_whitespace().nth(1).map(|s| s.to_owned());
                }

                // plain domain format: "domain.com"
                if !line.contains(' ') {
                    return Some(line.to_owned());
                }

                None
            })
            .collect();

        if domains.is_empty() {
            warn!(path = ?filepath, "blocklist loaded but contains 0 domains");
        }

        Ok(BlockList { domains })
    }
}