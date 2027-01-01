//! Values a statement can spell. Storage and execution belong to the consumer.
use alloc::{format, string::String, vec::Vec};
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Vector(Vec<f32>),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consistency {
    Current,
    Snapshot,
    Exact,
}
impl Consistency {
    pub fn from_str_opt(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "current" => Some(Self::Current),
            "snapshot" => Some(Self::Snapshot),
            "exact" => Some(Self::Exact),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryLayout {
    Entity,
    Time,
    Both,
}
impl HistoryLayout {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "entity" => Some(Self::Entity),
            "time" => Some(Self::Time),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintKind {
    Unique,
    NotNull,
    NodeKey,
    Type(PropertyType),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyType {
    Int,
    Float,
    String,
    Bool,
    Timestamp,
    Blob,
    Binary,
    Geo,
    Map,
    Document,
}
impl PropertyType {
    pub fn from_type_name(name: &str) -> Option<Self> {
        use PropertyType::*;
        match name.to_ascii_uppercase().as_str() {
            "INT" | "INTEGER" | "BIGINT" | "SMALLINT" => Some(Int),
            "FLOAT" | "REAL" | "DOUBLE" => Some(Float),
            "STRING" | "VARCHAR" | "TEXT" => Some(String),
            "BOOLEAN" | "BOOL" => Some(Bool),
            "TIMESTAMP" => Some(Timestamp),
            "BLOB" => Some(Blob),
            "BINARY" => Some(Binary),
            "GEO" | "POINT" => Some(Geo),
            "MAP" => Some(Map),
            "DOCUMENT" => Some(Document),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockCodec {
    None,
    Lz4,
    Zstd(i32),
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NamespaceStorage {
    pub compression: Option<BlockCodec>,
    pub cold_compression: Option<BlockCodec>,
    pub dictionaries: Option<bool>,
}
pub(crate) enum StorageSetting<'a> {
    Text(&'a str),
    Bool(bool),
}
impl NamespaceStorage {
    pub(crate) fn from_settings<'a>(
        items: impl Iterator<Item = (&'a str, StorageSetting<'a>)>,
    ) -> Result<Self, String> {
        let mut settings = Self::default();
        for (key, value) in items {
            let duplicate = || format!("storage setting '{key}' is named twice");
            let name = key.to_ascii_lowercase();
            match (name.as_str(), value) {
                ("compression" | "cold_compression", StorageSetting::Text(text)) => {
                    let slot = if name == "compression" {
                        &mut settings.compression
                    } else {
                        &mut settings.cold_compression
                    };
                    if slot.is_some() {
                        return Err(duplicate());
                    }
                    let lower = text.trim().to_ascii_lowercase();
                    *slot = Some(match lower.as_str() {
                        "none" => BlockCodec::None,
                        "lz4" => BlockCodec::Lz4,
                        "zstd" => BlockCodec::Zstd(3),
                        other => {
                            let raw = other.strip_prefix("zstd:").ok_or_else(|| {
                                format!("'{text}' is not a codec: none, lz4, zstd or zstd:<level>")
                            })?;
                            let level = raw
                                .parse::<i32>()
                                .map_err(|_| format!("'{text}' names no zstd level"))?;
                            if !(-128..=22).contains(&level) {
                                return Err(format!("zstd level {level} is outside -128..=22"));
                            }
                            BlockCodec::Zstd(level)
                        }
                    })
                }
                ("dictionaries", StorageSetting::Bool(flag)) => {
                    if settings.dictionaries.replace(flag).is_some() {
                        return Err(duplicate());
                    }
                }
                ("dictionaries", _) => {
                    return Err("storage setting 'dictionaries' takes true or false".into());
                }
                ("compression" | "cold_compression", _) => {
                    return Err(format!("storage setting '{key}' takes a codec name"));
                }
                _ => {
                    return Err(format!(
                        "'{key}' is not a storage setting: compression, cold_compression, dictionaries"
                    ));
                }
            }
        }
        Ok(settings)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrincipalId {
    pub subject: String,
    pub trust_scope: String,
}
impl PrincipalId {
    pub fn new(subject: &str, trust_scope: &str) -> Result<Self, String> {
        for (part, len) in [
            ("subject", subject.len()),
            ("trust scope", trust_scope.len()),
        ] {
            if !(1..=1024).contains(&len) {
                return Err(format!(
                    "a principal's {part} holds {len} bytes; it must hold 1 to 1024"
                ));
            }
        }
        Ok(Self {
            subject: subject.into(),
            trust_scope: trust_scope.into(),
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamespaceRole {
    Reader,
    Writer,
    Admin,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GranteeName {
    Principal(PrincipalId),
    Role { home: String, name: String },
}
/// Requested actions only. Parsing a principal establishes no identity or rights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessChange {
    Grant {
        namespace: String,
        grantee: GranteeName,
        role: NamespaceRole,
    },
    Revoke {
        namespaces: Vec<String>,
        grantee: GranteeName,
    },
    RevokeGrant {
        namespace: String,
        grantee: GranteeName,
        role: NamespaceRole,
    },
    Transfer {
        namespace: String,
        role: NamespaceRole,
        from: PrincipalId,
        to: PrincipalId,
    },
    DeploymentRights {
        principal: PrincipalId,
        create_namespace: Option<bool>,
        admin: Option<bool>,
    },
    CreateRole {
        home: String,
        name: String,
        eligible: Option<Vec<PrincipalId>>,
        holder: Option<PrincipalId>,
    },
    DropRole {
        home: String,
        name: String,
    },
    RoleEligible {
        home: String,
        name: String,
        eligible: Vec<PrincipalId>,
    },
    GrantRole {
        home: String,
        name: String,
        to: PrincipalId,
    },
    RevokeRole {
        home: String,
        name: String,
        from: PrincipalId,
    },
    TransferRole {
        home: String,
        name: String,
        from: PrincipalId,
        to: PrincipalId,
    },
}
