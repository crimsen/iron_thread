//! Statische IDs der mitgelieferten Stoffart-Presets (`kind_of_fabric`).
//!
//! Damit Presets zwischen Geräten **per ID** synchronisieren (statt am
//! `UNIQUE(name)` zu kollidieren und über `sync_alias` umgebogen zu werden),
//! wird ihre UUID aus dem `preset_key` abgeleitet statt zufällig vergeben:
//!
//! 1. `SHA-256(preset_key)`, die ersten 16 Bytes,
//! 2. Byte 6: Version-Bits auf `7` (`(b & 0x0f) | 0x70`),
//! 3. Byte 8: RFC-4122-Variant-Bits (`(b & 0x3f) | 0x80`),
//! 4. als UUID-Text (`8-4-4-4-12`, klein) formatieren.
//!
//! Der Algorithmus ist in jeder Sprache reproduzierbar; `preset_uid` ist die
//! Referenz-Implementierung, `PRESET_IDS` die daraus erzeugten Literale. Die
//! Migrationen benutzen die Literale — ein späteres Umbenennen oder Entfernen
//! eines Presets darf eine bereits ausgelieferte ID nicht mehr ändern.

use sha2::Digest;

/// (preset_key, statische UUID) der mitgelieferten Stoffarten.
pub const PRESET_IDS: [(&str, &str); 23] = [
    ("cotton", "69e39985-1c84-7999-bd46-757025fd51e4"),
    ("jacquard", "134060c9-a498-7f86-98d0-df9c58f59ec2"),
    ("viscose", "e31d5d17-f0d6-7e92-aec3-2b974711d1ed"),
    ("satin", "2709fb8f-d1bc-793b-a40b-6862234713b3"),
    ("linen", "07ad2ef1-607d-7838-b9af-1b4e82e8c61f"),
    ("denim", "99b94ab3-f768-7ae0-b5f4-ecd4d0918d6b"),
    ("canvas", "a457e8f0-4aa7-76dc-9077-0f109d184aaa"),
    ("corduroy", "ede3ae7d-2b60-7c85-bd34-38a50907e88f"),
    ("velvet", "f4c44266-a2df-7d98-8793-0615218f2811"),
    ("silk", "f2c819b6-790d-7306-847f-b22664c37ae4"),
    ("voile", "eb03b662-5e2a-795e-a4fa-bf2936928d40"),
    ("batiste", "7a53850e-e51f-7302-a6cb-3591a21df366"),
    ("chiffon", "066d7a7e-672f-77dd-9f03-5983684331be"),
    ("crepe", "11490be0-59cd-72d8-9da3-8e706f9cab75"),
    ("chambray", "9fcf85ea-4140-716a-9323-d53ffeed91b3"),
    ("tulle", "b1c4a347-7f57-7964-8e38-b77d18bbf425"),
    ("terry", "d93feaf8-c847-72d0-b9b2-fea5f92c86f1"),
    ("muslin", "f3c706dd-5c86-7287-b772-2ef63de138fe"),
    ("molton", "06cc009a-1b83-7097-9c1b-d96615acaa8a"),
    ("flannel", "d3c12ac1-8adb-74cc-bbb1-a94db004777b"),
    ("pique", "ce39f8b7-1740-7470-a945-6319eedef745"),
    ("seersucker", "6dcebcf0-5054-748c-962a-ba47e7c10da2"),
    ("tweed", "331416ed-eda7-7df2-81be-9af2cb15d98c"),
];

/// Leitet die statische UUID eines Presets aus seinem `preset_key` ab.
pub fn preset_uid(preset_key: &str) -> String {
    let digest = sha2::Sha256::digest(preset_key.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x70;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Literale sind genau das, was `preset_uid` ableitet (Reproduzierbarkeit).
    #[test]
    fn literals_match_the_derivation() {
        for (key, uid) in PRESET_IDS {
            assert_eq!(preset_uid(key), uid, "preset_key {key}");
        }
    }
}
