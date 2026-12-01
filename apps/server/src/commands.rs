use std::path::Path;

use crate::db::{self, Db};
use crate::{Config, ServerError, auth};

fn database_error(err: db::DbError) -> ServerError {
    ServerError::Database(err.to_string())
}

pub async fn open_database(config: &Config) -> Result<Db, ServerError> {
    Db::open(&config.database_path())
        .await
        .map_err(database_error)
}

pub async fn migrate(config: &Config) -> Result<(), ServerError> {
    open_database(config).await?.close().await;
    Ok(())
}

pub async fn backup(config: &Config, path: &Path) -> Result<(), ServerError> {
    let db = open_database(config).await?;
    let result = db.backup(path).await.map_err(database_error);
    db.close().await;
    result
}

pub async fn reset_password(
    config: &Config,
    username: &str,
    password: &str,
) -> Result<(), ServerError> {
    auth::validate_password(password).map_err(ServerError::Config)?;
    let db = open_database(config).await?;
    let user = db
        .user_by_name(username)
        .await
        .map_err(database_error)?
        .ok_or_else(|| ServerError::Config(format!("user \"{username}\" does not exist")))?;
    let password = password.to_owned();
    let hash = tokio::task::spawn_blocking(move || auth::hash_password(&password))
        .await
        .map_err(|err| ServerError::Config(err.to_string()))?
        .map_err(ServerError::Config)?;
    db.set_password(user.id, &hash)
        .await
        .map_err(database_error)?;
    db.close().await;
    Ok(())
}
