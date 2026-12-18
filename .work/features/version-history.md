# 笔记版本控制调研:思源怎么做

> 调研对象:思源主仓 `kernel/model/history.go` / `history_document.go` /
> `history_snapshots.go` / `repository.go`(2026-12-18 读 HEAD)。
> 结论三句话:思源没有「一篇笔记的版本链」,而是**两层快照**——
> ① 文件级历史(轻,秒级回滚);② 整库快照(重,整库恢复)。
> 两层都只存原始文件字节,不存条目版本。

## 一、L1:文件级历史(File History)

**存储**:工作区 `history/<时间戳>-<op>/` 目录下,按笔记原来的相对路径保存文件字节镜像:

```
history/
  2026-12-14-150405-update/   ← getHistoryDir("update") 生成
    <boxID>/<doc>.sy          ← 原 .sy 文件原样拷贝
  2026-12-14-151205-delete/
  2026-12-14-152010-sync/
```

- **触发方式有两种**:
  1. 定时生成:后台协程 `AutoGenerateFileHistory()` ,`historyTicker` 按 `Conf.Editor.GenerateHistoryInterval`(**默认 10 分钟**,上限 1440)触发 `GenerateFileHistory()`:只扫「上次生成之后被改过的文件」(`boxLatestHistoryTime` 水位线),整份拷进历史目录。资源文件同理(`generateAssetsHistory`,但跳过已索引的大文件)。
  2. 操作前打点:文档删除/格式化/同步/替换/大纲调整等危险操作前,`generateOpTypeHistory(tree, op)` 立即存一份,op 枚举:`clean/update/delete/format/sync/replace/outline`。回滚/UI 上能看到这次操作是什么(`HistoryItem.Op`)。
- **索引**:生成后 `indexHistoryDir()` 把每个历史项解析成标题/路径/op 写进独立的历史数据库(`sql.DeleteOutdatedHistories` / `InitHistoryDatabase`),供全文搜索(`FullTextSearchHistoryGroups` / `FullTextSearchHistoryItemsPage`)和分页列表。所以 UI 不是扫文件给前端猜,而是查库。
- **保留**:定时清理 `clearOutdatedHistoryDir()` 按 `Conf.Editor.HistoryRetentionDays`(**默认 30 天**)删过期时间戳目录 + 清历史库。注意是很整块地删目录,不是按文件数 LRU。
- **恢复**:`GetDocHistoryContent` 读历史 `.sy` → 解析成只读文档给编辑器预览(支持搜索词高亮);回滚走的是「先把历史树写回工作树、再重索引」的路径,是整文档替换,没有「恢复到某一段」的部分回滚。加密笔记本存密文 `.sy`,查看/回滚时按历史路径里的 boxID 解密。
- **手动触发**:`CreateDocHistory(id)` API 也能为单篇文档提前存一份(给插件/脚本用)。

**本质**:L1 是「定期把改过的文件拷一份」——不是版本链,是**文件镜像 + 时间戳库**。单篇回滚其实也是整文件替换。

## 二、L2:整库快照(Repo Snapshot / data repo)

**底座**:`github.com/siyuan-note/dejavu`——思源自研的**类 git 对象库**(对象 = 内容寻址的 blob/index/tag 实体,存在工作区 repo 目录下)。Go 依赖锁定在 `v0.0.0-20261209100637-f0b50a13a8e7`。

- **快照**:`repo.IndexWithOptions("memo", fullCheck)` 把整个工作区当前状态打成一个 index(类似 git commit),可加备忘(`memo`)。`GetRepoSnapshots` 按页列出;`setSnapshotMemo` 改备注。
- **恢复**:`checkoutRepoSnapshot()`:先 `IndexWithOptions("Backup before checkout")` **给当前状态自动存一份备份**,再 `repo.Checkout(id)` 整体切过去。没有增量合并。
- **单文件取**:`OpenRepoSnapshotFile(fileID)` / `RollbackRepoSnapshotFile(fileID)` 可以只取/只回滚快照里某一个文件,不用整库 checkout——这是 L2 唯一「单篇」入口。
- **标签**:体现在 `refs/tags` 目录,tag 指向 index;带 tag 的快照在历史列表里被单独识别(「正式备份」)。
- **云同步**:快照可推到 S3/WebDAV/本地 Provider(`UploadCloudSnapshot`/`DownloadCloudSnapshot`),加密(key 在 `Conf.Repo.Key`)。
- **保留策略**:`AutoPurgeRepoJob` 每 12h 跑(`autoPurgeRepo`),按 `Conf.Repo.IndexRetentionDays`(**默认 180 天**)分组保留:**保留窗口内按天分组、每天只留少数 index**,超期整批删。这也是思源历史列表为什么「近几天密、老日子稀」的原因。
- **云端索引校验**:云端快照下载前会校验完整性/解密,不是直接解压。

