use futures::{Stream, StreamExt, stream};
use sqlx::Row;
use uuid::{Uuid, fmt::Hyphenated};

use super::MinecraftSkinVariant;

pub mod mojang_api;

/// Represents the default cape for a Minecraft player.
#[derive(Debug, Clone)]
pub struct DefaultMinecraftCape {
    /// The UUID of a cape for a Minecraft player, which comes from its profile.
    ///
    /// This UUID may or may not be different for every player, even if they refer to the same cape.
    pub id: Uuid,
}

impl DefaultMinecraftCape {
    pub async fn set(
        minecraft_user_id: Uuid,
        cape_id: Uuid,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite>,
    ) -> crate::Result<()> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();
        let cape_id = cape_id.as_hyphenated();

        sqlx::query!(
            "INSERT OR REPLACE INTO default_minecraft_capes (minecraft_user_uuid, id) VALUES (?, ?)",
            minecraft_user_id, cape_id
        )
        .execute(&mut *db.acquire().await?)
        .await?;

        Ok(())
    }

    pub async fn get(
        minecraft_user_id: Uuid,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite>,
    ) -> crate::Result<Option<Self>> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();

        Ok(sqlx::query_as!(
            Self,
            "SELECT id AS 'id: Hyphenated' FROM default_minecraft_capes WHERE minecraft_user_uuid = ?",
            minecraft_user_id
        )
        .fetch_optional(&mut *db.acquire().await?)
        .await?)
    }

    pub async fn remove(
        minecraft_user_id: Uuid,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite>,
    ) -> crate::Result<()> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();

        sqlx::query!(
            "DELETE FROM default_minecraft_capes WHERE minecraft_user_uuid = ?",
            minecraft_user_id
        )
        .execute(&mut *db.acquire().await?)
        .await?;

        Ok(())
    }
}

/// Represents a custom skin for a Minecraft player.
#[derive(Debug, Clone)]
pub struct CustomMinecraftSkin {
    /// The key for the texture skin, which is akin to a hash that identifies it.
    pub texture_key: String,
    /// The variant of the skin model.
    pub variant: MinecraftSkinVariant,
    /// The UUID of the cape that this skin uses, which should match one of the
    /// cape UUIDs the player has in its profile.
    ///
    /// If `None`, the skin does not have an explicit cape set, and the default
    /// cape for this player, if any, should be used.
    pub cape_id: Option<Uuid>,
}

