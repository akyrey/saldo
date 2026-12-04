//! Registering clients and approving authorization requests.

use super::{
    AuthorizeRequest, CODE_LIFETIME, ClientView, MAX_CLIENTS, MAX_REDIRECT_URIS, NewClient,
    OAuthError, UNUSED_CLIENT_AGE, check_redirect_uri, check_scope, client_name, is_challenge,
};
use crate::clock::{format_timestamp, new_id};
use crate::ctx::HouseholdCtx;
use crate::identity::IdentityService;
use crate::identity::secrets::{hash_token, new_token};

impl IdentityService {
    /// Dynamic Client Registration (RFC 7591). Anyone may register, so the
    /// number of clients is capped and unused ones are cleared away.
    pub async fn register_client(&self, input: NewClient) -> Result<ClientView, OAuthError> {
        let name = client_name(input.name.as_deref())?;
        if input.redirect_uris.is_empty() || input.redirect_uris.len() > MAX_REDIRECT_URIS {
            return Err(OAuthError::InvalidRedirectUri(
                "between 1 and 10 redirect_uris are needed".into(),
            ));
        }
        for uri in &input.redirect_uris {
            check_redirect_uri(uri)?;
        }
        let now = self.clock.now();
        self.forget_unused_clients(now).await?;
        let count = sqlx::query_scalar!("SELECT COUNT(*) FROM oauth_clients")
            .fetch_one(&self.pool)
            .await?;
        if count >= MAX_CLIENTS {
            return Err(OAuthError::TooManyClients);
        }
        let id = new_id(&*self.clock).to_string();
        let uris = serde_json::to_string(&input.redirect_uris)
            .map_err(|e| crate::error::AppError::Internal(e.to_string()))?;
        let created_at = format_timestamp(now);
        sqlx::query!(
            "INSERT INTO oauth_clients (id, name, redirect_uris, created_at) VALUES (?, ?, ?, ?)",
            id,
            name,
            uris,
            created_at,
        )
        .execute(&self.pool)
        .await?;
        Ok(ClientView {
            client_id: id,
            name,
            redirect_uris: input.redirect_uris,
            created_at,
        })
    }

    /// Checks an authorization request and returns the client, for the
    /// consent screen. An error here is shown, never redirected to.
    pub async fn check_authorization(
        &self,
        request: &AuthorizeRequest,
    ) -> Result<ClientView, OAuthError> {
        let client = self.client(&request.client_id).await?;
        if !client.redirect_uris.contains(&request.redirect_uri) {
            return Err(OAuthError::InvalidRedirectUri(
                "redirect_uri is not one the client registered".into(),
            ));
        }
        if request.response_type != "code" {
            return Err(OAuthError::InvalidRequest(
                "response_type must be code".into(),
            ));
        }
        if request.code_challenge_method != "S256" || !is_challenge(&request.code_challenge) {
            return Err(OAuthError::InvalidRequest(
                "a PKCE code_challenge with code_challenge_method S256 is required".into(),
            ));
        }
        check_scope(request.scope.as_deref())?;
        Ok(client)
    }

    /// The member approved: a single-use code for the client to redeem.
    pub async fn approve_authorization(
        &self,
        ctx: &HouseholdCtx,
        request: &AuthorizeRequest,
    ) -> Result<String, OAuthError> {
        self.check_authorization(request).await?;
        let scope = check_scope(request.scope.as_deref())?;
        let code = new_token();
        let code_hash = hash_token(&code);
        let now = self.clock.now();
        let (expires_at, used_at) = (format_timestamp(now + CODE_LIFETIME), format_timestamp(now));
        let (household_id, user_id) = (ctx.household_id.to_string(), ctx.user_id.to_string());
        let mut tx = crate::db::begin(&self.pool).await?;
        sqlx::query!("DELETE FROM oauth_codes WHERE expires_at <= ?", used_at)
            .execute(&mut *tx)
            .await?;
        sqlx::query!(
            "INSERT INTO oauth_codes (code_hash, client_id, household_id, user_id, redirect_uri,
                code_challenge, scope, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            code_hash,
            request.client_id,
            household_id,
            user_id,
            request.redirect_uri,
            request.code_challenge,
            scope,
            expires_at,
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "UPDATE oauth_clients SET last_used_at = ? WHERE id = ?",
            used_at,
            request.client_id
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await.map_err(crate::error::AppError::from)?;
        Ok(code)
    }

    /// Deletes expired grants, then clients without a grant that nobody
    /// used for [`UNUSED_CLIENT_AGE`]: never approved, or disconnected.
    async fn forget_unused_clients(
        &self,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), OAuthError> {
        let (now_text, stale) = (
            format_timestamp(now),
            format_timestamp(now - UNUSED_CLIENT_AGE),
        );
        sqlx::query!(
            "DELETE FROM oauth_grants WHERE refresh_expires_at <= ?",
            now_text
        )
        .execute(&self.pool)
        .await?;
        sqlx::query!(
            "DELETE FROM oauth_clients
             WHERE COALESCE(last_used_at, created_at) < ?
               AND NOT EXISTS (SELECT 1 FROM oauth_grants g WHERE g.client_id = oauth_clients.id)",
            stale
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(super) async fn client(&self, client_id: &str) -> Result<ClientView, OAuthError> {
        let row = sqlx::query!(
            "SELECT id, name, redirect_uris, created_at FROM oauth_clients WHERE id = ?",
            client_id
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or(OAuthError::InvalidClient)?;
        let redirect_uris: Vec<String> = serde_json::from_str(&row.redirect_uris)
            .map_err(|e| crate::error::AppError::Internal(e.to_string()))?;
        Ok(ClientView {
            client_id: row.id,
            name: row.name,
            redirect_uris,
            created_at: row.created_at,
        })
    }
}