**本质**:L2 是**整库快照 + 对象库去重**。类 git 但不复用 git 协议,格式是 dejavu 私有的。

## 三、UI 层

- 「历史」面板(`app/src/history/`):搜索历史(关键词/笔记本/op 过滤)走 `searchHistory` / `getHistoryItems`,读某个历史项走 `getDocHistoryContent`,可预览、可 diff(`docDiff.ts`)、可回滚。
- 「数据仓库 / 快照」面板(`repoPanel.ts` 等):列快照、建快照、下载/上传云、按文件回滚、清云端老快照(`repoPurge.ts`)。
- 两块 UI 并列,用户视角其实是一个「历史」入口里分「文档历史 / 数据仓库」两个页签。

## 四、两个层面的成本(对 pergame 的参照)

| |思源 L1(文件历史)|思源 L2(整库快照)|pergame 现状|
|---|---|---|---|
|触发|10 分钟定时扫改过文件 + 危险操作前打点|手动建 / 同步前|整库定时快照(SNAPSHOT_INTERVAL_HOURS)|
|存储|整文件字节拷贝,30 天|对象库去重 + tag,180 天分组保留|整库 zip → S3/WebDAV,保留 10 份|
|粒度|单文件,但恢复是整文件替换|单文件取/回滚是例外,主体整库 checkout|只有整库 restore|
|索引|独立历史库,全文搜|对象库 index/tag 接口|无|

## 五、pergame 该怎么借鉴(给后续 issue 的输入,未拍板)

1. **单篇版本先做 L1 形态**:`node_revisions`(或直接落 S3)表存 `{node_id, ts, op, content 全量}`;触发:每次保存且距上次 > N 分钟才落一份(思源的 10 分钟水位就是这个思想,避免每次击键一版);删除/导入/同步覆盖前强制打点并标 op。**不要每次编辑都存一版**——会把库胀爆。
2. **恢复 = 整篇替换 + 顺带把当前版先存一份**(思源 checkout 前自动备份,apply 到单篇)。
3. **保留策略直接抄**:保留 30 天,按天分组稀疏化(近密老疏),不要无限堆。
4. **UI**:历史面板按单篇入口(文档工具栏「历史」),列表按时间分组,点开只读预览 + 「恢复此版本」按钮;恢复前二次确认。不要做 diff(内容差异展示先不做,后续增强)。
5. **L2 不动**:整库快照/重建已经覆盖,后面如果要做「单文件从整库快照里取」再议,别和单篇版本混。
6. **附件**:图片/PDF 这类资源先不动版本(只存引用);后期要做再说。
7. **并发写时 op 前打点 = 写者互为回滚源**:知识 wiki 是多 analyzer 并发写同一目录,版本链兼任并发仲裁+恢复。update 冲突时 L1 恢复就是合并手段(先存当前版再 CAS 覆盖),无需单独的 write lock。

> 关联:`2026-12-18` 的 knowledge-wiki issue 引用了这份思源 L1 作为版本控制节的原型,修订版在该 issue。

## 参考文件

- 定时生成:`kernel/model/history.go:55-101`(`AutoGenerateFileHistory`/`GenerateFileHistory`)
- 打点源:`kernel/model/history.go:1317-1335`(`generateOpTypeHistory`)
- 索引:`kernel/model/history.go:1425`(`indexHistoryDir`)
- 清理:`kernel/model/history.go:1189-1238`(`clearOutdatedHistoryDir`)
- 配置默认:`kernel/conf/editor.go:221-222`(间隔 10 分钟 / 保留 30 天)
- 快照:`kernel/model/repository.go`(`checkoutRepoSnapshot`, `repo.IndexWithOptions`)
- 保留:`kernel/model/repository.go:73+`(`autoPurgeRepo`,默认 180 天)
- API:`kernel/api/history.go` / `kernel/api/repo.go`
- UI:`app/src/history/history.ts`、`repoPanel.ts`
