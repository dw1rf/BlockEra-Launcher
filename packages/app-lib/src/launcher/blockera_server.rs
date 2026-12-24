//! Add the official BlockEra server to a Java instance's list once.
//! Dynamic NBT preserves unknown fields (including mod-specific attributes).
use crate::{Result, util::io};
use quartz_nbt::{NbtCompound, NbtList, NbtTag, io::Flavor};
use std::io::Cursor;
use std::path::Path;

// Official alias: A 5.231.254.205, Minecraft SRV 25694. Keep explicit
// port for older Java releases that do not look up SRV records.
const SERVER_ADDRESS: &str = "blockera.goida.host:25694";
const MARKER: &str = ".blockera-server-seeded";

fn is_blockera_address(ip: &str) -> bool {
    let normalized = ip.trim().to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "blockera.goida.host" | "blockera.goida.host." |
        "blockera.goida.host:25694" | "blockera.goida.host.:25694" |
        "5.231.254.205:25694"
    )
}

fn with_default_server(bytes: Option<Vec<u8>>) -> Result<Option<Vec<u8>>> {
    let (mut root, name) = match bytes {
        Some(bytes) => quartz_nbt::io::read_nbt(&mut Cursor::new(bytes), Flavor::Uncompressed)?,
        None => (NbtCompound::new(), String::new()),
    };
    if !root.contains_key("servers") {
        root.insert("servers", NbtList::new());
    }
    let servers = root.get_mut::<_, &mut NbtList>("servers")?;
    for entry in servers.iter_map::<&NbtCompound>() {
        // Do not touch lists of the wrong type or malformed records.
        let entry = entry.map_err(|error| {
            crate::ErrorKind::InputError(format!("Invalid servers.dat entry: {error}"))
        })?;
        let ip = entry.get::<_, &str>("ip")?;
        if is_blockera_address(ip) {
            return Ok(None);
        }
    }
    let mut server = NbtCompound::new();
    server.insert("name", NbtTag::String("BlockEra Network".to_owned()));
    server.insert("ip", NbtTag::String(SERVER_ADDRESS.to_owned()));
    // Resource pack consent is deliberately left unset.
    servers.push(server);
    let mut output = Vec::new();
    quartz_nbt::io::write_nbt(&mut output, Some(&name), &root, Flavor::Uncompressed)?;
    Ok(Some(output))
}

pub async fn ensure_default_server(instance_dir: &Path) -> Result<()> {
    let marker = instance_dir.join(MARKER);
    if marker.exists() {
        // Respect manual removal of the default after the first launch.
        return Ok(());
    }
    let list_path = instance_dir.join("servers.dat");
    let bytes = if list_path.exists() {
        Some(io::read(&list_path).await?)
    } else {
        None
    };
    if let Some(output) = with_default_server(bytes)? {
        // io::write atomically replaces the file.
        io::write(&list_path, output).await?;
    }
    io::write(marker, b"1\n").await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_once_and_preserves_unknown_nbt_fields() {
        let mut original = NbtCompound::new();
        original.insert("custom_root", 41_i32);
        let mut existing = NbtCompound::new();
        existing.insert("name", "My Server".to_string());
        existing.insert("ip", "localhost".to_string());
        existing.insert("custom_field", 42_i32);
        existing.insert("acceptTextures", 1_i8);
        let mut servers = NbtList::new();
        servers.push(existing);
        original.insert("servers", servers);
        let mut bytes = vec![];
        quartz_nbt::io::write_nbt(&mut bytes, Some("root"), &original, Flavor::Uncompressed).unwrap();
        let modified = with_default_server(Some(bytes)).unwrap().unwrap();
        let (root, name) = quartz_nbt::io::read_nbt(&mut Cursor::new(&modified), Flavor::Uncompressed).unwrap();
        assert_eq!(name, "root");
        assert_eq!(root.get::<_, i32>("custom_root").unwrap(), 41);
        let list = root.get::<_, &NbtList>("servers").unwrap();
        assert_eq!(list.len(), 2);
        let existing = list.get::<&NbtCompound>(0).unwrap();
        assert_eq!(existing.get::<_, i32>("custom_field").unwrap(), 42);
        assert_eq!(existing.get::<_, i8>("acceptTextures").unwrap(), 1);
        assert_eq!(list.get::<&NbtCompound>(1).unwrap().get::<_, &str>("ip").unwrap(), SERVER_ADDRESS);
        assert!(with_default_server(Some(modified)).unwrap().is_none());
    }

    #[test]
    fn public_alias_and_existing_numeric_address_are_duplicates() {
        for address in [
            "BlockEra.goida.host", "blockera.goida.host:25694", "5.231.254.205:25694",
        ] {
            let mut root = NbtCompound::new();
            let mut server = NbtCompound::new();
            server.insert("ip", address.to_string());
            let mut servers = NbtList::new();
            servers.push(server);
            root.insert("servers", servers);
            let mut data = Vec::new();
            quartz_nbt::io::write_nbt(&mut data, None, &root, Flavor::Uncompressed).unwrap();
            assert!(with_default_server(Some(data)).unwrap().is_none());
        }
        assert!(!is_blockera_address("blockera.goida.host:25565"));
    }

    #[tokio::test]
    async fn malformed_file_stays_untouched_and_user_deletion_is_respected() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("servers.dat");
        std::fs::write(&path, b"not nbt").unwrap();
        assert!(ensure_default_server(temp.path()).await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"not nbt");
        std::fs::remove_file(&path).unwrap();
        ensure_default_server(temp.path()).await.unwrap();
        std::fs::remove_file(&path).unwrap();
        ensure_default_server(temp.path()).await.unwrap();
        assert!(!path.exists());
    }
}
