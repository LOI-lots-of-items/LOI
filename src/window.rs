//! Where the player moved the recipe window, in `config/loi/window.json`: its offset, in GUI
//! pixels, from its home position (over the open screen). `[0, 0]`: at home, where it covers the
//! screen; once moved, it leaves the screen visible and usable beside it.

use mod_api::serde_json::{self, Value, json};
use mod_api::{ClientHost, ConfigPath};

const FILE: &str = "loi/window.json";

pub fn load(host: &dyn ClientHost) -> [f32; 2] {
    let Ok(path) = ConfigPath::new(FILE) else { return [0.0; 2] };
    let Ok(bytes) = host.config_files().read(&path) else { return [0.0; 2] };
    parse(&bytes)
}

pub fn save(host: &dyn ClientHost, offset: [f32; 2]) {
    let Ok(path) = ConfigPath::new(FILE) else { return };
    let Ok(text) = serde_json::to_vec_pretty(&json!({ "x": offset[0], "y": offset[1] })) else { return };
    let _ = host.config_files().write(&path, &text);
}

fn parse(bytes: &[u8]) -> [f32; 2] {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else { return [0.0; 2] };
    let read = |key: &str| value.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0) as f32;
    [read("x").round(), read("y").round()]
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn an_offset_reads_back_and_a_bad_file_means_home() {
        assert_eq!(parse(br#"{"x": -120.4, "y": 30}"#), [-120.0, 30.0]);
        assert_eq!(parse(br#"{"x": "a"}"#), [0.0, 0.0]);
        assert_eq!(parse(b"nope"), [0.0, 0.0]);
    }
}
