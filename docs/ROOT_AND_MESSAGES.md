# 本地 Root 自动执行与消息长按菜单

基线：`givsk983/MinHarness`，`main` 源码 ZIP 注释中的 commit 为
`b2f0f3a6428776d24a267eb8ca105e91375302d7`。保留上游版本元信息 `0.5.2 / versionCode=7`。

## Root / Shell 策略

默认 `shell_approval_mode = "dangerous_only"`，覆盖 `safe_gui` 和 `full_auto` 下的本机
`shell` 及 `job_start(kind="shell")`。普通查询和未命中规则的常规写入直接执行。

- `id`、`getprop`、`dumpsys battery`、只读系统参数查询、普通目录创建/文件复制等自动放行。
- 删除、清应用数据、刷写/格式化、重启、关闭 SELinux、系统关键目录写入、脚本解释器执行、
  `find -delete/-exec` 等命中规则后走现有批准/驳回卡片。
- 危险命令使用 `Critical` 等级，逐次确认；先前的“本会话允许”不会代替这次确认。
- 自定义驳回片段优先于自定义审批片段及内置规则。
- `observe_only` 保持禁止 Shell 执行。
- `always` 恢复上游严格模式：原有逐次审批与硬拦截继续生效。

设置入口：**设置 → Root 与 Shell 审批策略**。

```toml
[policy]
mode = "safe_gui"
shell_approval_mode = "dangerous_only"
shell_approval_patterns = ["setprop persist.demo"]
shell_denied_patterns = ["pm clear com.example.important"]
```

规则是忽略大小写、归一化引号/反斜杠/空格后的**字面片段匹配**，不是正则。
设置页每行一条；清空自定义规则仅清空额外规则，内置危险规则继续保留。
运行中任务使用启动时的策略快照，新设置从下一次任务起生效。

这是静态启发式风险判断，不是完整 Shell 解释器。变量拼接、未知二进制、动态生成的脚本等
可能超出静态识别范围。内置规则集中在 `crates/mh-policy/src/shell_policy.rs`，便于维护。

本次只调整应用内部本机 Shell 审批；支付/GUI、SSH、隐私、联网策略保持原样。
KernelSU/Magisk 等 Root 管理器的首次授权及其授权期限，仍由管理器控制。

## 长按消息

用户输入和助手答复长按后可选择：

1. **复制**：复制当前消息全文，运行中也可使用。
2. **撤回并编辑**：移除选中回合及后续回合，并将该轮原始输入文本放回输入框。
3. **删除此轮及后续**：同步移除消息、AI 上下文及后续回合/步骤检查点。
4. **从此处开分支**：以该回合结束时的上下文创建新会话并切换过去，原会话保留。

编辑按**完整回合**处理，避免拆断 assistant tool-call 与 tool-result 配对。
撤回会恢复系统提示词和该轮之前的真实上下文；它不会执行设备操作的反向命令。
截图、附件、溢出输出沿用原有会话资产留存策略；整个会话删除/留存清理时一并清理。
撤回放回的是输入文本，附件按需重新选择。

透视当前屏幕等本地临时消息只显示复制，避免错误编辑前一个真实回合。
任务运行、消息编辑或历史加载期间，编辑入口/发送入口进行互斥检查；服务端同时以任务锁
保护编辑、删除会话、旧版分支和压缩接口。

旧版本历史优先用现有回合快照；缺少新快照时，从持久化起始事件和精确步骤检查点重建边界。
缺少精确边界时保留原记录并返回原因，不从显示文本猜测上下文。

接口：

```http
POST /api/sessions/<session_id>/turns/edit
Authorization: Bearer <existing_daemon_token>
Content-Type: application/json

{"turn": 2, "operation": "recall"}
```

`operation` 支持 `recall`、`delete`、`fork`；`turn` 从 1 开始。
运行中返回 `409`；非法参数/缺少边界返回 `400`；走现有 API 鉴权和 CSRF 中间件。

## 构建

保持零 Gradle / 零 AndroidX。新增的 `serde_json` 仅为 `mh-policy` 测试依赖，复用 workspace
现有版本；生产代码没有新增外部依赖。

```bash
cargo test --workspace --locked
bash scripts/build-apk.sh --rebuild-rust
```

仓库新增 `.github/workflows/custom-apk.yml`，可在自己的仓库 Actions 中运行
**Custom APK - Root policy and message actions → Run workflow**。
它安装 SDK 36、NDK 27，运行完整 Rust 测试，再使用上游脚本重编 Rust + APK，上传
`MinHarness-custom-apk` artifact（APK、测试/构建日志、SHA-256）。

工作流沿用上游本地 debug 签名流程，生成的 APK 与既有安装包之间的覆盖安装取决于签名匹配。
源码包不包含签名私钥、API Key、用户配置或聊天数据。

## 已验证与待验证

本次实际执行：

