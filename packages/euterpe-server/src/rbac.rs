//! Role-based access control.
//!
//! Accounts carry roles and roles carry permissions; the routes check
//! permissions, never role names. The catalogue of permissions and the built-in
//! roles are defined in code, so a permission that the backend does not know
//! can never be granted by accident. Non-built-in roles may be added later
//! without a schema change, but their permissions are still restricted to the
//! catalogue in [`PERMISSIONS`].

use rusqlite::{params, Connection, OptionalExtension};

use crate::config::now_ms;
use crate::error::{ApiError, ApiResult};

/// View aggregated analytics in the internal dashboard.
pub const PERM_ANALYTICS_READ: &str = "analytics.read";
/// Administer analytics (health, retention maintenance).
pub const PERM_ANALYTICS_MANAGE: &str = "analytics.manage";
/// Assign and revoke roles.
pub const PERM_ROLES_MANAGE: &str = "roles.manage";

/// Every permission the backend knows. A grant outside this set is rejected.
pub const PERMISSIONS: &[&str] = &[PERM_ANALYTICS_READ, PERM_ANALYTICS_MANAGE, PERM_ROLES_MANAGE];

/// The role every account holds implicitly; it grants no permission.
pub const ROLE_USER: &str = "user";
/// Full administrator.
pub const ROLE_ADMIN: &str = "admin";
/// Read-only access to aggregated analytics.
pub const ROLE_ANALYST: &str = "analyst";

/// A permission a route can require, used as the type parameter of the
/// permission extractor in the route layer.
pub trait Permission {
    /// The permission key checked against the account's effective permissions.
    const KEY: &'static str;
}

/// A built-in role definition.
pub struct BuiltinRole {
    /// Stable role id.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Human readable description.
    pub description: &'static str,
    /// Permissions granted by the role.
    pub permissions: &'static [&'static str],
}

/// The built-in roles seeded on start-up.
pub const BUILTIN_ROLES: &[BuiltinRole] = &[
    BuiltinRole {
        id: ROLE_USER,
        name: "User",
        description: "Standard EUTERPE account.",
        permissions: &[],
    },
    BuiltinRole {
        id: ROLE_ANALYST,
        name: "Analyst",
        description: "Read-only access to aggregated analytics.",
        permissions: &[PERM_ANALYTICS_READ],
    },
    BuiltinRole {
        id: ROLE_ADMIN,
        name: "Administrator",
        description: "Full administrative access.",
        permissions: &[PERM_ANALYTICS_READ, PERM_ANALYTICS_MANAGE, PERM_ROLES_MANAGE],
    },
];

/// A role with its permissions, as returned to clients.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    /// Role id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Human readable description.
    pub description: String,
    /// Granted permission keys.
    pub permissions: Vec<String>,
}

/// Insert the built-in roles and their permissions when absent.
pub fn seed_roles(conn: &Connection) -> ApiResult<()> {
    for role in BUILTIN_ROLES {
        conn.execute(
            "INSERT OR IGNORE INTO roles (id, name, description, built_in, created_at)
             VALUES (?1, ?2, ?3, 1, ?4)",
            params![role.id, role.name, role.description, now_ms()],
        )?;
        for permission in role.permissions {
            conn.execute(
                "INSERT OR IGNORE INTO role_permissions (role_id, permission) VALUES (?1, ?2)",
                params![role.id, permission],
            )?;
        }
    }
    Ok(())
}

/// List every role with its permissions, built-ins first.
pub fn list_roles(conn: &Connection) -> ApiResult<Vec<Role>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, description FROM roles ORDER BY built_in DESC, name ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut roles = Vec::new();
    for row in rows {
        let (id, name, description) = row?;
        let permissions = role_permissions(conn, &id)?;
        roles.push(Role {
            id,
            name,
            description,
            permissions,
        });
    }
    Ok(roles)
}