impl CustomMinecraftSkin {
    pub async fn set_active(
        &self,
        minecraft_user_id: Uuid,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite>,
    ) -> crate::Result<()> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();
        let variant = match self.variant {
            MinecraftSkinVariant::Classic => "CLASSIC",
            MinecraftSkinVariant::Slim => "SLIM",
            MinecraftSkinVariant::Unknown => "UNKNOWN",
        };
        sqlx::query("INSERT OR REPLACE INTO offline_minecraft_skin_selections (minecraft_user_uuid, texture_key, variant) VALUES (?, ?, ?)")
		.bind(minecraft_user_id.to_string())
		.bind(&self.texture_key)
		.bind(variant)
		.execute(&mut *db.acquire().await?)
		.await?;
        Ok(())
    }

    pub async fn clear_active(
        minecraft_user_id: Uuid,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite>,
    ) -> crate::Result<()> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();
        sqlx::query("INSERT OR REPLACE INTO offline_minecraft_skin_selections (minecraft_user_uuid, texture_key, variant) VALUES (?, NULL, NULL)")
		.bind(minecraft_user_id.to_string())
		.execute(&mut *db.acquire().await?)
		.await?;
        Ok(())
    }

    pub async fn get_active(
        minecraft_user_id: Uuid,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite> + Copy,
    ) -> crate::Result<Option<Self>> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();
        let selection = sqlx::query("SELECT texture_key, variant FROM offline_minecraft_skin_selections WHERE minecraft_user_uuid = ?")
		.bind(minecraft_user_id.to_string())
		.fetch_optional(&mut *db.acquire().await?)
		.await?;
        if let Some(selection) = selection {
            let texture_key: Option<String> =
                selection.try_get("texture_key")?;
            let variant: Option<String> = selection.try_get("variant")?;
            let (Some(texture_key), Some(variant)) = (texture_key, variant)
            else {
                return Ok(None);
            };
            let variant = match variant.as_str() {
                "SLIM" => MinecraftSkinVariant::Slim,
                "CLASSIC" => MinecraftSkinVariant::Classic,
                _ => MinecraftSkinVariant::Unknown,
            };
            return Ok(Some(Self {
                texture_key,
                variant,
                cape_id: None,
            }));
        }

        let row = sqlx::query("SELECT texture_key, variant, cape_id FROM custom_minecraft_skins WHERE minecraft_user_uuid = ? ORDER BY rowid DESC LIMIT 1")
		.bind(minecraft_user_id.to_string())
		.fetch_optional(&mut *db.acquire().await?)
		.await?;

        row.map(|row| {
            let variant: String = row.try_get("variant")?;
            let cape_id: Option<String> = row.try_get("cape_id")?;
            Ok(Self {
                texture_key: row.try_get("texture_key")?,
                variant: match variant.as_str() {
                    "SLIM" => MinecraftSkinVariant::Slim,
                    "CLASSIC" => MinecraftSkinVariant::Classic,
                    _ => MinecraftSkinVariant::Unknown,
                },
                cape_id: cape_id.and_then(|id| Uuid::parse_str(&id).ok()),
            })
        })
        .transpose()
    }

    pub async fn save_offline_copy(
        user: Uuid,
        texture_key: &str,
        texture: &[u8],
        variant: MinecraftSkinVariant,
        db: &sqlx::SqlitePool,
    ) -> crate::Result<()> {
        let mut transaction = db.begin().await?;
        // Accounts without an explicit selection use the newest wardrobe row.
        // Pin that selection (including the default skin) before inserting.
        sqlx::query(
            "INSERT OR IGNORE INTO offline_minecraft_skin_selections
             (minecraft_user_uuid, texture_key, variant)
             SELECT ?1, previous.texture_key, previous.variant
             FROM (SELECT ?1 AS user_id)
             LEFT JOIN custom_minecraft_skins AS previous ON previous.rowid = (
                 SELECT rowid FROM custom_minecraft_skins
                 WHERE minecraft_user_uuid = ?1 ORDER BY rowid DESC LIMIT 1
             )",
        )
        .bind(user.to_string())
        .execute(&mut *transaction)
        .await?;
        Self::insert(
            user,
            texture_key,
            texture,
            variant,
            None,
            &mut transaction,
        )
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn reconcile_texture_key(
        &self,
        user: Uuid,
        server_key: &str,
        db: &sqlx::SqlitePool,
    ) -> crate::Result<()> {
        if self.texture_key == server_key {
            return Ok(());
        }
        let mut transaction = db.begin().await?;
        // A texture may be shared across accounts, variants or capes.
        let texture = sqlx::query_scalar::<_, Vec<u8>>(
            "SELECT texture FROM custom_minecraft_skins
             JOIN custom_minecraft_skin_textures USING (texture_key)
             WHERE minecraft_user_uuid = ? AND texture_key = ?
               AND variant = ? AND cape_id IS ?",
        )
        .bind(user.as_hyphenated())
        .bind(&self.texture_key)
        .bind(self.variant)
        .bind(self.cape_id.map(|id| id.hyphenated()))
        .fetch_optional(&mut *transaction)
        .await?;
        if let Some(texture) = texture {
            Self::insert(
                user,
                server_key,
                &texture,
                self.variant,
                self.cape_id,
                &mut transaction,
            )
            .await?;
            self.delete(user, &mut transaction).await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    pub async fn add(
        minecraft_user_id: Uuid,
        texture_key: &str,
        texture: &[u8],
        variant: MinecraftSkinVariant,
        cape_id: Option<Uuid>,
        db: &sqlx::SqlitePool,
    ) -> crate::Result<()> {
        let mut transaction = db.begin().await?;
        Self::insert(
            minecraft_user_id,
            texture_key,
            texture,
            variant,
            cape_id,
            &mut transaction,
        )
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    async fn insert(
        minecraft_user_id: Uuid,
        texture_key: &str,
        texture: &[u8],
        variant: MinecraftSkinVariant,
        cape_id: Option<Uuid>,
        db: &mut sqlx::SqliteConnection,
    ) -> crate::Result<()> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();
        let cape_id = cape_id.map(|id| id.hyphenated());

        // REPLACE deletes the old blob and cascades to other wardrobe entries.
        sqlx::query(
            "INSERT INTO custom_minecraft_skin_textures (texture_key, texture)
             VALUES (?, ?) ON CONFLICT(texture_key) DO NOTHING",
        )
        .bind(texture_key)
        .bind(texture)
        .execute(&mut *db)
        .await?;

        // SQLite considers NULL cape IDs distinct in a composite primary key.
        sqlx::query(
            "INSERT INTO custom_minecraft_skins (minecraft_user_uuid, texture_key, variant, cape_id)
             SELECT ?1, ?2, ?3, ?4 WHERE NOT EXISTS (
                 SELECT 1 FROM custom_minecraft_skins
                 WHERE minecraft_user_uuid = ?1 AND texture_key = ?2 AND variant = ?3 AND cape_id IS ?4
             )",
        )
        .bind(minecraft_user_id)
        .bind(texture_key)
        .bind(variant)
        .bind(cape_id)
        .execute(&mut *db)
        .await?;

        Ok(())
    }

    pub async fn get_many(
        minecraft_user_id: Uuid,
        offset: u32,
        count: u32,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite>,
    ) -> crate::Result<impl Stream<Item = Self>> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();

        Ok(stream::iter(sqlx::query!(
            "SELECT texture_key, variant AS 'variant: MinecraftSkinVariant', cape_id AS 'cape_id: Hyphenated' \
            FROM custom_minecraft_skins \
            WHERE minecraft_user_uuid = ? \
            ORDER BY rowid ASC \
            LIMIT ? OFFSET ?",
            minecraft_user_id, count, offset
        )
        .fetch_all(&mut *db.acquire().await?)
        .await?)
        .map(|row| Self {
            texture_key: row.texture_key,
            variant: row.variant,
            cape_id: row.cape_id.map(Uuid::from),
        }))
    }

    pub async fn get_all(
        minecraft_user_id: Uuid,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite>,
    ) -> crate::Result<impl Stream<Item = Self>> {
        // Limit ourselves to 2048 skins, so that memory usage even when storing base64
        // PNG data of a 64x64 texture with random pixels stays around ~150 MiB
        Self::get_many(minecraft_user_id, 0, 2048, db).await
    }

    pub async fn texture_blob(
        &self,
        db: impl sqlx::Acquire<'_, Database = sqlx::Sqlite>,
    ) -> crate::Result<Vec<u8>> {
        Ok(sqlx::query_scalar!(
            "SELECT texture FROM custom_minecraft_skin_textures WHERE texture_key = ?",
            self.texture_key
        )
        .fetch_one(&mut *db.acquire().await?)
        .await?)
    }

    pub async fn remove(
        &self,
        minecraft_user_id: Uuid,
        db: &sqlx::SqlitePool,
    ) -> crate::Result<()> {
        self.delete(minecraft_user_id, &mut *db.acquire().await?)
            .await
    }

    async fn delete(
        &self,
        minecraft_user_id: Uuid,
        db: &mut sqlx::SqliteConnection,
    ) -> crate::Result<()> {
        let minecraft_user_id = minecraft_user_id.as_hyphenated();
        let cape_id = self.cape_id.map(|id| id.hyphenated());

        sqlx::query!(
            "DELETE FROM custom_minecraft_skins \
            WHERE minecraft_user_uuid = ? AND texture_key = ? AND variant = ? AND cape_id IS ?",
            minecraft_user_id, self.texture_key, self.variant, cape_id
        )
        .execute(db)
        .await?;

        Ok(())
    }
}

#[cfg(test)]
mod offline_skin_tests {
    use super::*;
    use sha2::{Digest, Sha256};

    async fn test_pool() -> sqlx::SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn wardrobe_save_preserves_default_and_legacy_offline_selections() {
        let pool = test_pool().await;
        let user = crate::state::offline_auth("NewPlayer", &pool)
            .await
            .unwrap()
            .offline_profile
            .id;
        let legacy = crate::state::offline_auth("OldPlayer", &pool)
            .await
            .unwrap()
            .offline_profile
            .id;
        let classic = MinecraftSkinVariant::Classic;
        let slim = MinecraftSkinVariant::Slim;
        CustomMinecraftSkin::add(legacy, "old", b"old", classic, None, &pool)
            .await
            .unwrap();

        for id in [user, legacy] {
            CustomMinecraftSkin::save_offline_copy(
                id, "new", b"new", slim, &pool,
            )
            .await
            .unwrap();
            let skins = CustomMinecraftSkin::get_all(id, &pool)
                .await
                .unwrap()
                .collect::<Vec<_>>()
                .await;
            assert!(skins.iter().any(|skin| skin.texture_key == "new"));
        }
        assert!(
            CustomMinecraftSkin::get_active(user, &pool)
                .await
                .unwrap()
                .is_none()
        );
        let selected = CustomMinecraftSkin::get_active(legacy, &pool)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(selected.texture_key, "old");
        assert_eq!(selected.variant, classic);
        assert_eq!(selected.texture_blob(&pool).await.unwrap(), b"old");

        CustomMinecraftSkin::add(user, "old", b"old", classic, None, &pool)
            .await
            .unwrap();
        selected.set_active(user, &pool).await.unwrap();
        CustomMinecraftSkin::save_offline_copy(
            user, "another", b"another", slim, &pool,
        )
        .await
        .unwrap();
        assert_eq!(
            CustomMinecraftSkin::get_active(user, &pool)
                .await
                .unwrap()
                .unwrap()
                .texture_key,
            "old"
        );
    }

    #[tokio::test]
    async fn equipping_a_saved_copy_reconciles_only_its_wardrobe_entry() {
        let pool = test_pool().await;
        let user = crate::state::offline_auth("Player", &pool)
            .await
            .unwrap()
            .offline_profile
            .id;
        let other = crate::state::offline_auth("Other", &pool)
            .await
            .unwrap()
            .offline_profile
            .id;
        let classic = MinecraftSkinVariant::Classic;
        let slim = MinecraftSkinVariant::Slim;
        let cape = Some(Uuid::new_v4());
        for (id, variant, cape_id) in [
            (user, classic, None),
            (user, slim, None),
            (user, classic, cape),
            (other, classic, None),
        ] {
            CustomMinecraftSkin::add(
                id, "local", b"png", variant, cape_id, &pool,
            )
            .await
            .unwrap();
        }
        let skin = CustomMinecraftSkin {
            texture_key: "local".into(),
            variant: classic,
            cape_id: None,
        };
        for _ in 0..2 {
            skin.reconcile_texture_key(user, "server", &pool)
                .await
                .unwrap();
        }
        let skins = CustomMinecraftSkin::get_all(user, &pool)
            .await
            .unwrap()
            .collect::<Vec<_>>()
            .await;
        assert_eq!(skins.len(), 3);
        assert_eq!(
            skins.iter().filter(|s| s.texture_key == "server").count(),
            1
        );
        assert!(
            skins
                .iter()
                .any(|s| s.texture_key == "local" && s.variant == slim)
        );
        assert!(
            skins
                .iter()
                .any(|s| s.texture_key == "local" && s.cape_id == cape)
        );
        for entry in &skins {
            assert_eq!(entry.texture_blob(&pool).await.unwrap(), b"png");
        }
        let other_skins = CustomMinecraftSkin::get_all(other, &pool)
            .await
            .unwrap()
            .collect::<Vec<_>>()
            .await;
        assert_eq!(other_skins.len(), 1);
        assert_eq!(other_skins[0].texture_key, "local");

        // A second local save may already have a counterpart on the server.
        CustomMinecraftSkin::add(user, "local", b"png", classic, None, &pool)
            .await
            .unwrap();
        skin.reconcile_texture_key(user, "server", &pool)
            .await
            .unwrap();
        assert_eq!(
            CustomMinecraftSkin::get_all(user, &pool)
                .await
                .unwrap()
                .collect::<Vec<_>>()
                .await
                .len(),
            3
        );
    }

    #[tokio::test]
    async fn painted_png_can_be_saved_and_selected_for_offline_account() {
        let pool = test_pool().await;
        // Exercise the real offline account constructor as well as the skin SQL.
        let credentials = crate::state::offline_auth("SkinFixture", &pool)
            .await
            .unwrap();
        let user = credentials.offline_profile.id;
        let mut pixels = vec![0_u8; 64 * 64 * 4];
        pixels[0..4].copy_from_slice(&[125, 40, 220, 255]);
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, 64, 64);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&pixels).unwrap();
        }
        let key = format!("{:x}", Sha256::digest(&png));
        for variant in
            [MinecraftSkinVariant::Classic, MinecraftSkinVariant::Slim]
        {
            CustomMinecraftSkin::add(user, &key, &png, variant, None, &pool)
                .await
                .unwrap();
            let skin = CustomMinecraftSkin {
                texture_key: key.clone(),
                variant,
                cape_id: None,
            };
            skin.set_active(user, &pool).await.unwrap();
            let active = CustomMinecraftSkin::get_active(user, &pool)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(active.texture_key, key);
            assert_eq!(active.variant, variant);
            assert_eq!(active.texture_blob(&pool).await.unwrap(), png);
        }
        assert!(
            CustomMinecraftSkin::get_active(Uuid::new_v4(), &pool)
                .await
                .unwrap()
                .is_none()
        );
    }
}
