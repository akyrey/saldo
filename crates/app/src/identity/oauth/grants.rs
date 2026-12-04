//! Redeeming codes, refreshing tokens, checking access tokens, and the
//! member's list of connected apps.

use chrono::{DateTime, Utc};

use super::{ACCESS_LIFETIME, GrantView, OAuthError, REFRESH_LIFETIME, challenge_of, is_verifier};
use crate::clock::{format_timestamp, new_id};
use crate::ctx::{HouseholdCtx, Role};
use crate::error::{AppError, parse_stored};
use crate::identity::secrets::{hash_token, new_token};
use crate::identity::{Authenticated, IdentityService};

/// What the token endpoint returns; the tokens are shown once.
#[derive(Debug, Clone)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub scope: String,
}

impl IdentityService {
    /// The `authorization_code` grant: the code is used up whatever happens,
    /// then client, redirect URI and PKCE verifier must all match.
    pub async fn exchange_code(
        &self,
        client_id: &str,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
    ) -> Result<TokenSet, OAuthError> {
        let invalid = || OAuthError::InvalidGrant("the code is unknown, used or expired".into());
        let code_hash = hash_token(code);
        let now = self.clock.now();
        let mut tx = crate::db::begin(&self.pool).await?;
        let row = sqlx::query!(
            "DELETE FROM oauth_codes WHERE code_hash = ?
             RETURNING client_id, household_id, user_id, redirect_uri, code_challenge, scope, expires_at",
            code_hash
        )
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await.map_err(AppError::from)?;
        let row = row.ok_or_else(invalid)?;
        let expires_at: DateTime<Utc> = parse_stored(&row.expires_at)?;
        if expires_at <= now || row.client_id != client_id || row.redirect_uri != redirect_uri {
            return Err(invalid());
        }
        if !is_verifier(verifier) || challenge_of(verifier) != row.code_challenge {
            return Err(OAuthError::InvalidGrant(
                "code_verifier does not match".into(),
            ));
        }
        let member = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM household_members WHERE household_id = ? AND user_id = ?",
            row.household_id,
            row.user_id
        )
        .fetch_one(&self.pool)
        .await?;
        if member == 0 {
            return Err(invalid());
        }
        let (access, refresh) = (new_token(), new_token());
        let (access_hash, refresh_hash) = (hash_token(&access), hash_token(&refresh));
        let id = new_id(&*self.clock).to_string();
        let (created_at, access_expires, refresh_expires) = (
            format_timestamp(now),
            format_timestamp(now + ACCESS_LIFETIME),
            format_timestamp(now + REFRESH_LIFETIME),
        );
        sqlx::query!(
            "INSERT INTO oauth_grants (id, household_id, user_id, client_id, scope, access_token_hash,
                access_expires_at, refresh_token_hash, refresh_expires_at, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            id, row.household_id, row.user_id, client_id, row.scope, access_hash,
            access_expires, refresh_hash, refresh_expires, created_at,
        )
        .execute(&self.pool)
        .await?;
        Ok(token_set(access, refresh, row.scope))
    }

    /// The `refresh_token` grant: both tokens are replaced (rotation), so a
    /// refresh token works once.
    pub async fn refresh_grant(
        &self,
        client_id: &str,
        refresh_token: &str,
    ) -> Result<TokenSet, OAuthError> {
        let invalid = || OAuthError::InvalidGrant("the refresh token is unknown or expired".into());
        let old_hash = hash_token(refresh_token);
        let now = self.clock.now();
        let (access, refresh) = (new_token(), new_token());
        let (access_hash, refresh_hash) = (hash_token(&access), hash_token(&refresh));
        let (now_text, access_expires, refresh_expires) = (
            format_timestamp(now),
            format_timestamp(now + ACCESS_LIFETIME),
            format_timestamp(now + REFRESH_LIFETIME),
        );
        let scope = sqlx::query_scalar!(
            "UPDATE oauth_grants
             SET access_token_hash = ?, access_expires_at = ?, refresh_token_hash = ?,
                 refresh_expires_at = ?, last_used_at = ?
             WHERE refresh_token_hash = ? AND client_id = ? AND refresh_expires_at > ?
               AND EXISTS (SELECT 1 FROM household_members m
                           WHERE m.household_id = oauth_grants.household_id
                             AND m.user_id = oauth_grants.user_id)
             RETURNING scope",
            access_hash,
            access_expires,
            refresh_hash,
            refresh_expires,
            now_text,
            old_hash,
            client_id,
            now_text,
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(invalid)?;
        Ok(token_set(access, refresh, scope))
    }

    /// Resolves an OAuth access token. Only the MCP endpoint calls this: the
    /// rest of the API never accepts these tokens.
    pub async fn authenticate_oauth(&self, token: &str) -> Result<Authenticated, AppError> {
        let token_hash = hash_token(token);
        let now = format_timestamp(self.clock.now());
        let row = sqlx::query!(
            "SELECT g.id, g.household_id, g.user_id, m.role FROM oauth_grants g
             JOIN household_members m ON m.household_id = g.household_id AND m.user_id = g.user_id
             WHERE g.access_token_hash = ? AND g.access_expires_at > ?",
            token_hash,
            now
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AppError::Unauthorized)?;
        sqlx::query!(
            "UPDATE oauth_grants SET last_used_at = ? WHERE id = ?",
            now,
            row.id
        )
        .execute(&self.pool)
        .await?;
        Ok(Authenticated {
            ctx: HouseholdCtx {
                household_id: parse_stored(&row.household_id)?,
                user_id: parse_stored(&row.user_id)?,
                role: Role::parse(&row.role)?,
            },
            session_id: row.id,
            is_token: true,
        })
    }

    /// The caller's connected apps, newest first.
    pub async fn list_grants(&self, ctx: &HouseholdCtx) -> Result<Vec<GrantView>, AppError> {
        let (household_id, user_id) = (ctx.household_id.to_string(), ctx.user_id.to_string());
        let now = format_timestamp(self.clock.now());
        let rows = sqlx::query!(
            "SELECT g.id, c.name, g.scope, g.created_at, g.last_used_at
             FROM oauth_grants g JOIN oauth_clients c ON c.id = g.client_id
             WHERE g.household_id = ? AND g.user_id = ? AND g.refresh_expires_at > ?
             ORDER BY g.created_at DESC, g.id DESC",
            household_id,
            user_id,
            now
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| GrantView {
                id: r.id,
                client_name: r.name,
                scope: r.scope,
                created_at: r.created_at,
                last_used_at: r.last_used_at,
            })
            .collect())
    }

    /// Disconnects one of the caller's apps: its tokens stop working.
    pub async fn revoke_grant(&self, ctx: &HouseholdCtx, id: &str) -> Result<(), AppError> {
        let (household_id, user_id) = (ctx.household_id.to_string(), ctx.user_id.to_string());
        let result = sqlx::query!(
            "DELETE FROM oauth_grants WHERE id = ? AND household_id = ? AND user_id = ?",
            id,
            household_id,
            user_id
        )
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }
}

fn token_set(access_token: String, refresh_token: String, scope: String) -> TokenSet {
    TokenSet {
        access_token,
        refresh_token,
        expires_in: ACCESS_LIFETIME.num_seconds(),
        scope,
    }
}
