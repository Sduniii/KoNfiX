use aes::cipher::block_padding::NoPadding;
use aes::cipher::{BlockDecryptMut, KeyIvInit};
use base64::prelude::*;
use hmac::Hmac;
use pbkdf2::pbkdf2;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use zeroize::{Zeroize, Zeroizing};

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyringTunnel {
    pub individual_address: String,
    pub user_id: u8,
    pub password: String,
    pub authentication: Option<String>,
    pub host: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyringDevice {
    pub individual_address: String,
    pub serial_number: Option<String>,
    pub tool_key: Option<String>,
    pub authentication: Option<String>,
}

impl Drop for KeyringTunnel {
    fn drop(&mut self) {
        self.password.zeroize();
        if let Some(auth) = &mut self.authentication {
            auth.zeroize();
        }
    }
}

impl Drop for KeyringDevice {
    fn drop(&mut self) {
        if let Some(tk) = &mut self.tool_key {
            tk.zeroize();
        }
        if let Some(auth) = &mut self.authentication {
            auth.zeroize();
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecryptedKeyring {
    pub project_name: String,
    pub created: String,
    pub tunnels: Vec<KeyringTunnel>,
    pub devices: Vec<KeyringDevice>,
}

/// Derives the 16-byte AES-128 key from the keyring export password
pub fn derive_keyring_key(password: &str) -> [u8; 16] {
    let mut key = [0u8; 16];
    let salt = b"1.keyring.ets.knx.org";
    pbkdf2::<Hmac<Sha256>>(password.as_bytes(), salt, 65_536, &mut key).expect("PBKDF2 derivation");
    key
}

/// Computes the 16-byte IV from the Created attribute of the Keyring XML
pub fn derive_keyring_iv(created: &str) -> [u8; 16] {
    let mut hasher = Sha256::new();
    hasher.update(created.as_bytes());
    let result = hasher.finalize();
    let mut iv = [0u8; 16];
    iv.copy_from_slice(&result[..16]);
    iv
}

/// Decrypts a base64-encoded encrypted attribute from a .knxkeys XML file
pub fn decrypt_keyring_attribute(
    b64_cipher: &str,
    key: &[u8; 16],
    iv: &[u8; 16],
) -> Result<String, String> {
    let mut ciphertext = Zeroizing::new(
        BASE64_STANDARD
            .decode(b64_cipher.trim())
            .map_err(|e| format!("Invalid base64 in attribute: {}", e))?,
    );

    if ciphertext.len() < 16 || ciphertext.len() % 16 != 0 {
        return Err("Ciphertext length is not a valid AES-128 block multiple".to_string());
    }

    let decryptor = Aes128CbcDec::new(key.into(), iv.into());
    let decrypted = decryptor
        .decrypt_padded_mut::<NoPadding>(&mut ciphertext)
        .map_err(|e| format!("AES-128-CBC decryption failed: {:?}", e))?;

    if decrypted.len() < 9 {
        return Err("Decrypted data too short for KNX keyring format".to_string());
    }

    let pad_len = decrypted[decrypted.len() - 1] as usize;
    if pad_len == 0 || pad_len > 16 || 8 + pad_len > decrypted.len() {
        return Err("Invalid padding length in decrypted keyring attribute".to_string());
    }

    let pass_bytes = &decrypted[8..decrypted.len() - pad_len];
    std::str::from_utf8(pass_bytes)
        .map(|s| s.to_owned())
        .map_err(|_| "Decrypted attribute is not valid UTF-8 (wrong password?)".to_string())
}

/// Decrypts a binary attribute like ToolKey (returns hex string)
pub fn decrypt_keyring_binary_attribute(
    b64_cipher: &str,
    key: &[u8; 16],
    iv: &[u8; 16],
) -> Result<String, String> {
    let mut ciphertext = Zeroizing::new(
        BASE64_STANDARD
            .decode(b64_cipher.trim())
            .map_err(|e| format!("Invalid base64: {}", e))?,
    );

    if ciphertext.len() < 16 || ciphertext.len() % 16 != 0 {
        return Err("Invalid AES block size".to_string());
    }

    let decryptor = Aes128CbcDec::new(key.into(), iv.into());
    let decrypted = decryptor
        .decrypt_padded_mut::<NoPadding>(&mut ciphertext)
        .map_err(|e| format!("Decryption failed: {:?}", e))?;

    Ok(hex::encode(decrypted))
}

struct RawInterface {
    ia: String,
    user_id: u8,
    password_b64: Option<String>,
    auth_b64: Option<String>,
    host: Option<String>,
}

struct RawDevice {
    ia: String,
    serial: Option<String>,
    tool_key_b64: Option<String>,
    auth_b64: Option<String>,
}

/// Parses and decrypts a .knxkeys XML file with the given password
pub fn parse_and_decrypt_knxkeys(
    xml_content: &str,
    password: &str,
) -> Result<DecryptedKeyring, String> {
    let mut reader = Reader::from_str(xml_content);
    reader.config_mut().trim_text(true);

    let mut project_name = String::new();
    let mut created = String::new();
    let mut raw_interfaces = Vec::new();
    let mut raw_devices = Vec::new();

    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                let name = String::from_utf8_lossy(e.name().into_inner()).to_string();
                if name.ends_with("Keyring") {
                    for attr in e.attributes().flatten() {
                        let key_str = String::from_utf8_lossy(attr.key.into_inner());
                        let val_str = String::from_utf8_lossy(&attr.value);
                        if key_str == "Project" {
                            project_name = val_str.to_string();
                        } else if key_str == "Created" {
                            created = val_str.to_string();
                        }
                    }
                } else if name.ends_with("Interface") {
                    let mut ia = String::new();
                    let mut user_id = 0u8;
                    let mut password_b64 = None;
                    let mut auth_b64 = None;
                    let mut host = None;
                    let mut iface_type = String::new();

                    for attr in e.attributes().flatten() {
                        let key_str = String::from_utf8_lossy(attr.key.into_inner());
                        let val_str = String::from_utf8_lossy(&attr.value);
                        match key_str.as_ref() {
                            "IndividualAddress" => ia = val_str.to_string(),
                            "UserID" => user_id = val_str.parse().unwrap_or(0),
                            "Password" => password_b64 = Some(val_str.to_string()),
                            "Authentication" => auth_b64 = Some(val_str.to_string()),
                            "Host" => host = Some(val_str.to_string()),
                            "Type" => iface_type = val_str.to_string(),
                            _ => {}
                        }
                    }

                    if iface_type == "Tunneling" && user_id > 0 {
                        raw_interfaces.push(RawInterface {
                            ia,
                            user_id,
                            password_b64,
                            auth_b64,
                            host,
                        });
                    }
                } else if name.ends_with("Device") {
                    let mut ia = String::new();
                    let mut serial = None;
                    let mut tool_key_b64 = None;
                    let mut auth_b64 = None;

                    for attr in e.attributes().flatten() {
                        let key_str = String::from_utf8_lossy(attr.key.into_inner());
                        let val_str = String::from_utf8_lossy(&attr.value);
                        match key_str.as_ref() {
                            "IndividualAddress" => ia = val_str.to_string(),
                            "SerialNumber" => serial = Some(val_str.to_string()),
                            "ToolKey" => tool_key_b64 = Some(val_str.to_string()),
                            "Authentication" => auth_b64 = Some(val_str.to_string()),
                            _ => {}
                        }
                    }

                    if !ia.is_empty() {
                        raw_devices.push(RawDevice {
                            ia,
                            serial,
                            tool_key_b64,
                            auth_b64,
                        });
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    if created.is_empty() {
        return Err("Invalid .knxkeys: Missing 'Created' timestamp attribute".to_string());
    }

    let key = Zeroizing::new(derive_keyring_key(password));
    let iv = Zeroizing::new(derive_keyring_iv(&created));

    let mut decrypted_tunnels = Vec::new();
    let mut decrypt_err_count = 0;

    for raw in raw_interfaces {
        if let Some(pass_b64) = raw.password_b64 {
            match decrypt_keyring_attribute(&pass_b64, &key, &iv) {
                Ok(plain_pass) => {
                    let plain_auth = raw
                        .auth_b64
                        .and_then(|a| decrypt_keyring_attribute(&a, &key, &iv).ok());

                    decrypted_tunnels.push(KeyringTunnel {
                        individual_address: raw.ia,
                        user_id: raw.user_id,
                        password: plain_pass,
                        authentication: plain_auth,
                        host: raw.host,
                    });
                }
                Err(_) => {
                    decrypt_err_count += 1;
                }
            }
        }
    }

    if decrypted_tunnels.is_empty() && decrypt_err_count > 0 {
        return Err("Entschlüsselung fehlgeschlagen: Das eingegebene Schlüsselbund-Passwort ist falsch.".to_string());
    }

    let mut decrypted_devices = Vec::new();
    let mut dev_auth_err_count = 0;
    for raw in raw_devices {
        let tool_key = raw
            .tool_key_b64
            .and_then(|tk| decrypt_keyring_binary_attribute(&tk, &key, &iv).ok());
        let auth = match raw.auth_b64 {
            Some(a) => match decrypt_keyring_attribute(&a, &key, &iv) {
                Ok(val) => Some(val),
                Err(_) => {
                    dev_auth_err_count += 1;
                    None
                }
            },
            None => None,
        };

        decrypted_devices.push(KeyringDevice {
            individual_address: raw.ia,
            serial_number: raw.serial,
            tool_key,
            authentication: auth,
        });
    }

    if decrypted_tunnels.is_empty() && dev_auth_err_count > 0 {
        return Err("Entschlüsselung fehlgeschlagen: Das eingegebene Schlüsselbund-Passwort ist falsch.".to_string());
    }

    Ok(DecryptedKeyring {
        project_name,
        created,
        tunnels: decrypted_tunnels,
        devices: decrypted_devices,
    })
}

/// Scans standard locations for any .knxkeys files on the user machine
pub fn find_local_knxkeys_files() -> Vec<String> {
    let mut found = Vec::new();
    let home = std::env::var("HOME").unwrap_or_default();

    let candidates = [
        format!("{}/.konfix/gateway.knxkeys", home),
        format!("{}/.konfix/keyring.knxkeys", home),
        "gateway.knxkeys".to_string(),
        "keyring.knxkeys".to_string(),
    ];

    for path_str in candidates {
        if Path::new(&path_str).exists() {
            found.push(path_str);
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut;

    type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;

    fn encrypt_test_attribute(plaintext: &str, key: &[u8; 16], iv: &[u8; 16]) -> String {
        let mut buf = Vec::new();
        // 8-byte random prefix (fixed synthetic prefix for deterministic test)
        buf.extend_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]);
        buf.extend_from_slice(plaintext.as_bytes());
        let pad_len = 16 - (buf.len() % 16);
        buf.resize(buf.len() + pad_len, pad_len as u8);
        let len = buf.len();
        let encryptor = Aes128CbcEnc::new(key.into(), iv.into());
        encryptor
            .encrypt_padded_mut::<NoPadding>(&mut buf, len)
            .expect("AES-CBC encryption failed");
        BASE64_STANDARD.encode(&buf)
    }

    fn encrypt_test_binary(raw_bytes: &[u8; 16], key: &[u8; 16], iv: &[u8; 16]) -> String {
        let mut buf = raw_bytes.to_vec();
        let encryptor = Aes128CbcEnc::new(key.into(), iv.into());
        encryptor
            .encrypt_padded_mut::<NoPadding>(&mut buf, 16)
            .expect("AES-CBC binary encryption failed");
        BASE64_STANDARD.encode(&buf)
    }

    #[test]
    fn test_key_and_iv_derivation() {
        let key = derive_keyring_key("testpassword");
        assert_eq!(key.len(), 16);

        let iv = derive_keyring_iv("2026-03-19T11:08:04");
        assert_eq!(iv.len(), 16);
    }

    #[test]
    fn test_parse_and_decrypt_knxkeys_roundtrip_and_errors() {
        let keyring_password = "StrongKeyringPassword!";
        let created = "2026-03-19T11:08:04";
        let key = derive_keyring_key(keyring_password);
        let iv = derive_keyring_iv(created);

        let tunnel_pass_b64 = encrypt_test_attribute("TunnelSecret123", &key, &iv);
        let tunnel_auth_b64 = encrypt_test_attribute("GatewayAuthCode", &key, &iv);
        let raw_tool_key = [
            0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x10, 0x20,
            0x30, 0x40,
        ];
        let device_tool_key_b64 = encrypt_test_binary(&raw_tool_key, &key, &iv);
        let device_auth_b64 = encrypt_test_attribute("DeviceAuthSecret", &key, &iv);

        let xml = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<Keyring Project="Marienthal_Test" Created="{created}" xmlns="http://knx.org/xml/keyring/1">
  <Interface Type="Tunneling" IndividualAddress="1.1.252" UserID="3" Host="1.1.255" Password="{tunnel_pass_b64}" Authentication="{tunnel_auth_b64}" />
  <Device IndividualAddress="1.1.5" SerialNumber="00:83:7B:40:02:85" ToolKey="{device_tool_key_b64}" Authentication="{device_auth_b64}" />
</Keyring>"#
        );

        let decrypted =
            parse_and_decrypt_knxkeys(&xml, keyring_password).expect("valid keyring decrypt");
        assert_eq!(decrypted.project_name, "Marienthal_Test");
        assert_eq!(decrypted.created, created);
        assert_eq!(decrypted.tunnels.len(), 1);
        assert_eq!(decrypted.tunnels[0].individual_address, "1.1.252");
        assert_eq!(decrypted.tunnels[0].user_id, 3);
        assert_eq!(decrypted.tunnels[0].password, "TunnelSecret123");
        assert_eq!(
            decrypted.tunnels[0].authentication.as_deref(),
            Some("GatewayAuthCode")
        );
        assert_eq!(decrypted.tunnels[0].host.as_deref(), Some("1.1.255"));

        assert_eq!(decrypted.devices.len(), 1);
        assert_eq!(decrypted.devices[0].individual_address, "1.1.5");
        assert_eq!(
            decrypted.devices[0].serial_number.as_deref(),
            Some("00:83:7B:40:02:85")
        );
        assert_eq!(
            decrypted.devices[0].tool_key.as_deref(),
            Some("deadbeef0123456789abcdef10203040")
        );
        assert_eq!(
            decrypted.devices[0].authentication.as_deref(),
            Some("DeviceAuthSecret")
        );

        // Wrong password must return error
        assert!(parse_and_decrypt_knxkeys(&xml, "WrongPassword").is_err());

        // Missing Created timestamp must return error
        let missing_created = r#"<Keyring Project="X"><Interface Type="Tunneling" IndividualAddress="1.1.1" UserID="2" Password="AAAA" /></Keyring>"#;
        assert!(parse_and_decrypt_knxkeys(missing_created, keyring_password).is_err());

        // Corrupt Base64 / invalid AES block length must return error
        assert!(decrypt_keyring_attribute("not-valid-base64!!!", &key, &iv).is_err());
        assert!(decrypt_keyring_attribute(&BASE64_STANDARD.encode(b"short"), &key, &iv).is_err());

        // Malformed XML must return error
        assert!(parse_and_decrypt_knxkeys("<Keyring><Unclosed>", keyring_password).is_err());
    }
}
