# 整库重建（cross-instance rebuild）设计草案

状态：待 3 个语义确认后实施（2026-12-06）。关联 issue：目标实例 #43。

## 目标

源实例管理员输入目标实例 URL + 目标实例生成的一次性凭证，把源实例按所选范围**全量覆盖**到目标实例。附件落到目标实例自己的 S3；目标实例数据库不是逐字节复制，S3 路径/凭据由目标实例重写。

## 范围模型

| scope | 内容 | 依赖 |
|---|---|---|
| `notes` | role 2/3 节点（文件夹/文档）、`node_links`、`node_refs`、`pdf_annotations` | 节点 owner 必须是已导入/已存在用户 |
| `attachments` | role 4 节点、`object_blobs`、附件字节 | 依附的笔记/文件夹必须存在 |
| `teams` | role 1 工作区（前端“Teams”）、`permissions`、`node_invitations`；`node_views` 可重建 | 成员用户必须存在 |
| `users` | 普通用户（role 1）及其 `user_settings`、密码 hash、TOTP secret/recovery codes、OIDC provider 绑定 | — |
| `admins` | 管理员（role 2）用户；隐含 `users` | 覆盖目标实例唯一管理员 |

不重建：`logs`、`sessions`、`api_tokens`、`backup_targets`、`plugins`、`plugin_grants`、`plugin_kv`、`app_settings`、实例配置/环境变量、目标 S3 凭据。

## 凭证与协议

1. 目标实例管理员 `POST /api/admin/rebuild/tokens` `{scopes:[...]}` → `{token, expires_at, scopes}`。DB 表 `rebuild_tokens(id, token_hash, scopes, expires_at, used_at, created_by)`；token `rbt_<32 bytes hex>` 只存 SHA-256；TTL 15 分钟；单次使用。
2. 源实例管理员 `POST /api/admin/rebuild/push` `{target_url, token, scopes, confirm}`（confirm = 目标实例名/ID，防误填）→ 源端导出 bundle（流式 zip）→ `POST <target>/api/rebuild/import`，Header `Authorization: Bearer rbt_...`。
3. 目标端校验 token hash / 过期 / 未用 / scopes，先返回 `preview`（条目计数）确认后才消费 token？或者 push 自带 `dry_run`。建议两步：`POST /api/rebuild/preview`（不消费）→ `POST /api/rebuild/import`（消费）。
4. 仅允许 `https://`；RT 要求目标可从源实例出站访问（源推模式）。大流量直接流式传输，不落源实例磁盘。

## Bundle 格式

```
manifest.json        {format:"pergame-rebuild", version:1, scopes, source:{id,version,url}, created_at}
users.json           [{id, username, email, firstname, lastname, role, password_hash, totp_secret, ..., settings}]
nodes.json           [{id, owner_id, role, parent_id, content, ...}]
links.json / refs.json / permissions.json / invitations.json
resources.json       [{id, owner_id, parent_id, name, storage_key?, size, sha256, ...}]
files/<resource-id>  原始字节
```

导入顺序：`users`（upsert by id）→ `teams`（role1）→ `notes`（role2/3）→ `resources` 元数据 → 上传 `files/` 到目标 S3（目标端重新生成 storage key）→ 回填 `resources.storage_key` → links/refs/permissions/invitations/views → 重算计数。

## 安全与破坏性

- 生成凭证必须是管理员；`users/admins` scope 也只允许管理员生成。
- token 单次、短 TTL、哈希存储、作用域服务端保存（不信任请求体）。
- 目标端导入前要求输入实例名确认；建议强制目标实例先做外部 `pg_dump + S3` 备份（应用内不做全库回滚）。
- `admins` scope：目标实例原管理员被覆盖后**永久无法登录**，须在 UI 红色警告 + 输入确认。
- 复制密码 hash/TOTP secret 属于跨实例凭据转移：源实例被入侵时目标管理员凭据同样泄露；建议 UI 明示。
- 导入失败回滚：DB 用单事务；S3 先写新前缀，事务提交后才切换引用，失败清理新前缀。旧数据事务回滚保留。

## 待确认（阻塞实施）

1. **笔记勾选但用户未勾选时的 owner 映射**：
   - A. 自动隐含 `users`（推荐，语义简单）；
   - B. 按 username/email 映射到目标已有用户，未匹配归目标管理员；
   - C. 跳过非目标用户拥有的笔记。
2. **“团队”定义**是否 = role 1 工作区 + permissions + invitations（当前无 `teams` 表）。
3. **用户凭据**是否照抄密码 hash + TOTP secret（保证“同样用户信息可登录”），还是仅复制用户资料、强制目标端重设密码。
4. `admins` 勾选时是否同时覆盖目标唯一管理员（是则目标原管理员立即失效）。
