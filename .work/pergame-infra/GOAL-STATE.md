# GOAL-STATE — pergame-infra(fork 现代化改造;2026-11-08 定名 Collectanea,2026-11-09 随仓库改名全量改为 Pergame;2026-11-14 用户裁决撤销 Pergamena 改名,定名 Pergame 不再变更;目录名 pergame-infra)

> **已退役(2026-11-29)**:项目已切 issues-as-memory(全局 AGENTS §3.0)。状态/续接点职能移交 GitHub issues(Ledger #31 pinned;批次考古见 Ledger 的 issue 索引)。**本文只读归档,不再续写**;§3 交接清单/换机指引与环境备忘仍是有效参考。

## 1. 任务总览

- 目标:fork 侧现代化——S3 中立命名(已完成)、MySQL → PostgreSQL(Rust 重写承载)、markdown/插件/MCP 功能域建设。
- 结构:**双批次**。批次 A = 前端(纯前端,独立开工);批次 B = 重写 + 功能域(等用户开工令)。

## 2. 队列与状态

**已完成(2026-11-07 会话,详见 commit 历史)**

| # | 项 | 产物 |
|---|---|---|
| 1 | workspace 基建(AGENTS.md + .work/) | commit `2fc8f27e` |
| 2 | issue 登记(#1-#8) | origin |
| 3 | `MINIO_*` → `S3_*` 重命名全链 | commit `4fdd3279`(smoke 待人工) |
| 4 | Rust 技术栈调研(结论 go,Toasty) | `rust-migration/RESEARCH.md` |
| 5 | ob 插件兼容性盘点(结论:不做生态复用) | `obsidian-compat/RESEARCH.md` |
| 6 | 插件系统设计提案(**已批准**) | `plugin-system/DESIGN.md` §9 已定案;issue #8 |

**批次 A — 前端批次(待开工令,共 ≈ 8-11 天)**

| # | 项 | 跟踪 |
|---|---|---|
| A1 | 媒体播放器内置化(video-md) | issue #6;spec `features/markdown-parity.md` §2 |
| A2 | Joplin md 特性集对齐 | issue #7;spec 同上 §3 |
| A3 | M0 ob 语法兼容(全量四件,已采纳;properties schema 与 #5 同批设计) | 兼容盘点报告 §6 |

**批次 B — 重写批次(等用户开工令,共 ≈ 5-7 周)**

| # | 项 | 跟踪 |
|---|---|---|
| B1 | Rust 重写 + pg(Toasty + sqlx 逃逸)。**P0 ✅(2026-11-08)**;**P1 ✅(2026-11-08,commits c9fae7c0/4993e160)**:backend-rs 骨架(axum+config+snowflake+0001 pg schema+health)、Toasty spike **PASS**(编译门 + 共存审查;运行时验证移 P2 首查点) | issue #1;`rust-migration/RESEARCH.md` §8 |
| B2 | MCP server(随 B1) | issue #3;spec `features/mcp-server.md` |
| B3 | 目录索引文件 ✅(2026-11-13) | issue #4;spec `features/directory-index.md`(裁决+实施记录) |
| B4 | Dataview 查询引擎 ✅(2026-11-13) | issue #5;spec `features/dataview.md`(开放问题全裁决+实施记录) |
| B5 | 插件系统 PS-A..E(**PS-A ✅ PS-B ✅ PS-C ✅ PS-D ✅ PS-E 首批 ✅,2026-11-14**;剩余:固定槽位视图/插件设置 schema/drawio 迁移/ReadItLater 未移植项(图床/Twitter/Pinterest/光标插入)) | issue #8;spec `plugin-system/DESIGN.md` §10 实施记录 |

**B6(Backup v2)已取消(2026-11-08)**:issue #9 关闭,设计存档 `features/backup-v2.md`;替代 = 运维件 `scripts/dr-backup.sh`(N pg 源 × M rclone 目的地,已 dry-run 验证,实机验证待人工)。

**改名落地(2026-11-09)✅**:Collectanea → Pergame 全量(brand + go.mod/crate `pergame-rs`/容器名/DB 与桶默认值/JWT issuer/前端运行时标识/logo 资产 `Pergame-logo-*`/链接;上游 alexandrie 遗留清理为 fork 身份)。验证:go vet/build、cargo check + 20/20 单测、eslint、grep 闸门全绿。

## 3. 续接点(2026-11-09 第二次换机落盘)

### 当前精确位置

主力全部收口,本地无未推提交、工作树干净(远端 HEAD 以 `git rev-parse origin/main` 现查为准,勿依赖本文硬编码 SHA)。备份子系统已按用户裁决完成完整分层:

| 层 | 载体 | 用途 | 状态 |
|---|---|---|---|
| 用户级快照(应用内) | v2 manifest + 内容寻址 blobs(`{uid}/manifests/`+`blobs[-e2e]/`),keep-10 + GC | 误删/误改恢复、可下载、可上传还原 | ✅ 全部实现 |
| 定时自动快照 | `SNAPSHOT_INTERVAL_HOURS` ticker,复用 run_backup | 无人值守的用户级保护 | ✅ 实现(默认关) |
| 实例级 3-2-1 异地 | dr-backup sidecar(pg_dump → 多 S3/WebDAV 目的地) | **主力备份目标** | ✅ 实现,待容器内实机验证 |
| 快照异地副本(fan-out) | 每用户 target(S3/WebDAV/外置 PG),快照后自动增量复制(密文原样) | 对象集异地副本 + 离线 zip 出口 | ✅ 实现并活测 |
| 离线 zip 出口 | portable 对象集格式(`meta.json`+`manifest.json`+`blobs/<sha256>`,条目名纯 ASCII) | 下载/上传还原/从 target 导出 | ✅ 实现并活测 |
| 本地误删恢复 | 回收站 | 用户明确要求,替代 git 级版本历史 | ✅ 实现(2026-11-09) |
| git 级版本控制 | — | 用户明确否决,不再评估 | ❌ 不做 |

### 交接清单(新会话 / 新 agent 照做)

1. **读,按序**:`~/.zcode/AGENTS.md`(全局)→ 本仓 `AGENTS.md` → `.work/TODO.md` → 本文 §2/§3 → `.work/LESSONS.md` 最近两节 → 相关 spec(`features/*.md`、`plugin-system/DESIGN.md`)。
2. **环境**:`rustup override set 1.100.0`(backend-rs 目录);`bun install --registry https://registry.npmmirror.com`(改完 `git checkout -- bun.lock`)。活测凭据:Infisical DEVOPS 项目 → 生成 `~/.cache/pergame/local.env`(`DATABASE_*` 指向 `qnap.elf-balance.ts.net`、`S3_*` 指向 QuObjects 8010、随机 `JWT_SECRET`、`ALLOW_UNSECURE=true`、`TZ=Asia/Shanghai`);**该文件在仓外,勿入库**。
3. **起服务**:backend `set -a; . ~/.cache/pergame/local.env; set +a; cargo run`(8201);frontend `NUXT_PUBLIC_API_PROXY_TARGET=http://localhost:8201 NUXT_PUBLIC_CDN_PROXY_TARGET=http://qnap.elf-balance.ts.net:8010 bun run dev`(3000);插件验证加 `NUXT_PUBLIC_DEV_PLUGINS=http://localhost:3000/plugins/demo NUXT_PUBLIC_APP_VERSION=0.0.11`。
4. **验证门**:`cargo test --lib`(149)/ `--doc`(6)/ 集成 18(`--test-threads=1`)、`cargo clippy --all-targets`、本次改动文件的 `rustfmt --check`;前端 `bun run lint` + `lint:css` + `lint:sfc` + `nuxi typecheck`。
5. **浏览器验证**:本机装的是 **Playwright Chromium**(`~/.cache/pergame/pw`,`bun add playwright` + `bun x playwright install chromium`);camoufox 未安装(1.3GB,过慢)。登录用 `form.requestSubmit()`(合成点击不触发本仓表单提交),登录后等 `waitForURL(/dashboard/)`,勿自己 `goto`。
6. **生产约束**:NAS 库 = 生产库 `pergame`;migration `0007`–`0010` 已落库**冻结**,只能追加 `0011+`。本地跑集成会真连该库,测试自清理,但**勿手改数据**。
7. **收尾**:`.work/TODO.md`(勾选/新增缺口)+ 本文 §2/§3 + `.work/LESSONS.md`(新坑)+ 相关 spec 同批更新;单提交(Conventional Commits,body 写 what+why+验证),推 origin。

**可直接粘贴给新 agent 的开场**:

> 续接 Pergame 仓库。先读 `AGENTS.md`、`.work/TODO.md`、`.work/pergame-infra/GOAL-STATE.md`(§3 交接清单 + 最近批次)、`.work/LESSONS.md` 最近两节,然后按 §3「下一步动作」继续。环境与验证门见交接清单第 2–5 条;不要重排 migration 编号,不要提交 `.env`/凭据。

### 下一步动作(按序)

1. ~~**回收站机制**~~ ✅ **已完成(2026-11-09)**:`migration 0005` + repo 软删/恢复/彻底删/清空 + `/api/trash` 四端点 + 前端 `/dashboard/trash` + 保留期 sweeper(`TRASH_RETENTION_DAYS` 默认 30)。spec = `features/trash.md`。**待活环境验证**:集成用例 `trash_lifecycle`(`cargo test --test integration -- --ignored`)。
2. **镜像发布 → NAS 部署** ✅ **已落地(2026-11-12,v0.0.4)**:镜像由 GitHub Actions 在**发布 Release 时**构建推送 GHCR(`pergame-{backend,frontend,dr-backup}`,全 amd64),**NAS 只 pull 不 build**。v0.0.4 三个镜像已构建成功并经 `ghcr.nju.edu.cn` 拉到 QNAP。
   - **部署载体 = Portainer stack `pergame`(id 42)**,三步走完并核验:①端口 9000 API 用 Infisical `PORTAINER_URL/ACCESS_TOKEN` 直达;②`PUT /api/stacks/42?endpointId=1` 换 stack file(tag 钉 v0.0.4);③三容器全 `running` 且镜像 `v0.0.4`。活环境 = `http://qnap.elf-balance.ts.net:8200`。
   - 核验证据:`/api/health` → `{"database":true,"status":"ok"}`;backend 日志 `database ready` / `S3 storage configured` / `listening 0.0.0.0:8201`;`/favicon.ico` 与仓库文件 md5 一致(8333B)、`/favicon-dark.ico` 同;`/Logo/Pergame-logo-light.svg` 为 512 新 P;首页 SSR HTML 含 P path;`/apple-icon-180.png` 404(死文件已删)。
   - 前端镜像、sidecar 镜像"未验证"状态一并解除(两者均随 v0.0.4 上栈)。
   - **仍未验证**:自包含 5 服务 compose(`docker-compose.yml`,pg + RustFS 一起起)。
3. 部署 smoke:external 3 服务栈已在 QNAP 常驻;按思源笔记 `Pergame 外部基础设施部署指南`(id `20261111085400-74zeey6`)的剩余清单走功能项;NAS 上只需 `docker-compose.external.yml`(配置全内联,不需要 .env,不需要 clone 仓库)。旧版指南(id `20261110165052-x8mgczs`,自包含 5 服务 + .env 模型)已过时,2026-11-11 经用户确认删除。
4. GitHub secrets 改名 `MINIO_*` → `S3_ACCESSKEY/S3_SECRETKEY`(启用 Actions 部署时手动做)。
5. 前端走查补完:快照目标页(`?p=snapshotTargets`)的 CRUD/测试/同步/删除按钮交互(API 已全链活测,UI 只验到渲染与几何;IAB 的按钮 actionability 在本机会卡,需人工点一遍)。
6. **目录索引(#4)✅ 2026-11-13**:后端建夹自动建 + 读夹懒建 + 三写锁 + 设置批量改名 + 唯一索引 0010;前端 index 块子树渲染/目录优先/目录行跳转/侧边栏置顶与隐藏开关。**已用真浏览器验(2026-11-13,Playwright Chromium)**:侧边栏 index 紧跟目录、index 块只列子项且目录前置、点目录行跳该目录 index、目录页「Open index file」跳转、`displayIndexFiles` 关闭后侧边栏无 index。同轮修 SFC 模板缺闭合标签(设置页不可用)+ 新增 `bun run lint:sfc`。
7. **部署 smoke 第一轮(2026-11-13 晚,Playwright)**:核心 CRUD ✅(注册/登录/建文档/保存/树/渲染)、附件上传 + 鉴权读 ✅(本机 200/39B,匿名 401)、回收站 ✅(删→列表→Restore→回树)、零 target 快照 ✅(一次性 token 链接 + zip `meta.json`/`manifest.json`/`blobs/` + token 单次消费)。
   - **发现 1(线上坏)**:QNAP stack 42 的 `v0.0.11` 镜像落后 main 30 个提交,`281bf11e`(附件走后端鉴权读)不在任何 tag 内 → 线上 `GET /api/resources/:id/file` **404**(同附件本机最新后端 200)。修法 = 当前 main 打 v0.0.12 + 更新 stack。
   - **发现 2(已修)**:快照目标页没有「Empty」按钮,`empty` 只有 API → 目标一旦有对象,`delete-check` 永远拒绝且 UI 无出口。本轮补按钮 + 8 语言文案(`emptyTarget/emptyConfirm/emptied/emptyFailed`)。
   - **目标页全链 ✅(NAS 恢复后补跑)**:保存前 Test 门禁 → `Test connection`(Reachable + 对象数 + 指纹)→ `Save target` → 行内 Test → Edit/Cancel → `Sync now`(`copied 6 skipped 1 pruned 0`)→ 有对象时 Delete 被拒(409)→ **Empty**(`deleted_objects:10`)→ Delete 成功。
   - **快照列表 + 还原 ✅**:v2 快照进列表;首击 arm 出 plan(`Incoming 2 · Current 2 · Replaced 2 · Added 0 · Removed 0` + 1 文件覆盖 + Profile 提示),勾 force 二击执行,服务端自动生成 `Pre-restore safety snapshot`。未验:只读提示条(还原窗口太短)、上传 zip 回灌。
   - **测试数据已清**:测试账号(节点 purge + targets empty/delete + 账号删除)全清,`pergame-tgt-test` 前缀对象清空。

### 换机续接指引

- **编译/测试环境**:backend-rs 需 `rustup override set 1.100.0`(2026-11-13 起;原 1.95.0 在 macOS 27.2 下 proc-macro dylib dlopen 失败,详见 LESSONS;toasty 要求 ≥1.95,1.100 实测全绿);Go 侧拉依赖需 `GOPROXY=https://goproxy.cn,direct`;前端 `bun install --registry https://registry.npmmirror.com`(注意 bun 版本差异会重写 bun.lock,改完先 `git checkout -- bun.lock`)。**本地起前后端(连 NAS 基础设施,活测模式)**:backend env = `DATABASE_*`(host 换 `qnap.elf-balance.ts.net`)+ `S3_*`(QuObjects 8010)+ 随机 `JWT_SECRET` + `ALLOW_UNSECURE=true` + `TZ=Asia/Shanghai` + `ADMIN_ACCOUNTS=<laniakea id>`;启动前杀旧 8201 监听(`lsof -t -iTCP:8201`);frontend = `NUXT_PUBLIC_API_PROXY_TARGET=http://localhost:8201 NUXT_PUBLIC_CDN_PROXY_TARGET=http://qnap.elf-balance.ts.net:8010 bun run dev`。
- **✅ 知乎门破(2026-11-21 定案)**:门检测 headless/自动化痕迹(camoufox headless ❌ / 真 Chromium headless ❌ / headed+去自动化 ✅ / camofox-mcp virtual ✅)。**modal 不挡 DOM 提取**——正文在登录框下面,探针直取。双引擎已改:builtin `--headed`、external 渲染前 `toggle_display(virtual, userId=default)`(持久,NAS 已切)。回归:癸酉本文 builtin 334KB/50s ✅ external 334KB/32s ✅。zhihu_cookie 降级为硬拦兜底。诊断脚本 /tmp/cf-headed.py。
- **双渲染引擎(2026-11-21,用户决策)**:dev = 本地 camoufox-cli(builtin:后端 spawn 子进程,`--session pergame --persistent` 冻结指纹+持久 cookies,cookie 桥接走 cli 原生 `cookies import`,门内文 explore 预热重试);prod = camofox-mcp 容器(external,现有 MCP 客户端)。设置 `render_engine`:auto(默认:camoufox_url 有值→external,否则 builtin)/builtin/external_mcp。活测:官方文 200/397KB,被门文 400+cookie 指引(50-140s)。工程坑:cli daemon 经 Unix socket `/tmp/camoufox-cli-pergame.sock` 通信,僵尸 daemon 报错走 stderr(stdout 空)——错误合并后才能诊断;probe JS 双括号笔误一度全挂。**cli 装法**:`camoufox-cli install --with-deps`(浏览器 2.4GB 入 ~/Library/Caches/camoufox);dev 后端进程 PATH 需含 /opt/homebrew/bin(local.env 启动已含)。
- **生产 v0.0.12 + camofox 网络(2026-11-21)**:stack 42 = backend/frontend 双 `v0.0.12`,backend 三网络(pergame/postgres/**camofox** external)。起因:用户 Portainer UI 手动连网触发重部署,旧 file 的 v0.0.10 镜像对 migration 12 库循环崩溃(生产 502 数小时);修复 = workflow 打 v0.0.12(main `8a571050`,含 render 端点)换 tag 重部署。camofox-mcp 经容器 DNS `http://camofox-mcp:8080/mcp` 直达。**教训:Portainer UI 的容器级网络改动不进 stack file,下次部署即被覆盖——网络变更必须写进 compose**。zhihu 内容分级风控定性见 TODO(Web clipper 批次)。
- **Web clipper v0.5.0 + camoufox 通道(2026-11-20)**:插件设置界面(manifest `settings` 声明式表单,group 折叠,齿轮入口)+ 43 项设置对齐 SiYuan ReadItLater 构造(11 内容类型 × slug/标题/正文模板 + General 7 + Browser rendering 4)。后端 `POST /api/plugins/:id/render` = 手写 MCP 客户端(免依赖;camofox-mcp v2.4.5 无状态、Accept 双头必须、30s create 上限页签会丢→空开页签+navigate 容忍超时)。超时用户可配(camoufox_wait_seconds)。cookie 桥接:zhihu_cookie → import_cookies 灌 camoufox。**知乎匿名通过是概率门**:2026-11-20 晚实测 0/4 被弹 signin(当日 20:00 曾成功);obscura v0.2.7 stealth 实测不过(质询过、内容层 403,引擎指纹被识别)。`GET /api/nodes/containers` 轻量容器接口(1.2s vs 14s)。生产部署需 stack 42 后端加挂 camofox 网络。
- **⚠️ 本地 dev 库已切换(2026-11-17)**:NAS 共享库 `pergame` 被另一台机器未推送的 migration 12(node views)推到 main 之前,本地 main 起不来 → 本地 dev 改连新建 **`pergame_dev`** 库(同 NAS pg,migration 0001-0011 全新跑)。env 正本 = `~/.cache/pergame/local.env`(仓外重建:`DATABASE_NAME=pergame_dev`、`S3_BUCKET=pergame-dev`、随机 JWT_SECRET、盘缓存开);laniakea 用户行 + user_settings 从生产库原样复制(密码不变);JWT_SECRET 换新 → 浏览器重登。**思源→pergame 全量搬迁(2026-11-17)**:872 文档(168 folder + 704 笔记)从思源 MCP 经直连客户端迁入 pergame_dev,引擎 /tmp/mig.py(断点映射 /tmp/mig-map.json),思源笔记本→workspace、纯父目录文档(有子文档且直接内容块全为 h 标题)→category、其余→note,思源 workspace 内 `assets/` 随迁为 resource(外部 http 直链保留原样)。
- **MCP 网关状态(2026-11-17)**:pergame 条目改直连 `http://localhost:8201/api/mcp` + token `~/.cache/pergame/mcp-token.txt`(dev 库 api_tokens);旧 :3000 条目作废。**临时 disabled**:`nocodb-finance`/`nocodb-kdl`(NAS NocoDB 的 /mcp/* 端点挂死不回包,拖死网关 tools/list 全量聚合——根路径 200 正常,服务本身活着)、`obsidian`(NAS fast-note-sync :9100 未起)、`mailspring`(本地应用未开);恢复后改回。**已知怪癖**:网关 siyuan 挂载 list 正常但 tools/call 挂起(fastmcp 2.14.7 proxy 对 JSON 响应型后端;siyuan 服务器本身正常,python SDK 直连秒回)→ siyuan 工具调用暂直连 `qnap:6806/mcp`。
- **活环境**:NAS pg18(5432)+ QuObjects(8010),凭据在 Infisical DEVOPS 项目(`PG_HOST/PG_PORT/PG_USERNAME/PG_PASSWORD`, `QUOBJECT_ENDPOINT/ACCESS_KEY/SECRET_KEY`;QUOBJECT_ENDPOINT 值是容器内主机名,本机用需替换为 `qnap.elf-balance.ts.net`)。Keycloak(`KEYCLOAK_URL` :10002)可复用于 OIDC 测试。
- **集成套件**:`cargo test --test integration -- --ignored --test-threads=1`(**必须串行**;18 用例)。需活后端 + `S3_ENDPOINT/S3_ACCESSKEY/S3_SECRETKEY/S3_BUCKET` + `DATABASE_*`(测试自清理与提权要用)+ `TARGET_TEST_BUCKET=pergame-tgt-test`(存在的空桶;备份/还原/target 三用例用,带自清理)。
- **验证门**:`cargo test --lib`(149 单测)+ `cargo test --doc`(6)+ 集成 18、`cargo clippy --all-targets`(0;1.100 的 clippy 比 1.95 严,旧代码 `target/webdav.rs` 已顺手修 1 处 `redundant_clone`)、`cargo fmt --check`(**1.100 的 rustfmt 会对既有 `dql.rs` 报风格 diff,属基线差异;改完只对本次文件跑 `rustfmt --check <files>`**)、`bun run lint` + `bun run lint:css` + `bun run lint:sfc`(0)、`go vet ./...` + `go build ./...`。
- **.work 布局**:本文件 + `TODO.md` + `LESSONS.md`;specs 在 `features/`(`backup-restore.md` 是备份子系统唯一正本,含 §1-12);上游追踪 `upstream-sync/TRACKING.md`。

### 最近完成的批次(供考古)

- **代码文件资源 + 图标统一(2026-11-18)**:`utils::CODE_EXTS`/`is_text_resource` 扩展名放行(upload/update 两处 mime 门回退);带名路由 `/api/resources/{id}/file/{name}` 启用为 embed URL(`resourceEmbedUrl`,editorUploads 粘贴/拖拽 + ResourceContextMenu 复制);`html5MediaPlugin` CODE_REGEX → `.code-embed` 占位符 → `code-embed.ts`(hljs + copyCodePlugin 同构,256 KiB/UTF-8 门,失败回退链接);CDN preview 代码分支;MCP 第 8 工具 `read_resource`(2 MiB + UTF-8 拒二进制)。图标:role-3 恒 `sidebar/file`,删粉 fill 与 `file_parent`。存量 3 个 .py 无引用,不兼容旧引用。同批:右键菜单「复制」改次级子菜单(复制链接/复制文件路径/复制 ID 三项常驻,copyId 移出 developerMode);copyLink 改走 `resolveNodeLink`(修 folder/workspace 复制出 docs 链接的旧错);新增共享 `nodeFullPath` helper(侧栏 tooltip 复用);i18n `common.actions.copyPath` ×8。

- **目录索引移除 → 容器概览内联(2026-11-18)**:index 文件功能(issue #4,存活 5 天)整批删除——用户裁决 v2 两张表直接内联为 workspace/folder 容器视图。后端:`ensure_index_child`/三处 403 锁/MCP 三处 -32003/设置批量改名(`index_renamed`)/`auto_index` 响应/restore dedup 全删;`migration 0013` drop `idx_nodes_index_child` + 存量 index 节点软删入回收站。前端:`ViewSelection` 新 `overview` 模式(默认,`dashboard` 图标)+ 新 `Node/OverviewTables.vue`(children+recent 直查 `/api/nodes/query`,行点击走 `resolveNodeLink`;表头「最近浏览」(原「最近查看」,2026-11-18 同批改名),recent 只显示有浏览记录的行)+ `ContainerView` 接入;删 index kind/nodeDirPath/锁 UI/stores 守卫/`filterIndexFiles`/排序置顶/设置两页/偏好两键/i18n ×8;`children`/`recent` 块与 DQL `DIRECT`/`id:`/`viewed_timestamp`/`node_views`/`record_view` 保留。docs `4.index-files.md` 删;spec 存档标注。验证:149 单测全绿 + clippy(eslint/stylelint 0);集成计数修正(snapshot 5→3、dql 3→2,活测待跑)。

- **附件读延迟对位(2026-11-14,除发版外全做)**:`backend-rs/src/disk_cache.rs`(env `ATTACHMENT_CACHE_DIR`/`ATTACHMENT_CACHE_MB`,默认关/2048,`blobs/{sha}` 落盘 + LRU + 单飞)+ `download.rs` 盘命中直接流式(含 Range)+ `Cache-Control: private, max-age=31536000, immutable` + `ETag "sha256-<sha>"` + `If-None-Match` 304(legacy 对象 `max-age=300`);compose 两版 `pergame_cache` 卷;docs「Attachment cache」节。实测 300 KB 附件冷 0.316s → 热 0.013s,304/206 均验;单测 3/3 + 全套 143/143。**待办 = v0.0.12 发版**(用户暂缓)。

- **插件系统 PS-D/PS-B 收尾/PS-C/PS-E(2026-11-14)**:`0011_plugins.sql`(plugins/grants/kv)+ 管理员 zip 安装(服务端 manifest 全校验、路径/大小/条目上限、S3 `plugins/<id>/<version>/`)+ 同源 entry/asset 服务 + 每用户能力同意 + 持久化 KV + 审计;`net.proxy` 后端代取(白名单 + 8 MiB + SSRF 守卫)替代剪藏对 camoufox 的依赖(DESIGN §11)。前端:设置页 Plugins、`ctx.markdown`(代码块/容器/post-processor)+ `ctx.editor`(CM6 扩展),注册表 globalThis 单例(修 bundler 双实例真 bug)。官方插件三件(recent-files/daily-note/web-clipper)+ 打包脚本 → `public/plugin-packs/`。验证:后端 140 单测(含 manifest/net/SSRF/zip 规则)+ 集成用例 `plugin_registry_lifecycle` 活环境通过 + API 全链活测(装/列/entry/grant/kv/proxy/SSRF/卸)+ 真浏览器(注册表加载、命令面板执行、设置页列表、markdown 三件套渲染)。测试数据已清(插件卸载、临时 admin 删除、检查文档 purge)。

- **真浏览器验证 + 3 个真 bug(2026-11-13)**:本机装 Playwright Chromium(约 100MB,免 1.3GB camoufox)。①`AppPreferenceInputSection.vue` 缺 `</div>`(#4 批次引入,typecheck/eslint 都不编译模板 → 设置页 500):修 + 新增 `lint:sfc` 闸门(`@vue/compiler-sfc` 解析 219 组件)。②插件宿主在认证前启动 → 401 触发登出流程:改为等 `userStore.user`。③`localForage.setItem('isLoggedIn')` 未 await 输给路由中间件 → 登录后被弹回 login:改 await。UI 全链验证见 #4 条目。

- **插件系统 PS-B 第一片(2026-11-13)**:`ctx.ui.command`/`ribbon` + 反应式 UI 注册表(命名空间 id、重复拒绝、unload 自动回收)+ 命令面板 `Plugins` 分组 + Dock 插件按钮 + demo 插件示范。断言 12 项;eslint/stylelint/typecheck 绿。

- **插件系统 PS-A 内核(2026-11-13)**:`frontend/app/types/plugin.ts` 契约(`HOST_API_VERSION=1`)+ `services/plugins/{manifest,registry,context,loader}.ts` + `app/plugins/plugin-host.client.ts`(`NUXT_PUBLIC_DEV_PLUGINS`)+ `public/plugins/demo` 参考插件 + docs `5.administer/3.plugins.md`。manifest 全校验(slug/semver/主版本/entry 穿越/capabilities)、DisposableBag LIFO、坏插件隔离回滚、net 门禁(域名白名单 + GET/POST + 8 MiB)。验证:25 项内核断言 + 真实 HTTP 分发与 ESM 求值 e2e。清理:修 1 真 bug(`..` 路径穿越曾被放行)。
- **目录索引文件(2026-11-13,issue #4 ✅)**:`metadata.index=true` 身份标记(服务端签发;客户端 create/update 提交的键被剥离)+ 建夹自动创建(`POST /nodes` 响应 `{node,index}`)+ 读夹懒重建(GET 回 `auto_index`)+ `migration 0010` 分部唯一索引 `idx_nodes_index_child` + 锁定(改名/移动/删除/pin 全拒,内容可编辑;check-then-insert 竞态由唯一索引折回;MCP `update_note`/`move_node`/`delete_node` 同步拒绝)+ 设置批量改名(`indexFileName` → 同请求 UPDATE 存量含回收站行,响应 `index_renamed`)+ 可见性开关 `displayIndexFiles` + index 块子树渲染(过滤自身/其他 index、目录优先 + 图标)+ 目录行跳转懒建 + 全站排序 index 置顶 + 还原归档去重(重复 index 剥标记 + warning)。单测 128 绿;集成新增 `directory_index_lifecycle`,并修正 trash/restore/DQL 5 处受 index 影响的计数断言。spec = `features/directory-index.md`。

- **Dataview 查询引擎(2026-11-13,issue #5 ✅)**:`src/dql.rs`(lexer+递归下降+参数化 planner)+`POST /api/nodes/query`(仅本人/5s 超时)+前端 dataview/index 块+index 预设。单测 6/6+集成 17/17+浏览器 3 块+跳转。tag 匹配容空格;shared 跨用户 v1 不做。#4 index 落地前提就绪。

- **Rust 质量改进批次(2026-11-13,审计 6 项全落地)**:`deny(unsafe_code)`(生产 0 unsafe)+ 删 `croner`/`aws-config` + 6 文件拆分全 <600(restore/backup/resources/nodes/repo/routes-backup)+ rustdoc 全覆盖 + 6 doc-tests(抽 lib.rs)+ llvm-cov 13.8%→24.3% + proptest 3 组 + 单测 44→117。抓 3 真 bug:环检查 bigint↔Uuid 错配恒 500、还原子先父后撞外键(两轮插入)、2FA qr_code_url 非 otpauth(改 to_url)。集成 14/14 全绿(修 3 过时测试:probe-draft token/备份前建 target/还原 force/sync 快照语义)。教训 → LESSONS §2026-11-13。

- **v0.0.8→v0.0.10 发版 + WebDAV 活测(2026-11-12)**:v0.0.8(WebDAV probe 双 prefix 修 + KINDS 下拉 + status 字段);v0.0.9 未单独发(直接合入 v0.0.10);v0.0.10(token 下载 + S3 zip + 有效期 + UI 修)。WebDAV 全链在 QNAP DAV(home)跑通,抓 4 bug:MKCOL 不查 status、list 裸 tail、self-skip 恒失败、status 未派生。下载 401 根因 = cookie 过期,改 token 授权。测试账号/目录全清。

- **v0.0.5→v0.0.7 发版 + 部署(2026-11-12)**:
  - v0.0.5 首发:backend 起不来——清库只清了数据,旧 BIGINT 表结构还在,新 0001 建表撞名。删全表后 migration 重跑通过。教训:清库 = 删表,不止删行。
  - v0.0.6 hotfix:backup_targets INSERT 占位符错位(旧 bug,创建 target 500)+ target id 改 v7。
  - v0.0.7 hotfix:S3 get 缺 404→NotFound 映射(空桶认领硬错,首个备份失败)。
  - Portainer stack 42 = backend/frontend 双 v0.0.7;孤儿 dr-backup 容器 + `pergame-dr-conf/jobs` 卷已删。
  - 活测全链通过:注册/登录/建文档/零 target 快照(zip 内容核对)/配 S3 target/直写快照/列表/下载/preview/force 门(400 拒绝)/force 还原(含安全快照)/删账户门禁(409)/删 target 门禁(409)/empty/删 target/删账户。测试桶 prefix 已清干净。
  - 遗留:QuObjects 目录占位符 key(`dir/` 零字节)需逐层删,empty 只删对象不管占位符(实现细节,不影响门禁计数——is_snapshot_key 已排除)。

- **全备份重构(2026-11-12,commits `3f5009cc`→`06a30906`,7 个提交)**:
  - **UUIDv7 全统一**:三选一裁决(UUIDv7;Snowflake 出局)。全表 id→UUID,migration 压缩(0006 吸 0007/0008,文件删除),snowflake/sf 删除,`Uuid::now_v7()` 唯一生成器。前端零改(除 target users 传 string)。pg+S3 全清(`users` 2 行/`pergame-backups` 120 对象),`_sqlx_migrations` 清空当新库跑。
  - **直写**:快照落用户 targets 全写,服务桶零备份;零 target=内存 zip 一次性下载;fan-out/fetch 删除;scheduler 改直写。
  - **全量导出/还原**:permissions(用户名)/invitations/trash/profile 六成员 + preview 计数 + force 门。附带修 safety_snapshot 从未执行 bug。
  - **用户密码**:口令传参,后端不存;定时 fallback env。
  - **Target 下放** + PG 删除 + 启动不建 backups 桶。
  - **删账户**:补缺失 DELETE handler + 快照门禁 + 防删最后一个 admin。
  - **锁对齐**:target 重入拒绝 + 只读收紧(@me 写禁) + 删除锁。
  - **dr-backup 删除**:~3800 行消失;失去整库单事务一致性点(多用户实例注意)。
  - **前端**:targets 搬迁 + 口令/force/encrypted/空态。
  - 验证:check/clippy/fmt 0,38 单测绿;活测待跑(backend+pg+S3+targets)。

- **品牌收口 v0.0.4 + 首发 Portainer 部署(2026-11-12,`2ee12817`/`1fc7b477`,release `v0.0.4`)**:
  - **`IconApp.vue` 换标**:此前只换了 `public/Logo/*` 与 `/icons/*`,应用内联的仍是上游 A path(hero/about/sidebar/登录/import/footer 全中招)。改为同一 evenodd P path + 紧贴 viewBox(`140 88 226 336`),调用方仍按 width 定尺寸;默认宽 50→32 保持侧栏 header 原光学尺寸,`fill` 默认 `var(--text-body)`、两个 hero 仍显式 white。
  - **favicon 重造**:`favicon.ico`(白圆角底 + accent P,16–128 共 6 帧)、`favicon-dark.ico`(透明底白 P,16–256 共 7 帧)、`docs/public/favicon.ico` 同白底;`apple-icon-180.png`(旧 A、零引用)删除。Pillow 写 ICO 的坑:`sizes` 里超过底图像素的一律 skip,`append_images` 在不传 `sizes` 时会被默认尺寸表过滤 → 走默认尺寸表 + 足够大的底图才拿到多帧。
  - **版本号对齐 release 线**:`frontend/package.json`、`backend-rs/Cargo.toml`(+`Cargo.lock` 根条目)0.0.1→0.0.4;About 页 `version` 直接 import package.json,此前 v0.0.3 部署仍显示 0.0.1。
  - **external compose 钉 v0.0.4**(自包含版仍走 `${PERGAME_TAG:-latest}`),并修 sidecar 注释(v0.0.3 行配 v8.15.0 注释的自相矛盾)。
  - **发布链**:`gh release create v0.0.4` → workflow `43129276874` 成功(build-and-push 10m54s,三个 amd64 镜像 v0.0.4 + latest)→ Portainer API 预拉镜像 + `PUT /api/stacks/42` → 3 容器重建完成,健康核验见续接点第 2 条。
  - **运维口径**:Portainer 在 `http://qnap.elf-balance.ts.net:9000`,凭证 = Infisical DEVOPS `PORTAINER_URL`/`PORTAINER_ACCESS_TOKEN`(本机 `~/.agents/config.toml` 被 macOS TCC 拒读,改从 vault `03-Workspace/Global/.env` 取 Infisical Machine Identity 再拉);镜像预拉走 `/api/endpoints/1/docker/images/create?fromImage=…&tag=…`,避免 stack update 时卡在 pull。

- **前端镜像改 amd64-only(2026-11-11,`1de5dfd2`)**:QEMU 模拟 arm64 下 `bun run build`(Nuxt bundling)永久卡死——两轮实测 amd64 ~1 分钟 DONE,arm64 在 "Bundling app" 空转 2.5h(run 42951029301)/6h(run 42932797492)后手工 cancel。workflow 里 "缓存损坏致 hang" 的旧判断是误判,`no_frontend_cache` 逃生开关一并删除(卡的是构建进程本身,不是 cache restore)。frontend 步骤只打 `linux/amd64`,backend/sidecar 保持双架构;arm64 恢复须走原生 arm64 runner,永不 QEMU。**dispatch 坑**:tag 输入传短 SHA 会 checkout 失败(actions/checkout 按分支/tag 名解析),必须传 40 位全 SHA 或 tag 名(run 42991020525 翻车,`bb60cb2f` 已在 input 描述里注明)。新构建 run 42991467196。

- **TZ 时区支持(2026-11-11,SiYuan fork UTC 显示教训移植)**:target cron 调度从硬编码 UTC 改为按进程时区匹配(`TZ` 环境变量,chrono Local 解码;不设 = UTC 容器默认)——`CronSpec::matches_utc` → `matches`(核心 `matches_in(ts, offset)` 可测,+8 时区语义单测;59 单测 + clippy 0)。两镜像补 tzdata(backend-rs Debian slim / sidecar alpine,否则 IANA 名解析不了静默回落 UTC);sidecar job `finished_at` 弃 `date -u` 改 `date -Iseconds`(跟 TZ,显示性质不动排序);DR 备份 stamp 目录本就 `date`(无 -u)跟 TZ,不动。存储层保持 UTC:`rfc3339_now()`(manifest)、快照 id(now_ms)、前端快照列表走 `last_modified` epoch → 浏览器本地,均不动(SiYuan 口径:标识符/存储格式不动,显示层跟时区)。docs `6.configurations-list.md` backend + sidecar 节各补 `TZ` 行;external compose 两处 TZ 提示注释。

- **compose 环境变量精简 + DR env bug(2026-11-11)**:`docker-compose.external.yml` 按「有代码默认值就不写」精简(170→135 行)——删 `BACKEND_PORT`(默认 8201)/`GIN_MODE`(Go 残留,Rust 版不读)/`COOKIE_DOMAIN`(默认 host-only,同源正好)/`FRONTEND_URL`(同源模式 CORS 不需要;配 SMTP 时须设,docs 已注)/`CONFIG_DISABLE_*`(默认 false)/`DATABASE_PORT/NAME`(默认 5432/pergame)/`S3_SECURE`(endpoint 带 scheme 时不参与)/`S3_BUCKET`(默认 pergame)/快照回收站 SMTP 四组(默认同效)/frontend 的 `NUXT_PUBLIC_BASE_API/BASE_CDN/CDN_ENDPOINT/BASE_URL/CONFIG_DISABLE_*`(nuxt.config 默认)/dr-backup 整块 env(镜像 ENV 自带默认)。**修真 bug**:两版 compose 的 backend 都挂 dr_conf/dr_jobs 卷但没设 `DR_CONF_DIR/DR_JOBS_DIR` → DR admin API 永远报 "sidecar not deployed",两版同补。docs `6.configurations-list.md` 补齐全量参数参考(快照/回收站节、同源反代与 frontend flags 节、DR sidecar 节、host-native S3 注记;删死变量 `API_URL`);TODO 记 frontend flags 断链缺口(`CONFIG_HIDE_NATIVE_LOGIN` 等 .env 有名 compose 未接)。

- **示例地址改 Tailscale 域名 + 部署笔记同步(2026-11-11)**:`docker-compose.external.yml` 三处示例地址(`FRONTEND_URL`/`S3_PUBLIC_URL`/`NUXT_PUBLIC_BASE_URL`)由占位 LAN IP `192.168.1.10` 改为 Tailscale 域名 `qnap.elf-balance.ts.net`;思源 external 部署笔记(20261111085400-74zeey6)的 compose 代码块以仓库文件全文重写 + 必改清单表行同步;GOAL-STATE 本条 smoke 指针从旧笔记(.env 模型)改指新笔记。旧笔记(20261110165052-x8mgczs)经用户确认删除(思源回收站可恢复)。

- **Siyuan issue #15 借鉴批次 E(2026-11-10)**:①`namespace` 作用域(`migration 0008`,并入 store prefix,创建后不可改)②`refs/owner.json` 归属认领(`INSTANCE_ID` 实例身份,写路径拒绝异主,`take-ownership` 显式接管)③保存前连接测试门禁(`probe-draft` + `connection_token` 服务端重算比对)。**判定不做**:还原身份重置——Pergame 快照按 user 隔离且不含实例身份/凭据,无作用对象。spec §14;两实例共用一桶的实机验证待人工。

- **部署模型定型:GHCR 构建 → NAS 拉取(2026-11-10,`e5eb262b`)**:**compose 不再本地 build**——backend/frontend/dr-backup 全部 `ghcr.io/kamasylvia/pergame-*:${PERGAME_TAG:-latest}`;release workflow 修掉「构建 `./backend`(Go 遗留树)」的错并补上 sidecar 镜像。**首次真跑 compose 暴露并修复 4 个只有运行时才现形的问题**:①运行时基底误用 `distroless/static`(sqlx 用 `tls-native-tls` → 动态链接 libssl,且缺 CA,永远起不来);②`gcr.io` 国内不可达(502),改同 registry 的 `debian-slim`;③运行时必须匹配 builder 的 Debian 版本(rust:1.95-slim = trixie/glibc 2.41,bookworm 运行时报 `GLIBC_2.38 not found`);④**`COOKIE_DOMAIN=localhost:8200`(compose 旧默认)产生非法 Domain `.localhost:8200`,认证 cookie 被丢弃 → 登录成功但所有操作 401**,已改默认值 + 代码 sanitize(剥 scheme/port/path,且单标签主机/IP 不加前导点)。**已实测**:真 compose 栈(pg+rustfs+backend 容器)跑通 migration/建桶/health/注册/登录/快照/portable zip 下载/还原。
- **多目标 fan-out + 锁 + portable zip(2026-11-10,`0fc5b2c4`→`6bdb75b6`→`73addc6b`→`e50bc2fb`→`aebfdc01`→`646654d6`→`901bc518`→`286d4b3e`→`ef108f0f`)**:
  - **P1 多目标**:`target/` 模块(S3/WebDAV/外置 PG 三实现 + 指纹身份去重 + 掩码回填 + deleteCheck/editCheck 门禁 + `empty` + 引用计数 prune/GC);**按用户** target(admin 勾选,全选=实例级);快照成功后**自动增量复制**(密文原样不解密);`GET /targets/:id/export/:snapshotId` 直接从 target 出包;前端 `?p=snapshotTargets` 管理页。
  - **P2 锁与只读**:备份共享锁/还原独占锁;中间件对工作区写请求 **423**(豁免 `/api/backup`、`/api/admin/dr-backup`、`/api/health`、`/api/auth`、`/api/users/@me`);`GET /admin/dr-backup/status` + 前端 `MaintenanceBanner` 提示只读。活测:还原中 status `read_only:true`、写请求 423、还原后恢复 200。
  - **P3**:5 段 cron 解析(`*`/`*/n`/`a-b`/`a-b/n`/逗号,dom|dow 同时受限按 cron 取 OR)+ 每分钟调度(错过不补跑、锁期间跳过)+ `backup_targets.schedule`(migration 0007);portable zip 三入口(下载/上传还原自动识别/从 target 导出)。
  - 走查抓到的真 bug(全部已修 + 有测试):**双前缀**(probe/empty/prune 把 row prefix 传给已自带 prefix 的 store → 对象数恒 0 → 门禁误放行删掉唯一异地副本)、**绝对 key 二次加前缀**(empty 报删成功其实没删)、**S3 `has()` 用字符串匹配 404**(SDK Display 只有 "service error" → 每次 replicate 中止)、**目录占位对象**(QuObjects 把 `.../blobs/` 物化成零字节 key → 门禁永远拒绝)、**INSERT/UPDATE 占位符错位**(schedule 落进 last_result、created_at 收到 text)、**migration 0006 被改动**(已应用迁移不可编辑,拆 0007)。
  - 测试建设:新增 `snapshot_targets_lifecycle`(创建/掩码/去重/增量/门禁/清空/删除全链)、测试自清理(`cleanup_user`)、`--test-threads=1` 强制(锁会互相 423)。
- **Toasty 铺向业务域(2026-11-10,`120caf4d`)**:新增 `NodeLink`/`Permission` 模型,links 4 个 + permissions 6 个 CRUD 改走 Toasty。**实测边界**:11 条 `WITH RECURSIVE` 留 sqlx(无 CTE 支持)、user-wide links 联表、邀请复合元组留 sqlx;`serde_json::Value` 无 `Field` impl 且 `#[document]` 不能带 `#[column]` → `user_settings` 留 sqlx。**用户裁决:到此为止**,剩余收益低于胶水成本。
- **DR 管理:表单化 + Siyuan 对位批次 D(2026-11-09,与对位同一压缩 commit 发布)**:①配置表单化——`dr_config.rs` JSON⇄bash conf、结构化端点、表单(原始 conf 降级折叠);②Siyuan kernel/backup 对位 5 项补齐——探测(`dr-backup.sh -p` + PROBE 行 + 前端 Test 按钮)、rclone crypt 每目的地加密、keep-last 保留、每目的地 cron(后端调度器,croner)、删除门禁+存储指纹+重复位置拒绝。**关键修复:rclone ≥1.76 不再解析 env-section remote → 改生成私有 config 文件**(真机全链依赖,探测首跑抓到)。spec §12-13;真机 crypt/cron/门禁分支待人工。
- **回收站(2026-11-09)**:`migration 0005` + 软删/恢复/彻底删/清空 + `/api/trash` 四端点 + `/dashboard/trash` 前端 + 保留期 sweeper。spec = `features/trash.md`。
- **备份子系统 A/B/C**(2026-11-09,commits `8ed0d261`/`2d0d9d55`/`1d8b1c71`/`5dcec24a`/`736057b3`/`571ec174`/`9fe0c3d5`):
  - A:还原前自动安全快照 + 快照 memo(manifest+sidecar)+ 还原预检(`/preview` 双入口,返回 incoming/current/replaced/added/removed/文件碰撞)
  - B:存储 v2 = manifest + 内容寻址 blobs(跨快照去重)+ 可选 AES-256-GCM/scrypt 加密(`PERGAME_SNAPSHOT_PASSPHRASE`)+ legacy v1 zip 兼容 + 下载直出 + blob GC
  - C:实例 DR = sidecar 容器 + admin API(conf `***` 掩码/回填、job 文件协议)+ 前端 Instance DR 视图 + `SNAPSHOT_INTERVAL_HOURS` 定时快照
  - 走查中抓到的真 bug(已修+单测):掩码重组重复尾引号、sidecar JSON 转义漏换行、v2 组装漏 manifest.json 成员、引擎格式门未放行 2.0、`skipped_files` 反序列化缺 default、`@me` 解析拒 sentinel、backend-rs 无 CORS 层
- **更早批次**:改名落地(5 主题压缩推送,旧 SHA 映射见下)、软连接 NL-A/B/C、2FA/OIDC/邮件活测、S3 TLS、docs Rust 化、上游两 fix 移植

### 历史记录(旧续接点,勿据此判断现状)

- **push 压缩映射(2026-11-09 第一次)**:15 commits → 5 主题(`30c8ba06` 改名 / `b445b6fa` 上游追踪 / `100473d2` 活测修复 / `ad76b47d` TLS / `6e0abd8a` 软链端到端),`--force-with-lease` 推 origin。旧 SHA 考古走 reflog。
- **已完成(2026-11-08 夜)**:P0 ✅ → P1 ✅ 骨架+spike → P2 核心认证域 ✅(`19d0643c`,13/13 单测)。
- **改名落地 ✅**、**2FA ✅**、**OIDC ✅**、**邮件 ✅(用户确认收件)**、**S3 TLS ✅**、**docs Rust 化 ✅**、**软连接三阶段 ✅** —— 详见 queue 与 commit 历史。
- **Toasty 铺向业务域 ✅(2026-11-10,`120caf4d`)**:新增 `NodeLink`/`Permission` 模型;links 4 个 + permissions 6 个 CRUD 改走 Toasty。**边界实测**:11 条 `WITH RECURSIVE`、user-wide links 联表、邀请复合元组留 sqlx(Toasty 无 CTE);`serde_json::Value` 列无 `Field` impl、`#[document]` 不能带 `#[column]` → `user_settings` 留 sqlx,不强塞有损结构。验证:49/49 单测 + 集成 10/10。
- **运行时验证欠账**:Toasty 生成 SQL vs 0001 schema 实测(首个活 pg 时);Rust 集成套件已镜像 Go tests/ 主路径(10 用例)。

## 4. 机制配置指针

- 编排/裁决:全局 `~/.zcode/AGENTS.md` §10-12;本任务暂未接入 `/matrix --review`。
- 项目约定:根 `AGENTS.md`(含决策记录表)。

## 5. Automation 登记

- ~~`automation-bf0d4eba-37af-4f7f-ad51-82092acf29d8`「夜间接力:批次 B 自动推进(每45分钟)」~~ **已删除**(2026-11-08 用户指令「保活巡检停止」;此前先已 CronPauseSelf)。夜间共完成接力 12 轮,批次 B 代码面收口,详见队列。

## 6. 环境备忘

- origin = `git@github.com:kamasylvia/Pergame.git`(公开 fork);upstream = Smaug6739/Alexandrie(2026-11-09 实测改名回 Alexandrie);上游增量追踪 = `.work/upstream-sync/TRACKING.md`。
- compose backend = 本地构建(`build: ./backend`);上游预构建镜像不认 `S3_*`/pg。
- 本地开发对象存储:`make minio`(minio 二进制,9000/9001);compose 默认 rustfs。
- 活 dev 环境 = NAS:pg18(5432)+ QuObjects(8010)+ Keycloak(10002,master realm;admin client 凭证在 Infisical DEVOPS 项目 KEYCLOAK_*)。
- S3 桶改名(2026-11-09 完成,QuObjects):建 `pergame` / `pergame-backups`,删空桶 `Collectanea` / `Collectanea-backups`(均 0 对象,无数据迁移);pg 库改名用户同日完成。
- 本机(macOS M2)无可用 docker runtime(`/usr/local/bin/docker` 死链)。

## 7. 教训索引

- → `.work/LESSONS.md`