/// The permission keys assigned to one role.
pub fn role_permissions(conn: &Connection, role_id: &str) -> ApiResult<Vec<String>> {
    let mut stmt =
        conn.prepare("SELECT permission FROM role_permissions WHERE role_id = ?1 ORDER BY permission ASC")?;
    let rows = stmt.query_map([role_id], |row| row.get::<_, String>(0))?;
    let mut permissions = Vec::new();
    for row in rows {
        permissions.push(row?);
    }
    Ok(permissions)
}

/// Whether a role id exists.
pub fn role_exists(conn: &Connection, role_id: &str) -> ApiResult<bool> {
    let found: Option<String> = conn
        .query_row("SELECT id FROM roles WHERE id = ?1", [role_id], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(found.is_some())
}

/// The role ids granted to an account, alphabetically.
pub fn roles_for_user(conn: &Connection, user_id: &str) -> ApiResult<Vec<String>> {
    let mut stmt =
        conn.prepare("SELECT role_id FROM user_roles WHERE user_id = ?1 ORDER BY role_id ASC")?;
    let rows = stmt.query_map([user_id], |row| row.get::<_, String>(0))?;
    let mut roles = Vec::new();
    for row in rows {
        roles.push(row?);
    }
    Ok(roles)
}

/// The effective permissions of an account (the union across its roles).
pub fn permissions_for_user(conn: &Connection, user_id: &str) -> ApiResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT rp.permission
         FROM user_roles ur
         JOIN role_permissions rp ON rp.role_id = ur.role_id
         WHERE ur.user_id = ?1
         ORDER BY rp.permission ASC",
    )?;
    let rows = stmt.query_map([user_id], |row| row.get::<_, String>(0))?;
    let mut permissions = Vec::new();
    for row in rows {
        permissions.push(row?);
    }
    Ok(permissions)
}

