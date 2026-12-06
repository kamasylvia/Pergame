#![deny(unsafe_code)]

use std::net::SocketAddr;

use axum::Router;
use axum::routing::{delete, get, patch, post, put};
use pergame_rs::{
    AppState, auth, backup, config, db, db_toasty, disk_cache, locks, logger, mcp, oidc, routes,
    storage, target,
};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    logger::init();

    let cfg = config::global();
    let port = cfg.backend_port();

    let pool = match db::connect(cfg).await {
        Ok(p) => p,
        Err(e) => {
            tracing::error!(error = %e, "failed to connect to database");
            std::process::exit(1);
        }
    };

    if let Err(e) = db::migrate(&pool).await {
        tracing::error!(error = %e, "migrations failed");
        std::process::exit(1);
    }
    tracing::info!("migrations applied");

    // Toasty data layer over the same database (schema stays sqlx-owned).
    let toasty_db = match db_toasty::connect(cfg).await {
        Ok(d) => d,
        Err(e) => {
            tracing::error!(error = %e, "failed to initialize toasty");
            std::process::exit(1);
        }
    };

    // S3 storage client (Go exits when unconfigured — parity).
    let storage = match storage::parse_env() {
        Ok(s) => {
            tracing::info!("S3 storage configured");
            Some(s)
        }
        Err(e) => {
            tracing::error!(reason = %e, "S3 storage not configured; aborting");
            std::process::exit(1);
        }
    };

    // OIDC provider discovery (GO OIDC_N_* env parity).
    let oidc_manager = oidc::OidcManager::from_env().await;
    let oidc_manager = if oidc_manager.enabled() {
        Some(std::sync::Arc::new(oidc_manager))
    } else {
        None
    };

    let state = AppState {
        db: pool,
        toasty: toasty_db,
        storage,
        oidc: oidc_manager,
        backups: std::sync::Arc::new(backup::BackupStore::default()),
        locks: locks::WorkspaceLocks::new(),
        disk_cache: disk_cache::DiskCache::from_env().map(std::sync::Arc::new),
        download_flights: std::sync::Arc::new(disk_cache::SingleFlight::default()),
        render_jobs: std::sync::Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new())),
    };
    match &state.disk_cache {
        Some(cache) => {
            // No write can be in flight yet: sweep tmp files a crashed
            // process left behind.
            cache.cleanup_tmp().await;
            tracing::info!(root = %cache.root().display(), "attachment disk cache enabled")
        }
        None => tracing::info!("attachment disk cache disabled (ATTACHMENT_CACHE_DIR unset)"),
    }

    // Middleware needs the lock registry; install it once at startup.
    locks::install(state.locks.clone());

    // Admin bootstrap: ADMIN_ACCOUNTS promotes listed users, never demotes.
    auth::admins::load_app_admins(&mut state.toasty.clone()).await;

    // S3 bucket bootstrap (create main bucket idempotently; stays private).
    if let Some(storage) = &state.storage
        && let Err(e) = storage.ensure_buckets().await
    {
        tracing::error!(error = %e, "S3 buckets bootstrap failed");
        std::process::exit(1);
    }

    // OIDC provider discovery (GO OIDC_N_* env parity).
    let oidc_manager = oidc::OidcManager::from_env().await;
    let _oidc_manager = if oidc_manager.enabled() {
        Some(std::sync::Arc::new(oidc_manager))
    } else {
        None
    };

    // Scheduled user-level snapshots (SNAPSHOT_INTERVAL_HOURS; disabled when
    // unset). Snapshots are full backups direct-written to user targets.
    if let Some(storage) = state.storage.clone() {
        backup::spawn_snapshot_scheduler(state.backups.clone(), state.db.clone(), storage.clone());
        target::fanout::spawn_target_scheduler(
            state.db.clone(),
            state.backups.clone(),
            storage.clone(),
        );
        backup::spawn_inline_zip_sweeper(state.backups.clone(), state.db.clone(), storage);
    }

    // Trash retention sweep (TRASH_RETENTION_DAYS, 0/unset = keep forever).
    spawn_trash_sweeper(state.clone());

    let app = Router::new()
        .route("/api/health", get(routes::health::health))
        .route("/api/config", get(routes::instance::get_public_config))
        .route(
            "/api/admin/config",
            get(routes::instance::get_admin_config).put(routes::instance::update_admin_config),
        )
        .route(
            "/api/admin/backup/status",
            get(routes::admin_backup::lock_status),
        )
        .route(
            "/api/admin/storage/migrate-blobs",
            post(routes::admin_backup::migrate_blobs),
        )
        .route("/api/auth", post(routes::auth::login))
        // POST is the contract (upstream Go registers `POST /refresh` and the
        // frontend refreshes with POST). GET remains as a harmless alias: the
        // Rust port registered GET only, so every token refresh answered 405
        // and the client's error path redirected to /login — which surfaced
        // as "the signup page bounces back to login after a couple of seconds".
        .route(
            "/api/auth/refresh",
            get(routes::auth::refresh).post(routes::auth::refresh),
        )
        .route("/api/auth/logout", post(routes::auth::logout))
        .route(
            "/api/auth/2fa/request",
            post(routes::totp::request_activation),
        )
        .route(
            "/api/auth/2fa/confirm",
            post(routes::totp::confirm_activation),
        )
        .route("/api/auth/2fa/verify", post(routes::totp::verify_totp))
        .route("/api/auth/2fa/disable", post(routes::totp::disable_totp))
        .route(
            "/api/auth/sessions",
            get(routes::sessions_reset::get_sessions),
        )
        .route(
            "/api/auth/sessions/{sessionId}",
            delete(routes::sessions_reset::delete_session),
        )
        .route(
            "/api/auth/logout/all",
            post(routes::sessions_reset::logout_all_devices),
        )
        .route(
            "/api/auth/request-reset",
            post(routes::sessions_reset::request_reset),
        )
        .route(
            "/api/auth/reset-password",
            post(routes::sessions_reset::reset_password),
        )
        .route("/api/auth/oidc/providers", get(routes::oidc::get_providers))
        .route("/api/auth/oidc/linked", get(routes::oidc::get_linked))
        .route(
            "/api/auth/oidc/{provider}/authorize",
            get(routes::oidc::authorize),
        )
        .route(
            "/api/auth/oidc/{provider}/link",
            post(routes::oidc::link_provider),
        )
        .route(
            "/api/auth/oidc/{provider}/callback",
            post(routes::oidc::callback),
        )
        .route(
            "/api/auth/oidc/{provider}/unlink",
            delete(routes::oidc::unlink_provider),
        )
        .route("/api/user/settings", get(routes::settings::get_settings))
        .route("/api/user/settings", put(routes::settings::save_settings))
        .route(
            "/api/user/imgbed",
            get(routes::user_imgbed::get_user_imgbed)
                .put(routes::user_imgbed::save_user_imgbed)
                .delete(routes::user_imgbed::delete_user_imgbed),
        )
        .route(
            "/api/user/imgbed/test",
            post(routes::user_imgbed::test_user_imgbed),
        )
        .route("/api/stats/overview", get(routes::settings::overview_stats))
        .route("/api/stats/users", get(routes::settings::user_stats))
        .route("/api/stats/nodes", get(routes::settings::node_stats))
        .route("/api/backup", post(routes::backup::create_backup))
        .route(
            "/api/backup/{jobId}",
            get(routes::backup::get_backup_status),
        )
        .route("/api/backup/{jobId}", delete(routes::backup::cancel_backup))
        .route(
            "/api/backup/{jobId}/download",
            get(routes::backup::download_job_zip),
        )
        .route("/api/backup/snapshots", get(routes::backup::list_snapshots))
        .route(
            "/api/backup/snapshots/{id}/download",
            get(routes::backup::download_snapshot),
        )
        .route(
            "/api/backup/snapshots/{id}",
            delete(routes::backup::delete_snapshot),
        )
        .route(
            "/api/backup/snapshots/{id}/restore",
            post(routes::backup::restore_snapshot),
        )
        .route(
            "/api/backup/snapshots/{id}/preview",
            post(routes::backup::preview_snapshot),
        )
        .route(
            "/api/backup/restore/upload",
            post(routes::backup::restore_upload)
                .layer(axum::extract::DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .route(
            "/api/backup/restore/upload/preview",
            post(routes::backup::preview_upload)
                .layer(axum::extract::DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .route(
            "/api/admin/rebuild/tokens",
            post(routes::rebuild::create_token),
        )
        .route("/api/admin/rebuild/push", post(routes::rebuild::push))
        .route("/api/rebuild/introspect", post(routes::rebuild::introspect))
        .route(
            "/api/rebuild/import",
            post(routes::rebuild::import_bundle)
                .layer(axum::extract::DefaultBodyLimit::max(1024 * 1024 * 1024)),
        )
        .route(
            "/api/admin/backup/targets",
            get(routes::admin_backup::list_targets).post(routes::admin_backup::create_target),
        )
        .route(
            "/api/admin/backup/targets/{id}",
            put(routes::admin_backup::update_target).delete(routes::admin_backup::delete_target),
        )
        .route(
            "/api/admin/backup/targets/{id}/delete-check",
            post(routes::admin_backup::delete_check_target),
        )
        .route(
            "/api/admin/backup/targets/{id}/test",
            post(routes::admin_backup::test_target),
        )
        .route(
            "/api/admin/backup/targets/probe-draft",
            post(routes::admin_backup::probe_draft_target),
        )
        .route(
            "/api/admin/backup/targets/{id}/take-ownership",
            post(routes::admin_backup::take_ownership),
        )
        .route(
            "/api/admin/backup/targets/{id}/empty",
            post(routes::admin_backup::empty_target),
        )
        .route(
            "/api/admin/backup/targets/{id}/sync",
            post(routes::admin_backup::sync_target),
        )
        .route(
            "/api/admin/backup/users",
            get(routes::admin_backup::list_backup_users),
        )
        .route(
            "/api/admin/backup/targets/{id}/export/{snapshotId}",
            get(routes::admin_backup::export_target_snapshot),
        )
        // Per-user targets: same store, ownership-scoped (users manage only
        // targets that list them; admins keep the routes above for the rest).
        .route(
            "/api/backup/targets",
            get(routes::user_targets::list_targets).post(routes::user_targets::create_target),
        )
        .route(
            "/api/backup/targets/{id}",
            put(routes::user_targets::update_target).delete(routes::user_targets::delete_target),
        )
        .route(
            "/api/backup/targets/{id}/delete-check",
            post(routes::user_targets::delete_check_target),
        )
        .route(
            "/api/backup/targets/{id}/test",
            post(routes::user_targets::test_target),
        )
        .route(
            "/api/backup/targets/probe-draft",
            post(routes::user_targets::probe_draft_target),
        )
        .route(
            "/api/backup/targets/{id}/empty",
            post(routes::user_targets::empty_target),
        )
        .route(
            "/api/backup/targets/{id}/sync",
            post(routes::user_targets::sync_target),
        )
        .route(
            "/api/backup/targets/{id}/export/{snapshotId}",
            get(routes::user_targets::export_target_snapshot),
        )
        .route("/api/nodes/links", get(routes::links::list_user_links))
        .route("/api/nodes/{nodeId}/links", get(routes::links::get_links))
        .route(
            "/api/nodes/{nodeId}/links",
            post(routes::links::create_link),
        )
        .route(
            "/api/nodes/{nodeId}/links/{linkId}",
            delete(routes::links::delete_link),
        )
        .route("/api/nodes/containers", get(routes::nodes::list_containers))
        .route("/api/nodes/roots", get(routes::nodes::list_roots))
        .route(
            "/api/nodes/{nodeId}/children",
            get(routes::nodes::list_children),
        )
        .route(
            "/api/nodes/{nodeId}/ancestors",
            get(routes::nodes::list_ancestors),
        )
        .route(
            "/api/nodes/{nodeId}/neighbors",
            get(routes::nodes::list_neighbors),
        )
        .route("/api/nodes/flat", get(routes::nodes::list_flat))
        .route("/api/nodes/stats", get(routes::nodes::node_stats))
        .route("/api/nodes/activity", get(routes::nodes::node_activity))
        .route("/api/nodes/tags", get(routes::nodes::node_tags))
        .route("/api/nodes/refs", get(routes::nodes::node_refs))
        .route(
            "/api/nodes/{nodeId}/refs",
            get(routes::nodes::node_refs_one),
        )
        .route("/api/nodes/search", get(routes::nodes::search))
        .route("/api/nodes/search/meta", get(routes::nodes::meta_search))
        .route("/api/nodes/query", post(routes::dql::query))
        // Plugin registry (PS-D): installs are scoped (users own theirs,
        // admins install globals), everything else resolves own-first.
        .route("/api/plugins", get(routes::plugins::list_plugins))
        .route("/api/plugins", post(routes::plugins::install_own_plugin))
        .route(
            "/api/admin/plugins",
            get(routes::plugins::admin_list_plugins),
        )
        .route(
            "/api/plugins/{pluginId}/entry",
            get(routes::plugins::plugin_entry),
        )
        .route(
            "/api/plugins/{pluginId}/asset/{*path}",
            get(routes::plugins::plugin_asset),
        )
        .route(
            "/api/plugins/{pluginId}/grants",
            put(routes::plugins::put_grants),
        )
        .route(
            "/api/plugins/{pluginId}/proxy",
            post(routes::plugins::proxy_fetch),
        )
        .route(
            "/api/plugins/{pluginId}/proxy-binary",
            post(routes::plugins::proxy_binary),
        )
        .route(
            "/api/plugins/{pluginId}/render",
            post(routes::plugins::render_page),
        )
        .route(
            "/api/plugins/{pluginId}/render/{jobId}",
            get(routes::plugins::render_job_status),
        )
        .route("/api/plugins/{pluginId}/kv", get(routes::plugins::list_kv))
        .route(
            "/api/plugins/{pluginId}/kv/{key}",
            put(routes::plugins::put_kv),
        )
        .route(
            "/api/plugins/{pluginId}/kv/{key}",
            delete(routes::plugins::delete_kv),
        )
        .route("/api/admin/plugins", post(routes::plugins::install_plugin))
        .route(
            "/api/admin/plugins/{pluginId}",
            patch(routes::plugins::patch_plugin),
        )
        .route(
            "/api/admin/plugins/{pluginId}",
            delete(routes::plugins::delete_plugin),
        )
        .route(
            "/api/plugins/{pluginId}",
            patch(routes::plugins::patch_own_plugin),
        )
        .route(
            "/api/plugins/{pluginId}",
            delete(routes::plugins::delete_own_plugin),
        )
        .route(
            "/api/nodes/user/{userId}",
            get(routes::nodes::get_user_nodes),
        )
        .route(
            "/api/nodes/shared/{userId}",
            get(routes::nodes::get_shared_nodes),
        )
        .route(
            "/api/nodes/public/{nodeId}",
            get(routes::nodes::get_public_node),
        )
        .route(
            "/api/nodes/{nodeId}/permissions",
            get(routes::permissions::get_node_permissions),
        )
        .route(
            "/api/nodes/{nodeId}/permissions",
            post(routes::permissions::create_permission),
        )
        .route(
            "/api/nodes/{nodeId}/permissions/{permId}",
            patch(routes::permissions::update_permission),
        )
        .route(
            "/api/nodes/{nodeId}/permissions/{permId}",
            delete(routes::permissions::delete_permission),
        )
        .route(
            "/api/nodes/{nodeId}/invitations",
            get(routes::permissions::get_node_invitations),
        )
        .route(
            "/api/nodes/{nodeId}/invitations",
            post(routes::permissions::create_invitation),
        )
        .route(
            "/api/nodes/{nodeId}/invitations/{invitationId}",
            delete(routes::permissions::delete_invitation),
        )
        .route(
            "/api/nodes/invitations/join",
            post(routes::permissions::join_invitation),
        )
        .route("/api/nodes", post(routes::nodes::create_node))
        .route("/api/nodes/{nodeId}", get(routes::nodes::get_node))
        .route("/api/nodes/{nodeId}", put(routes::nodes::update_node))
        .route("/api/nodes/{nodeId}", delete(routes::nodes::delete_node))
        .route("/api/trash", get(routes::trash::list_trash))
        .route("/api/trash", delete(routes::trash::empty_trash))
        .route(
            "/api/trash/{nodeId}/restore",
            post(routes::trash::restore_node),
        )
        .route("/api/trash/{nodeId}", delete(routes::trash::purge_node))
        .route(
            "/api/users",
            get(routes::users::list_users).post(routes::users::create_user),
        )
        .route("/api/users/@me", get(routes::users::get_me))
        .route("/api/users/@me/quota", get(routes::users::get_my_quota))
        // MCP API tokens (spec features/mcp-server.md): management stays
        // session-cookie only (tokens cannot mint tokens); the tokens
        // authenticate /api/mcp and the REST content paths a CLI needs.
        .route(
            "/api/users/@me/api-tokens",
            get(routes::api_tokens::list_tokens).post(routes::api_tokens::create_token),
        )
        .route(
            "/api/users/@me/api-tokens/{id}",
            delete(routes::api_tokens::delete_token),
        )
        .route("/api/users/{id}", get(routes::users::get_user))
        .route("/api/users/{id}", patch(routes::users_patch::update_user))
        .route("/api/users/{id}", delete(routes::users::delete_user))
        .route(
            "/api/users/{id}/password",
            patch(routes::users_patch::update_password),
        )
        // Upload endpoints carry file bodies: axum's default 2 MB cap sits far
        // below the configured per-file limit (Cdn.MaxSize, 20 MB by default),
        // so it has to be raised or every non-trivial upload dies as a
        // multipart parse error. The handler still enforces the real limits.
        .route(
            "/api/resources",
            post(routes::resources::upload_file).layer(upload_body_limit()),
        )
        .route(
            "/api/resources/avatar",
            post(routes::resources::upload_avatar).layer(upload_body_limit()),
        )
        .route(
            "/api/resources/{id}",
            put(routes::resources::update_file).layer(upload_body_limit()),
        )
        .route(
            "/api/resources/{id}/file",
            get(routes::resources::download_file),
        )
        // Same bytes with the filename in the path, so the URL ends in the real
        // extension (PDF embeds, "save as" names).
        .route(
            "/api/resources/{id}/file/{name}",
            get(routes::resources::download_file_named),
        )
        // PDF annotations (SiYuan-style rows; file bytes stay clean).
        .route(
            "/api/resources/{id}/annotations",
            get(routes::annotations::list_annotations).post(routes::annotations::create_annotation),
        )
        .route(
            "/api/annotations/{id}",
            get(routes::annotations::get_annotation)
                .patch(routes::annotations::update_annotation)
                .delete(routes::annotations::delete_annotation),
        )
        .route(
            "/api/annotations/{id}/refs",
            get(routes::annotations::annotation_refs),
        )
        // Orphan cleanup: objects nothing references any more (SiYuan's
        // "unused assets"), scoped to the caller's own prefix.
        .route(
            "/api/resources/orphans",
            get(routes::resources::list_orphans),
        )
        .route(
            "/api/resources/orphans/purge",
            post(routes::resources::purge_orphans),
        )
        .route(
            "/api/resources/orphans/preview",
            get(routes::resources::preview_orphan),
        )
        .route(
            "/api/resources/imgbed",
            get(routes::resources::imgbed_status),
        )
        .route(
            "/api/resources/imgbed/migrate",
            post(routes::resources::migrate_local),
        )
        .route(
            "/api/resources/imgbed/import",
            post(routes::resources::import_external),
        )
        .route(
            "/api/users/{id}/avatar",
            get(routes::resources::download_avatar),
        )
        // Legacy CDN path: old content_compiled embeds (served same-origin
        // through the Nitro /pergame/** proxy).
        .route(
            "/pergame/{user_id}/{file}",
            get(routes::resources::download_legacy),
        )
        // MCP: streamable HTTP at /api/mcp. Mounted before `with_state` so it
        // stays part of the one router — merging a separately layered router
        // afterwards would also merge its fallback and answer 401 for every
        // unknown path.
        .nest_service("/api/mcp", mcp::service(state.clone()))
        .with_state(state.clone())
        // Every MCP request authenticates with `Authorization: Bearer pgm_…`;
        // the session cookie is never consulted on this path. The layer scopes
        // itself to /api/mcp.
        .layer(axum::middleware::from_fn_with_state(
            mcp::McpAuthState {
                db: state.db.clone(),
            },
            mcp::bearer_middleware,
        ))
        .layer(axum::middleware::from_fn(locks::read_only_middleware))
        .layer(cors_layer())
        .layer(tower_http::trace::TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    /// Body cap for upload routes: the configured per-file limit plus room for
    /// multipart framing. The handler's own size check remains authoritative.
    fn upload_body_limit() -> axum::extract::DefaultBodyLimit {
        let max = config::global().cdn.max_size;
        axum::extract::DefaultBodyLimit::max((max + 1024 * 1024) as usize)
    }

    /// CORS parity with the Go `frontendCORSConfig`: only the configured frontend
    /// origin may read credentialed API responses; public asset hosts are never
    /// trusted. An empty FRONTEND_URL denies all cross-origin access.
    fn cors_layer() -> tower_http::cors::CorsLayer {
        use axum::http::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, ORIGIN};
        use axum::http::{HeaderValue, Method};

        let frontend = std::env::var("FRONTEND_URL").unwrap_or_default();
        let origin = frontend.trim().trim_end_matches('/').to_string();

        let mut layer = tower_http::cors::CorsLayer::new()
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([ORIGIN, CONTENT_LENGTH, CONTENT_TYPE, AUTHORIZATION])
            .expose_headers([CONTENT_LENGTH])
            .allow_credentials(true);
        if let Ok(value) = origin.parse::<HeaderValue>() {
            layer = layer.allow_origin(value);
        }
        layer
    }
    tracing::info!(%addr, "listening");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind failed");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("server error");
}

/// Trash retention sweeper (spec .work/features/trash.md §2.2). Reads
/// TRASH_RETENTION_DAYS (unset/empty = never auto-purge; a number enables
/// it, 0 purges everything on every tick) and
/// TRASH_SWEEP_INTERVAL_HOURS (default 24) from the environment.
fn spawn_trash_sweeper(state: AppState) {
    let days: Option<u64> = std::env::var("TRASH_RETENTION_DAYS")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .and_then(|v| v.parse().ok());
    let Some(days) = days else {
        tracing::info!("TRASH_RETENTION_DAYS unset/empty: trash auto-purge disabled");
        return;
    };
    let hours: u64 = std::env::var("TRASH_SWEEP_INTERVAL_HOURS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|h| *h > 0)
        .unwrap_or(24);
    tracing::info!(days, hours, "trash retention sweeper enabled");
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(hours * 3600));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            match routes::trash::sweep_expired(&state, days).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(purged = n, "trash sweep purged expired nodes"),
                Err(e) => tracing::error!(error = %e, "trash sweep failed"),
            }
        }
    });
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