- 真实策略源码和 Android 值类型组成的隔离 Rust 测试：**30 passed**。
- 真实对话存储、分支源码和真实 Axum 0.7.9 handler 的隔离测试：**5 passed**。
  覆盖回合撤回、旧历史重建、原会话不变、分支状态、事件/检查点一致性、HTTP 参数校验和运行中 `409`。
- 全部原生 Java 源码（含真实 Xposed shim 与 aapt2 生成的 `R.java`）Java 11 编译通过。
- aapt2 资源编译/链接通过，全部 Java 字节码 D8 转换通过。

Rust 隔离测试通过公共 Rust Playground 执行，依赖缓存版本与项目 lockfile 不完全相同，
不是 `cargo test --workspace` 的替代验收。完整 daemon 的鉴权/config 集成回归测试已追加至
`crates/mh-daemon/src/web/tests.rs`，随完整 workspace 测试执行。

当前手机普通 Shell 缺少可直接执行的 `cargo` 和完整 NDK 构建环境；完整 workspace 测试、
修改版 ARM64 Rust daemon、完整 APK、安装/真机交互测试仍待完整构建环境验证。
本地生成的 `classes.dex` 仅是前端编译验证产物，不代表可交付的完整修改版 APK。

## 云端完整验收（取代上面的待构建状态）

- Fork：[ljy13691882678/MinHarness](https://github.com/ljy13691882678/MinHarness)。
- [成功构建日志](https://github.com/ljy13691882678/MinHarness/actions/runs/48978353407)，
  [APK artifact](https://github.com/ljy13691882678/MinHarness/actions/runs/48978353407/artifacts/16618781152)。
- 构建源提交：`c2807ab10315ea60c4f61142e1bd76294c93b57b`。
- 完整 `cargo test --workspace --locked`：**197 passed; 0 failed; 3 ignored**。
- 完整 `bash scripts/build-apk.sh --rebuild-rust`：成功，包含重新编译的 ARM64 Rust 后端。
- APK：`7,890,684` 字节（`7.525 MiB`，在 roadmap 的 `7.6 MiB` 上限以内）。
- APK SHA-256：`d7d0b09c7b73715b67a0792ca0b255d46ceec517001bcaf5420f13f99fe963ae`。
- v3 签名及 16 KiB 对齐在 CI 和下载后分别校验通过；内置后端哈希与 CI 清单一致。
- 安装、真机长按菜单及实际 Root 交互尚未实测；3 个硬件相关测试保持跳过。
- 该 APK 使用构建时生成的独立 debug 签名。覆盖现有安装包取决于签名匹配；若安装器提示
  签名冲突，先备份原应用数据，再选择安装方式。重复云构建默认会生成另一把 debug 密钥。

完整日志与哈希见 `validation/cloud-*.txt`。原版下载链接仍指向上游发布包，
定制版请从本节指定 artifact 下载。

## 修订 2：按用户指定的窄清单审批

本节覆盖前文第一版宽泛的“危险命令”定义。默认 `dangerous_only` 现改为**破坏整片数据的
明确清单**，而不是 Root 风险启发式判断。

- 仅格式化 data/userdata、清空整个内部存储、恢复出厂、擦除整片用户数据等命令触发审批。
- `su`、`sh/python`、重启、改权限、系统写入、单个应用卸载/清数据、删除普通文件/子目录、
  模块安装/管理等均不因 Root 而审批。专用 Root 工具和 Shell/后台 Shell 使用一致规则。
- 显式 `always`、用户额外审批/驳回规则仍保留；只读模式仍只观察。GUI/支付、SSH、
  隐私与联网规则保持独立。
- `storage_wipe.rs` 只检查可见命令、常见 `su/sh -c` 内层和字面变量赋值；不把未知脚本、
  编码载荷或执行程序内部行为猜测成清单命中。普通指令默认放行。
- 包版本升级为 `0.5.2-rootlist.2 / versionCode=8`。

### 修订 2 签名事实与覆盖安装

现有已安装旧包的证书指纹：
`7224a61675652dc25d1d28899fbae900955fe32e2743af1e3ccd18852efdcac1`。
旧构建未上传或保存该私钥；已核查旧 artifact 无 keystore、Actions cache 为 0、仓库原无
签名 Secrets。证书/公钥不等于签名私钥，因此本次新包不宣称与旧包同签名。

本次固定签名证书：
`6dc1fafbf5974a925f102154cc6a4c609546ee9a3fc736c3eef7f7a5ebbc4ba4`。
其私钥和密码经 GitHub 仓库公钥封装后存入 Actions Secrets，构建从临时目录恢复，构建后清理。
工作流验证指纹一致，缺失签名材料即构建失败，不临时生成另一把密钥冒充可覆盖版本。
同包名 + 固定签名 + 非降低版本号，可支持**本次固定签名版本之后**的保留数据覆盖更新；
现有旧签名包到本次版本的迁移尚不满足同签名覆盖条件。
私钥/密码不进入仓库、日志、源码包或 APK artifact；PR 不读取签名 Secrets。
