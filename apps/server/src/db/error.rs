use std::fmt;

#[derive(Debug)]
pub enum DbError {
    Conflict(&'static str),
    NotFound(&'static str),
    Sqlx(sqlx::Error),
    Migrate(sqlx::migrate::MigrateError),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Conflict(what) => write!(f, "already exists: {what}"),
            DbError::NotFound(what) => write!(f, "not found: {what}"),
            DbError::Sqlx(err) => write!(f, "database error: {err}"),
            DbError::Migrate(err) => write!(f, "migration error: {err}"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<sqlx::Error> for DbError {
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db) = &err
            && db.is_unique_violation()
        {
            return DbError::Conflict("duplicate record");
        }
        DbError::Sqlx(err)
    }
}

impl DbError {
    pub(super) fn username_taken(err: sqlx::Error) -> Self {
        match DbError::from(err) {
            DbError::Conflict(_) => DbError::Conflict("username"),
            other => other,
        }
    }
}

pub type DbResult<T> = Result<T, DbError>;
