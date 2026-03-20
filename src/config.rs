use std::{ env, error::Error };

#[derive(Debug, Clone)]
pub struct Config {
    local_address: String,
    remote_address: String,
    uds_path: String,
}

fn get_env(key: &str) -> Result<String, Box<dyn Error>> {
    return env::var(key).map_err(|_| format!("Key could not be found {}", key).into());
}

impl Config {
    pub fn from_env() -> Result<Config, Box<dyn Error>> {
        let local_host = get_env("LOCAL_HOST")?;
        let local_address = format!("{}:{}", local_host, get_env("LOCAL_PORT")?);
        let remote_address = get_env("REMOTE_ADDRESS")?;

        let uds_path = get_env("UDS_PATH")?;
        return Ok(Config {
            local_address,
            remote_address,
            uds_path,
        });
    }

    pub fn local_address(&self) -> &str {
        &self.local_address
    }

    pub fn remote_address(&self) -> &str {
        &self.remote_address
    }

    pub fn uds_path(&self) -> &str {
        &self.uds_path
    }
}