/// Whether an account holds a permission.
pub fn has_permission(conn: &Connection, user_id: &str, permission: &str) -> ApiResult<bool> {
    let found: Option<String> = conn
        .query_row(
            "SELECT rp.permission
             FROM user_roles ur
             JOIN role_permissions rp ON rp.role_id = ur.role_id
             WHERE ur.user_id = ?1 AND rp.permission = ?2
             LIMIT 1",
            params![user_id, permission],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

/// Reject the call unless the account holds the permission.
pub fn ensure(conn: &Connection, user_id: &str, permission: &str) -> ApiResult<()> {
    if has_permission(conn, user_id, permission)? {
        Ok(())
    } else {
        Err(ApiError::Forbidden(format!(
            "missing permission '{permission}'"
        )))
    }
}

/// Grant a role to an account. Idempotent.
pub fn grant_role(conn: &Connection, user_id: &str, role_id: &str) -> ApiResult<()> {
    if !role_exists(conn, role_id)? {
        return Err(ApiError::NotFound(format!("role '{role_id}'")));
    }
    conn.execute(
        "INSERT OR IGNORE INTO user_roles (user_id, role_id, granted_at) VALUES (?1, ?2, ?3)",
        params![user_id, role_id, now_ms()],
    )?;
    Ok(())
}

/// Revoke a role from an account. Idempotent.
pub fn revoke_role(conn: &Connection, user_id: &str, role_id: &str) -> ApiResult<()> {
    conn.execute(
        "DELETE FROM user_roles WHERE user_id = ?1 AND role_id = ?2",
        params![user_id, role_id],
    )?;
    Ok(())
}

/// Parse the comma-separated `EUTERPE_ADMIN_EMAILS` value into normalised,
/// non-empty addresses.
pub fn parse_admin_emails(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|email| email.trim().to_ascii_lowercase())
        .filter(|email| !email.is_empty())
        .collect()
}

/// Grant the admin role to an account when its e-mail is listed in
/// `EUTERPE_ADMIN_EMAILS`. This is the only bootstrap path for the first
/// administrator: an operator sets the variable and signs the account in.
pub fn bootstrap_admin(conn: &Connection, user_id: &str, email: &str, admins: &[String]) -> ApiResult<bool> {
    if admins.iter().any(|candidate| candidate == &email.to_ascii_lowercase()) {
        grant_role(conn, user_id, ROLE_ADMIN)?;
        return Ok(true);
    }
    Ok(false)
}

/// Grant the admin role when the environment lists the account's e-mail.
pub fn bootstrap_env_admin(conn: &Connection, user_id: &str, email: &str) -> ApiResult<bool> {
    let admins = std::env::var("EUTERPE_ADMIN_EMAILS")
        .map(|raw| parse_admin_emails(&raw))
        .unwrap_or_default();
    bootstrap_admin(conn, user_id, email, &admins)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn test_db() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.with(seed_roles).unwrap();
        db
    }

    fn make_user(db: &Db, email: &str) -> String {
        db.with(|conn| crate::store::create_user(conn, email, "hash", "Test"))
            .unwrap()
            .id
    }

    #[test]
    fn account_starts_without_permissions() {
        let db = test_db();
        let user = make_user(&db, "user@example.com");
        let permissions = db.with(|conn| permissions_for_user(conn, &user)).unwrap();
        assert!(permissions.is_empty());
        assert!(db
            .with(|conn| ensure(conn, &user, PERM_ANALYTICS_READ))
            .is_err());
    }

    #[test]
    fn admin_role_grants_every_permission() {
        let db = test_db();
        let user = make_user(&db, "admin@example.com");
        db.with(|conn| grant_role(conn, &user, ROLE_ADMIN)).unwrap();
        for permission in PERMISSIONS {
            assert!(db
                .with(|conn| has_permission(conn, &user, permission))
                .unwrap());
        }
    }

    #[test]
    fn analyst_can_read_but_not_manage() {
        let db = test_db();
        let user = make_user(&db, "analyst@example.com");
        db.with(|conn| grant_role(conn, &user, ROLE_ANALYST)).unwrap();
        assert!(db
            .with(|conn| ensure(conn, &user, PERM_ANALYTICS_READ))
            .is_ok());
        assert!(db
            .with(|conn| ensure(conn, &user, PERM_ROLES_MANAGE))
            .is_err());
    }

    #[test]
    fn unknown_role_is_rejected() {
        let db = test_db();
        let user = make_user(&db, "user@example.com");
        let result = db.with(|conn| grant_role(conn, &user, "ghost"));
        assert!(matches!(result, Err(ApiError::NotFound(_))));
    }

    #[test]
    fn revoke_removes_permissions() {
        let db = test_db();
        let user = make_user(&db, "admin@example.com");
        db.with(|conn| grant_role(conn, &user, ROLE_ADMIN)).unwrap();
        db.with(|conn| revoke_role(conn, &user, ROLE_ADMIN)).unwrap();
        assert!(db
            .with(|conn| ensure(conn, &user, PERM_ANALYTICS_READ))
            .is_err());
    }

    #[test]
    fn env_admin_emails_are_parsed_and_matched() {
        let admins = parse_admin_emails(" Ops@Example.com , ,admin@example.com");
        assert_eq!(admins, vec!["ops@example.com", "admin@example.com"]);

        let db = test_db();
        let user = make_user(&db, "ops@example.com");
        let granted = db
            .with(|conn| bootstrap_admin(conn, &user, "ops@example.com", &admins))
            .unwrap();
        assert!(granted);
        assert!(db
            .with(|conn| ensure(conn, &user, PERM_ROLES_MANAGE))
            .is_ok());
    }

    #[test]
    fn non_listed_email_is_not_promoted() {
        let db = test_db();
        let user = make_user(&db, "someone@example.com");
        let granted = db
            .with(|conn| bootstrap_admin(conn, &user, "someone@example.com", &["admin@example.com".to_string()]))
            .unwrap();
        assert!(!granted);
        assert_eq!(
            db.with(|conn| roles_for_user(conn, &user)).unwrap(),
            Vec::<String>::new()
        );
    }
}
