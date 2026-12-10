# AGENTS.md — Pergame (fork) 工作区约定

> 面向 agent 的项目约定。全局约束见 `~/.zcode/AGENTS.md`。**项目管理走 issues-as-memory(全局 §3.0,2026-11-29 起)**:任务状态唯一事实源 = 本仓 GitHub issues,Ledger = `Development ledger` issue(pinned,#31,含 backlog/教训索引/运维约束/本地文档指针);新工作先建 issue,教训以评论入归属 issue。`.work/` 仅保留 spec/调研/上游追踪(`features/`、`plugin-system/`、`rust-migration/`、`obsidian-compat/`、`upstream-sync/TRACKING.md`)与已退役归档台账(`TODO.md`、`LESSONS.md`、`pergame-infra/GOAL-STATE.md`,只读不再续写)。

## 项目概览

Pergame = 自托管知识库 + 扩展 Markdown 编辑器(Notion/Obsidian 替代品;名取帕加蒙,古代第二图书馆)。

- **本仓为 fork**:origin = `kamasylvia/Pergame`(公开),upstream = `Smaug6739/Alexandrie`(2026-11-09 实测上游已由 `Collectanea` 改回 `Alexandrie`)。fork 自定义改动尽量保持可合并上游的形态(migration 编号不重排、不无谓重构上游文件);2026-11-09 全量改名后 Go 层(module `pergame`)与品牌字符串已不可与上游直接合并,结构性约定(migration 编号顺延等)仍保留。
- 架构:`frontend/` Nuxt 3(PWA)+ `backend/` Go(gin + sqlx)+ `docs/` Nuxt 文档站 + docker compose 全家桶。
- 存储:MySQL 8(应用数据)+ S3 兼容对象存储(compose 默认 RustFS,兼容 MinIO/Garage 等)。

## 常用命令

```bash
make backend      # go run backend
make frontend     # nuxt dev (bun)
make documentation# docs 站 dev
make minio        # 本地 minio server(开发用,端口 9000)
make update       # 前端依赖更新 + go mod tidy
docker compose up -d          # 生产形态全栈(见下「镜像策略」)
docker compose -f docker-compose.dev.yml up   # 前后端 dev 容器(带挂载)
```

- 后端集成测试:`cd backend && go test ./tests/...`(需本地 8201 起着后端,纯 HTTP 黑盒)。
- SQL 只存在于 `backend/repositories/*.go` 与 `backend/app/migrations/*.sql`(golang-migrate,embed 进二进制,启动自动跑);`config.toml` 同样 go:embed,`CONFIG_PATH` 可覆盖。

## 决策记录

| 日期 | 决策 |
|---|---|
| 2026-12-07 | **图床配置改为用户级覆盖**:新增 `user_imgbed` 表(migration 0021)与 `/api/user/imgbed` 配置/测试接口;个人图床覆盖实例 `[Imgbed]`/`IMGBED_*` 默认(显式禁用则不回退),支持 PicGo 内置 7 类(SM.MS/S.EE、Imgur、GitHub、七牛、阿里 OSS、腾讯 COS、又拍云)+ 通用 HTTP;上传/下载代理/迁移/MCP 均按资源所有者取有效配置。secret 字段 GET 掩码,空值保存保留原值;测试按钮上传 1×1 PNG。UI 在 File manager 的 Image host 面板 |
| 2026-12-06 | **整库重建落地**:target 管理员生成一次性 `rbt_` 凭证(范围 notes/attachments/teams/users/admins;TTL 5m–24h 可选;二次确认=有 MFA 输 6 位 TOTP/8 位恢复码,否则本地密码,两者都无则拒绝并引导;目标实例标识自动写入 token);source 管理员输入 target URL+凭证推送。内容 scopes 按“发起管理员完整工作区”整包重建;users/admins 替换账号(密码 hash/TOTP/OIDC/恢复码),`include_content` 默认开=全库重建;附件经现有 restore 引擎重传到 target S3。实现 `backend-rs/src/rebuild/*` + migration 0019/0020 + `/dashboard/admin/rebuild`;设计见 `.work/features/rebuild.md`,issue #43 |
| 2026-11-30 | **API token 扩展:MCP 可写 `description`/`tags` + token 认证 REST 内容面**:`create_note`/`update_note` 增加这两个字段(≤250 字符,REST 同校验;空串清空)。token 从「只认 `/api/mcp`」扩到 REST 内容路径(`/api/nodes…` 除 permissions/invitations、`POST /api/resources` 与 `/api/resources/{uuid}/file…`、`GET /api/users/@me`),账号/token 管理/admin/backup/插件路由仍仅 session cookie —— 泄露 token 不能造 token、改密或提权;显式 Bearer 不回退 cookie;`last_used` 每 token 每分钟最多写一次。实现:`src/auth/token.rs` + `auth/middleware.rs` |
| 2026-11-30 | **Agent 接入 = MCP first,技能包落在本仓 `skills/`**:P0 交付 `pergame-markdown` / `pergame-mcp` / `pergame-memory` 三个 Agent Skills(遵循 agentskills.io 规范),云(PostgreSQL+S3)为唯一真源,不做 Obsidian 式本地 vault;插件系统是浏览器侧,不承担 agent 接入;CLI(P2)另立独立包,skill 目录可带 `scripts/` 但分发平台二进制不做。技能文档:方言(`#<uuid>` 内链、`:::` 容器、`dataview/children/recent` 块)、MCP 10 工具契约、多 Agent 共享记忆约定 |
| 2026-11-29 | **项目管理切 issues-as-memory(全局 §3.0 四步迁移落地)**:Ledger issue `Development ledger`(#31,pinned)= backlog/教训一行索引/运维约束;存量批次补 record issues #20–#28(完结即关),剩余工作立 open issue #29(插件系统剩余)、#30(部署验证欠账);`.work/TODO.md` / `LESSONS.md` / `pergame-infra/GOAL-STATE.md` 标注 moved 并停写,新教训入归属 issue 评论 |
| 2026-11-07 | **数据库 MySQL → PostgreSQL 不在 Go 层做**,随 Rust 后端重写一并落地(全新空库,不做数据迁移)。调研报告:`.work/rust-migration/RESEARCH.md` |
| 2026-11-07 | **Rust 重写 db 层 = Toasty ORM + sqlx 逃逸层**(用户裁决:练手项目,直接上前沿技术;schema 主权留 sqlx migrate,P1 spike 验证不过则回退 sqlx 为主) |
| 2026-11-07 | **附件/资源主存 = S3,pg 只管结构化数据**(评估过二进制进 pg、S3 仅备份 → 否决:保 CDN 直出、免 Range 流式实现;存储层 trait 抽象保留为将来选项) |
| 2026-11-08 | **重写后应用定名 Collectanea**(帕加蒙,古代第二图书馆;撞名已查仅 Typst 文献包)。改名落地范围(仓库/品牌/env/容器名)未定,实施时另立批次——env 变量与 compose 容器名属破坏性变更 |
| 2026-11-09 | **项目改名落地 Collectanea → Pergame**(仓库与目录已先行改名,项目内全量跟进;用户拍板「全量改 + 上游遗留清理为 fork 身份」):brand 字符串、go module `pergame`、crate/二进制 `pergame-rs`、compose 容器/网络/镜像 tag、DB/桶/凭据默认值、CDN 路径 `/pergame/`、JWT/TOTP issuer、前端 theme id/IndexedDB/`PergameError`、logo 资产 `Pergame-logo-*`(修好 `Collectanea-logo-*` 断链)、fork 面向链接 → `kamasylvia/Pergame`。保留:LICENSE 上游版权、`alexandrie-hub.fr` 域名端点、FUNDING.yml 上游赞助。Breaking:JWT 需重登、DB/桶/CDN 路径默认值变更(既有 volume/桶重建或手工改名)、前端本地偏好重置、Go 层上游可合并性作废 |
| 2026-11-08 | **DR 两级定位**:实例级 = `pg_dump + S3 桶异地副本 + secrets` 三件套;应用内 Backup v2 zip **砍除**(issue #9 关闭,spec 存档 `features/backup-v2.md`)。多端备份 = 运维件 `scripts/dr-backup.sh`(N pg 源 × M rclone 目的地,retention/校验/dry-run);将来开放多用户或需单用户跨实例搬家时 v2 再立项 |
| 2026-11-07 | **对象存储环境变量 `MINIO_*` → `S3_*`**(存储中立命名);Go 读点与 compose/docs/workflow 同批改名 |
| 2026-11-07 | **compose 的 backend 服务本地构建**(`build: ./backend`):上游预构建镜像 `ghcr.io/smaug6739/alexandrie-backend` 不认 `S3_*`、且后续不支持 pg |
| 2026-11-07 | `.work/` 目录进 git(TODO/LESSONS/调研产物,公开仓,无敏感内容) |
| 2026-11-24 | **懒加载翻转:init 只拉 roots,全量 `nodes/user/@me` 退役**:store `fetch()` 改 id-only,目录分页(100/页)+ 祖先链/相邻/扁平/统计/标签/元搜索走服务端;列表页 flat 上限 1000(总数诚实显示 `shown/total`),文件夹骨架上限 2000/role,服务端防环兜底;写后 `refreshDir` 回填可见页;MCP `list_children` 分页(limit/offset+total),activity 加 root/created 供团队洞察。详见 TODO 懒加载批次 |
| 2026-11-24 | **目录树吸纳 siyuan-auto-directory 替代概览目录表**:`node_refs` 内链索引(migration 0014,写时 reconcile + 回填,自链/资源/legacy 跳过)+ 双向 refs 查询(批量 100);目录树(嵌套懒载/临时排序/置顶/标签/时间/计数),拖拽 reorder(1024-gap order)/move-into 确认框(`directoryConfirmMove` 偏好),行多选批量删,行内引用 + referenced-by(去重已在下方子孙)。最近浏览表保留;Quick directory 浮层不做(与 CommandCenter 重叠)。详见 TODO 目录树批次 |
| 2026-11-18 | **代码文件 = 资源 + 代码块渲染 + MCP 直读**:上传门按**扩展名**(`utils::CODE_EXTS`,浏览器对代码文件 mime 不可靠);md 引用用带名路由 `/api/resources/{id}/file/{name}`(渲染器按扩展名分派),`html5MediaPlugin` 出 `.code-embed` 占位符、前端 hydrator 拉≤256 KiB UTF-8 文本渲染 hljs 代码块(复用 copyCodePlugin 复制/折叠),失败回退链接;MCP `read_resource` 工具(2 MiB + UTF-8 拒二进制)。前后端扩展名表互为镜像须同批改。思源 fork 只资产化不渲染,本批为对位补齐 |
| 2026-11-18 | **目录索引文件移除,v2 表格内联为容器概览**(index 文件 2026-11-13 实施,存活 5 天):点击 workspace/folder 直接展示 children + recent 两张表(`ViewSelection` 新 `overview` 模式,默认视图;表格/网格/高级/看板保留)。后端 ensure_index_child/锁定(403 ×3 + MCP -32003 ×3)/设置批量改名/`auto_index` 全删;migration `0013` drop `idx_nodes_index_child` + 存量 index 节点软删入回收站(共享 batch stamp 对齐 trash 语义)。**保留**:DQL `DIRECT`/`"id:<uuid>"`/`viewed_timestamp`、`node_views` 表(0012)、`record_view`、普通文档的 `children`/`recent` 块;`index` 块语法移除。设置项 `indexFileName`/`displayIndexFiles` 删除 |
| 2026-11-14 | **附件读加速 = 服务端盘缓存 + HTTP 缓存语义**(不做客户端):内容寻址 blob 落后端本地盘(`ATTACHMENT_CACHE_DIR`,LRU 限额),命中直接流式(含 Range);响应带 `Cache-Control: private, max-age=31536000, immutable` + `ETag "sha256-<sha>"` + `If-None-Match` → 304。放弃图片直连 S3(presigned),与「私有桶、读走后端鉴权」冲突 |
| 2026-11-14 | **附件 Cache-Control 修正:`immutable` → `no-cache`(审阅修复)**:附件 URL 稳定(`/api/resources/:id/file`,重传后 id 不变),长 `max-age`/`immutable` 使浏览器 HTTP cache 新鲜期内直接回旧字节不发请求,前端 SW 失效(Cache Storage)救不了底下 fetch 命中 HTTP cache → 重传后最长 1 年旧图。改 `private, no-cache` + 保留 ETag:SW 命中 0 网络,SW miss 一次 304(~13ms)。同批:sha 加 hex 校验(防路径穿越)、多 range 不透传 S3(忽略退全量)、启动清扫 crash 残留 tmp。avatar 维持不进盘缓存(URL 带 `?v=` busting,可变对象不适用) |
| 2026-11-12 | **附件读走后端代理,不再公开桶**(QuObjects 不支持 PutBucketPolicy/ACL,桶恒 Private):`GET /api/resources/:id/file`(owner/perm/公开门三层鉴权,Range 透传)+ `GET /api/users/:id/avatar`(公开)+ `/pergame/:uid/:file` 旧 embeds 兼容;前端直链 + `crossorigin="use-credentials"`,PDFViewer `withCredentials`;compose CDN 代理改指 backend。附带修 `public_descendants` 的 `ORDER BY "order"` 别名 bug |

## 环境变量命名约定

- 对象存储(backend 侧):`S3_ENDPOINT / S3_PUBLIC_URL / S3_SECURE / S3_INSECURE_TLS / S3_ACCESSKEY / S3_SECRETKEY / S3_BUCKET / S3_CA_PATH`。
- 对象存储(rustfs 服务侧):`RUSTFS_*(compose 内服务自身配置)`,backend 凭据经 `S3_ACCESSKEY/S3_SECRETKEY` 接 `${RUSTFS_ACCESS_KEY:-...}`。
- quirk(改名时语义原样保留):`S3_SECURE` 未设置时默认 **true**(仅显式非 `true` 值或 localhost/127.* 才走 HTTP);signer client 的 TLS 由 `S3_PUBLIC_URL` 的 scheme 决定,与 `S3_SECURE` 无关。

## 上游同步与提交

- commit:英文 Conventional Commits;公开仓,不 push 前先压缩(全局 §2.2)。规则落在 `cchk.toml`(commit-check):类型白名单、subject ≤80、禁止 WIP/fixup;`make hooks` 装 `commit-msg` 钩子,PR 走 `.github/workflows/commit-check.yml`。
- 同步上游:`git fetch upstream` 后 rebase/merge;上游增量 migration 编号顺延,fork 侧不重排既有编号。上游增量追踪 = `.work/upstream-sync/TRACKING.md`(Go→Rust 重写后无法直接合并,逐 commit 分类:前端 cherry-pick 适配、Go 修复评估 Rust 对应实现、deps bump 不搬运)。
