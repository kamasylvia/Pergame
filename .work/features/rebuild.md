# 整库重建（cross-instance rebuild）设计草案

状态：待 3 个语义确认后实施（2026-12-06）。关联 issue：目标实例 #43。

## 目标

源实例管理员输入目标实例 URL + 目标实例生成的一次性凭证，把源实例按所选范围**全量覆盖**到目标实例。附件落到目标实例自己的 S3；目标实例数据库不是逐字节复制，S3 路径/凭据由目标实例重写。

## 范围模型

| scope | 内容 | 依赖 |
|---|---|---|
| `notes` / `attachments` / `teams` | 发起重建的**源管理员自己的完整工作区**（三者按整包处理：文件夹、附件、共享相互依赖） | 无账号导入时映射到目标实例的凭证生成者（目标管理员） |
| `users` | 普通用户（role 1）账号 | — |
| `admins` | 管理员（role 2）账号；单管理员不变式要求源恰好 1 个 | 覆盖目标唯一管理员 |
| `include_content` | 勾选 users/admins 时生效，默认开；逐个账号重建其完整工作区 = 全库重建 | 需要 users 或 admins |

不重建：`logs`、`sessions`、`api_tokens`、`backup_targets`、`plugins`、`plugin_grants`、`plugin_kv`、`app_settings`、实例配置/环境变量、目标 S3 凭据。

## 凭证与协议

1. 目标实例管理员 `POST /api/admin/rebuild/tokens` `{scopes, ttl_seconds, totp_code?, password?}`。目标侧二次确认按能力选择：开启/强制 MFA 时验证 6 位 TOTP（或 8 位恢复码，消费一次）；无 MFA 但有本地密码时验证 bcrypt 密码；两者都没有则拒绝并提示先开启 MFA 或设置本地密码。目标实例标识由服务端自动提取并写入 `rebuild_tokens.instance_id`。`ttl_seconds` 由用户选择，服务端限制 300..86400 秒（5 分钟–24 小时），UI 默认 15 分钟。token `rbt_<32 bytes hex>` 只存 SHA-256，单次使用；token 行同时记录签发目标实例标识。
2. 源实例管理员 `POST /api/admin/rebuild/push` `{target_url, token, include_content}`；源端先 `POST <target>/api/rebuild/introspect` 读取 token 的 scopes/过期时间，再导出 bundle 并 `POST <target>/api/rebuild/import`。默认仅 https；当目标实例 `ALLOW_UNSECURE=true`（本测试环境即 HTTP）或 localhost 时允许 http。
3. token 在导入开始时原子消费；导入失败 token 作废，需重新生成。
4. bundle 全程在内存中组装/解包；暂不支持断点续传。

## Bundle 格式

```
manifest.json {format:"pergame-rebuild/1", scopes, include_content, source_instance_id, actor_id, created_at}
accounts.json [{id, username, email, role, password_hash, totp_secret, oidc, recovery_codes, ...}]
workspaces/<user-id>.zip   每个被重建用户的 v1 restore zip
```

`workspaces/*.zip` 复用现有 restore 格式（`documents.json`、`permissions.json`、`invitations.json`、`user_settings.json`、`files_index.json`、`files/`）。目标端对每个用户执行现有 `restore_from_zip(force=true)`：删除该用户现有节点后重建，附件经 `blobs::acquire` 写入目标 S3（内容寻址 `blobs/{sha256}`），源 S3 不参与目标读取。

账号导入顺序：单事务内删除被替换类别的目标账号 → 冲突 username/email 清理 → upsert 源账号（含密码 hash、TOTP secret、OIDC 绑定、恢复码）→ 逐个恢复工作区。

## 安全与破坏性

- 仅管理员可生成 token / 发起 push；token 单次、短 TTL、SHA-256 存储、scopes 服务端固化。
- `admins` scope 删除目标原管理员（级联其数据），源管理员覆盖；目标原管理员永久失效。UI 需输入实例标识确认，并建议外部 `pg_dump + S3` 备份。
- 复制密码 hash/TOTP/OIDC 属于跨实例凭据转移；源实例被入侵时目标凭据同样泄露。
- 导入不是跨用户原子操作：失败可能已替换部分账号/工作区；token 作废，需从备份恢复。DB 账号导入是单事务。

## 已实现（2026-12-06）

- 迁移 `0019_rebuild` + `0020_rebuild_token_instance`；`src/rebuild/{mod,token,export,import}.rs`；`src/routes/rebuild.rs`。
- API：`POST /api/admin/rebuild/tokens`、`POST /api/admin/rebuild/push`、`POST /api/rebuild/introspect`、`POST /api/rebuild/import`。
- 管理页 `/dashboard/admin/rebuild`：目标侧范围/有效期/实例标识确认/一次性 token；源侧 URL/token/连带内容开关/执行。
- 验证：cargo fmt/clippy/test、前端 eslint/typecheck（见提交）。

## 已知限制

- 内容范围按“管理员完整工作区”整包重建，单勾笔记也会带上该管理员的附件/团队；UI 已写明。
- bundle 在内存中，超大实例受反向代理 body 上限与内存限制。
- 不导入插件、实例设置、备份目标、API token、会话。
