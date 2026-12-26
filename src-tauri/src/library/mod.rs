//! What is kept on this machine: the database, files, downloads, backups, imports.

pub(crate) mod auto_backup;
pub(crate) mod backup;
pub(crate) mod blocked;
pub(crate) mod db;
pub(crate) mod download;
pub(crate) mod import;
pub(crate) mod local;
pub(crate) mod offline;
pub(crate) mod playcache;
pub(crate) mod snapshot;
pub(crate) mod spotify;
pub(crate) mod stats;
pub(crate) mod thumbcache;
