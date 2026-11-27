use super::*;

async fn read_back(
    api: &Api,
    cid: &str,
    id: i64,
    check: impl Fn(&Playlist) -> bool,
) -> Result<Playlist> {
    let mut last_error = String::new();
    for attempt in 0..6 {
        match api.playlist_metadata(id, cid).await {
            Ok(playlist) if check(&playlist) => return Ok(playlist),
            Ok(_) => last_error = "playlist read-back did not match the requested change".into(),
            Err(error) => last_error = error.to_string(),
        }
        if attempt < 5 {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
    }
    anyhow::bail!("{last_error}")
}

fn contains(playlist: &Playlist, track: i64) -> bool {
    playlist
        .tracks
        .as_ref()
        .is_some_and(|tracks| tracks.iter().any(|item| item.id == track))
}

/// Only the uniquely created private fixture is edited or deleted.
/// Read-back failures never cause the write to be resent.
pub(super) async fn run(
    logger: &Logger,
    api: &Api,
    access: &str,
    cid: &str,
    owner: i64,
    track: i64,
) {
    logger.log("\n--- PRIVATE PLAYLIST WRITE / READ-BACK VERIFICATION ---");
    let title = format!(
        "Wavify API verification {}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let created = run_step(
        logger,
        "Private writes",
        "Create private fixture and obtain its ID",
        || async { api.create_playlist(access, &title, "private", None).await },
    )
    .await;
    let Ok(created) = created else {
        logger.log("SKIP: dependent playlist writes: creation failed; no known fixture to edit or clean up.");
        return;
    };
    let id = created.id;
    logger.log(&format!("Fixture created: playlist ID {id} (private)."));
    let verified = run_step(
        logger,
        "Private writes",
        "Read back fixture ownership, privacy and empty tracks",
        || async {
            read_back(api, cid, id, |playlist| {
                playlist.id == id
                    && playlist.title == title
                    && playlist.visibility() == Some("private")
                    && playlist.user.as_ref().is_some_and(|user| user.id == owner)
                    && playlist.track_count == Some(0)
            })
            .await
        },
    )
    .await;
    if verified.is_ok() {
        let _ = run_step(
            logger,
            "Private writes",
            "Add track and read back membership",
            || async {
                api.add_track_to_playlist(access, id, track).await?;
                read_back(api, cid, id, |playlist| {
                    contains(playlist, track) && playlist.track_count == Some(1)
                })
                .await?;
                Ok(())
            },
        )
        .await;
        let edited = format!("{title} edited");
        let description = "Temporary Wavify API verification\nSecond line";
        let _ = run_step(
            logger,
            "Private writes",
            "Edit metadata and read back title, description, privacy and preserved track",
            || async {
                api.update_playlist_details(access, id, &edited, description, "private")
                    .await?;
                read_back(api, cid, id, |playlist| {
                    playlist.title == edited
                        && playlist.description.as_deref() == Some(description)
                        && playlist.visibility() == Some("private")
                        && contains(playlist, track)
                        && playlist.track_count == Some(1)
                })
                .await?;
                Ok(())
            },
        )
        .await;
        let _ = run_step(
            logger,
            "Private writes",
            "Like own fixture and read back liked-playlist membership",
            || async {
                api.like_playlist(access, owner, id).await?;
                for attempt in 0..6 {
                    if api
                        .my_liked_playlist_ids(access, owner)
                        .await?
                        .contains(&id)
                    {
                        return Ok(());
                    }
                    if attempt < 5 {
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                }
                anyhow::bail!("fixture was not returned in liked-playlist IDs")
            },
        )
        .await;
        let _ = run_step(
            logger,
            "Private writes",
            "Unlike own fixture and verify removal",
            || async {
                api.unlike_playlist(access, owner, id).await?;
                for attempt in 0..6 {
                    if !api
                        .my_liked_playlist_ids(access, owner)
                        .await?
                        .contains(&id)
                    {
                        return Ok(());
                    }
                    if attempt < 5 {
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                }
                anyhow::bail!("fixture remains in liked-playlist IDs")
            },
        )
        .await;
        let _ = run_step(
            logger,
            "Private writes",
            "Remove track and read back empty playlist",
            || async {
                api.remove_track_from_playlist(access, id, track).await?;
                read_back(api, cid, id, |playlist| {
                    !contains(playlist, track) && playlist.track_count == Some(0)
                })
                .await?;
                Ok(())
            },
        )
        .await;
    } else {
        logger.log("SKIP: fixture edits: ownership/privacy could not be verified.");
    }
    // Cleanup runs even when an earlier check fails.
    let cleaned = run_step(
        logger,
        "Private writes",
        "Delete the created fixture and verify HTTP 404",
        || async {
            api.delete_playlist(access, id).await?;
            for attempt in 0..6 {
                match api.playlist_metadata(id, cid).await {
                    Err(error) if error.to_string().contains("HTTP 404") => return Ok(()),
                    Err(error) => return Err(error),
                    Ok(_) => {}
                }
                if attempt < 5 {
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
            anyhow::bail!("fixture remains readable after deletion")
        },
    )
    .await;
    if cleaned.is_err() {
        logger.log(&format!("CLEANUP REQUIRED: temporary private playlist ID {id}; no existing playlist was targeted."));
    }
}
