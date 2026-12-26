Updated 2026-12-26 (**「neuron 本包自身的编译级判据」—— 补上 2026-12-26 那把刀留下的唯一欠账** —— 而这一刀真正的收获：**「红在哪一层」要分清是**代码红**、**布局红**、还是**命令行红**（三条各占一格）**与**「编译级读数只认**本包自己**的 `cargo`，桌面整包那次的绿只算旁证」** —— 用户原话「合并推送清理打包」＋协调侧派单（neuron 本包编译级判据），本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

> 信封：epoch=2026-12-26 | authority=measured（cargo 实跑退出码 ＋ git blob 逐字比对 ＋ 官方取号工具实跑 ＋ 三面扫描实跑）| scope=repo | source=协调侧派单「neuron 本包自身的编译级判据」＋用户 2026-12-26「合并推送清理打包」 | 改动=neuron〔**改** `AGENTS.md`（本条）〕—— **未动任何 Rust 代码**｜未新增第三方依赖｜未改任何面形状｜未改写任何已推历史 | 读数=见下 | status=active | supersedes=none

① **✅ 这一刀落了什么** —— 本条占 **U+3E4F（㹏）**。
　❶ **自建同层临时家族树**（不落任何仓根）—— 根目录 `%TEMP%\nsc-20261226`（系统临时目录）⇒ ⇒ 里面三个**兄弟**：`neuron/`（自建克隆，HEAD `e018e9b6`，树 `a63fa9d6`）／`synapse/`（自建克隆，HEAD `e14a9a5`，**匹配出包树那份兄弟仓**）／`shadow/fixtures/neuron-asr-upstream-golden.json`（**从 iBLOC/shadow 的已跟踪文件逐字复制**，blob `ca6a98f8…` 逐字一致）⇒ ⇒ 三条路径依赖 `../synapse/crates/{privacy,modalities,languages}` 与那条 `include_str!("../../shadow/fixtures/…")` **同时**被满足 ⇒ ⇒ **没改任何测试文件、没伪造任何夹具**。
　❷ **夹具到底在哪（第一格结论）** —— 它**在 iBLOC/shadow 仓里、且是已跟踪文件**（`git ls-files` 命中 `fixtures/neuron-asr-upstream-golden.json`；shadow HEAD `0b84e958` 与 `origin/master` `7d5a0872` 两处 blob **逐字相同** ＝ `ca6a98f8…`）⇒ ⇒ 但**那把刀用的那棵树里没有它**：`C:\ct\br\shadow` **不是 git 仓**（`git status` ⇒ 「not a git repository」，EXIT=**128**；该目录下只有 `.worktrees/`，里面四份 shadow 工作树**确实各有一份**夹具，但**不在测试解析的那个相对位置**）⇒ ⇒ `include_str!` 在**编译期**按**测试文件所在目录**解析 `tests/../../shadow/fixtures/…` ⇒ ⇒ 落到**不存在的兄弟目录** ⇒ ⇒ **os error 3** ⇒ ⇒ **是布局红，不是代码红**。
　❸ **`cargo test` 那条红是命令行拼法红（第二格结论）** —— 那把刀的监督脚本写的是 `cargo test --lib -- accel --test-threads=1 --locked` ⇒ ⇒ `--locked` 落在 `--` **之后** ⇒ ⇒ 被**测试二进制**接走 ⇒ ⇒ `error: Unrecognized option: 'locked'`（EXIT=101）⇒ ⇒ 正确写法是把它放到 `--` **之前**：`cargo test --lib --locked -- accel --test-threads=1`。
　❹ **编译级读数取到了（本刀这一格）** —— 见 ③。

② **⚠ 真撞（三条）** ——
　❶ **「同一个目标 sha 的两笔」不是同一棵树** —— 派单里写的「`e018e9b6` 与 `b0556cf9` 的 Rust 代码逐字相同，差异只在 `AGENTS.md`」**实测不成立**：`git diff --stat b0556cf9 e018e9b6` ⇒ ⇒ **25 个文件、1822 增 26 删**（其中 `src/` 下 **18** 个：KWS 那一族 ＋ `src/capabilities/catalog.rs` ＋ `src/server/*`）⇒ ⇒ 真正「只改 `AGENTS.md`」的是**改号那一笔自己**（`4ef1c58 → e018e9b6` ⇒ ⇒ `AGENTS.md` 一个文件、17 增 2 删）⇒ ⇒ **历史绿读数（树 `94c6a491` ＝ `b0556cf9`）不能当本刀目标树（`a63fa9d6`）的读数** ⇒ ⇒ 这一刀必须**自己跑**。
　❷ **「lib 本体编过了」不等于「命令绿」** —— 上一轮 `cargo test --lib` 的**编译段其实成功**（`Finished test profile in 1m 12s`、67 条 warning、**零 lib error`）⇒ ⇒ 红在**测试二进制拒绝参数** ⇒ ⇒ 那一轮的绿（编译）已经在手，红是**用法**不是**代码**。
　❸ **夹具那条红只影响 `--tests` 档** —— `cargo test --lib` 只编 lib 目标 ⇒ ⇒ 那条集成测试**根本不会被编**；而 `cargo check --lib --tests` 会编它 ⇒ ⇒ **同一棵树上两条命令的成败口径不同**（一条要夹具、一条不要）⇒ ⇒ 记读数必须**分命令写**。

③ **⚠ 读数（分档，不许用低档冒充高档）** ——
　❶ **编译级✔（本刀自跑，本包自身）** ——
　　❶ `cargo check --lib --tests --locked -j 1`（cwd ＝ 临时家族树的 `neuron/`）⇒ ⇒ **EXIT=0**，耗时 67.1 s。
　　❷ `cargo check --lib --tests --locked --offline -j 1`（同树）⇒ ⇒ **EXIT=0**，耗时 2.8 s ⇒ ⇒ **offline 档也跑得通** ⇒ ⇒ 缺的不是 registry 缓存。
　　❸ `cargo test --lib --locked -- accel --test-threads=1`（**`--locked` 在 `--` 之前**）⇒ ⇒ **EXIT=0**，耗时 89 s ⇒ ⇒ `test result: ok. 117 passed; 0 failed; 1 ignored; 0 measured; 1310 filtered out; finished in 0.52s`。
　　❹ `cargo test --lib --locked -- --test-threads=1`（**全量 lib 单测**：证明不是只有 accel 那一族绿）⇒ ⇒ **EXIT=0**，耗时 224.5 s ⇒ ⇒ `test result: ok. 1411 passed; 0 failed; 17 ignored; 0 measured; 0 filtered out; finished in 220.89s`。
　❷ **编译窗纪律（实读）** ——
　　❶ 本刀自写监督脚本（副本留档 `C:\Projects\iBLOC\.local\tools\neuron-selfcheck-supervisor.ps1`，日志落 `C:\Projects\iBLOC\.local\logs\neuron-selfcheck-20261226.log`）逐 **15 s** 探窗，判据＝`cargo/rustc` ＝ 0 **且** 空闲内存 ≥ 2048 MB，**连续 4 次（60 s）** ⇒ ⇒ 16:48 起窗被**另一把刀**占着（`cargo build --release --bin encephalon-server --no-default-features --features "agent-runtime,hippocampus,ziti" -j 2`，target ＝ `C:\ct\brainserver\release`）⇒ ⇒ **未抢窗、未终止任何人的进程**。
　　❷ 窗口一开即**串行 `-j 1`** 跑完四条命令 ⇒ ⇒ 全程只在本机**自建**的临时家族树里编（`CARGO_TARGET_DIR=C:\ct\neuron-check` ＝ 上一轮留下的**可复用产物目录**，只读复用其依赖产物）⇒ ⇒ `C:\ct\br\neuron`（桌面整包刀正在读的那份克隆）**HEAD 与工作树内容一个字节未动**。
　　❸ **旁证不算数** —— 桌面整包那次（Bevy/wgpu 段 EXIT=0）**只**证明那一版的代码编得过 ⇒ ⇒ 不许拿它当 neuron 本包 `cargo` 的绿。
　❸ **判据级✔（五道闸，A/B 逐条）** ——
　　❶ 五道闸 ＝ `check-accel-device-identity` ／ `check-model-catalog-contract` ／ `check-engine-impl-availability` ／ `check-embedding-dims-declared` ／ `check-engine-recommendation-contract`。
　　❷ **A 侧基线＝未动的 `e018e9b6` 那棵**（临时家族树里的原始检出）⇒ ⇒ 五道 **全 EXIT=0**。
　　❸ **B 侧＝本刀落笔后的工作树** ⇒ ⇒ 五道 **全 EXIT=0** ⇒ ⇒ **零新增红**。

④ **⚠ 纪律自查** ——
　❶ **主检出那 52 项在飞面一件未动** —— 推前推后 `git status --porcelain` **同数同形**（52 项），逐件 SHA-256 取证（169 条目，落 `C:\Projects\iBLOC\.local\logs\neuron-inflight-hashes-before-20261226.txt` 与 …-after-…）⇒ ⇒ **逐字一致**。
　❷ **本地 `main` 刻意不推进**（仍 `5823151`）＋ 落笔那一刻 **`origin/main` 仍是陈旧的 `481bbfa`**（见 ⑤ 工具那条「本机追踪引用陈旧」提示）⇒ ⇒ 本刀落笔**在隔离工作树**里做（`.worktrees/ledger-selfcheck-20261226`，分支 `feat/ledger-selfcheck-20261226`，基点 `e018e9b6`）⇒ ⇒ **零 reset／零 read-tree／零 checkout-index -f／零 restore／零 stash／零 checkout**。
　❸ **gitconfig 与 remote 配置零改动**（全局 **4** 行、仓级 **15** 行，推前推后逐字一致；`remote.origin.url` 仍 `https://github.com/iBLOC/neuron.git`）｜零 force｜**只推一条 ref**（`refs/heads/main`）｜默认路径｜无 sudo｜未起停任何常驻应用｜未终止任何人的进程。
　❹ **台账取号纪律** —— 见 ⑤。

⑤ **⚠ 圈码：本条占 U+3E4F（㹏）** —— 官方口径（跨机台账占号预检工具 `scripts/ledger-remote-codepoints.mjs`，落笔前**实跑**）⇒ ⇒ 负控 ＝ **U+3E47** ⇒ 字形命中 **16** ／ 码位串命中 **40** ⇒ ⇒ ⇒ **扫描器不是恒零的假读数** ✔｜**父仓水位 ＝ U+3E47** ⇒ ⇒ 候选窗 ＝ 它之上的**八枚**（U+3E48 – U+3E4F）⇒ ⇒ **逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ **U+3E48 已被占用**（命中源含**远端 neuron main@e018e9b6** 那本，字形 2 ／ 串 7 ⇒ ⇒ **跨机那一面本机家族根当时看不见**）｜**其余七枚（U+3E49 – U+3E4F）全双零**（字形 **0** ／ 串 **0**）⇒ ⇒ 取**窗内最高的一枚双零** ＝ **U+3E4F**｜工具 **EXIT=0**｜远端 **18** 仓读到 **12**、**盲区 0**｜⚠️ 工具同时提示「**本机追踪引用陈旧**」：neuron 本机 481bbfac ／ 远端实况 e018e9b6 ⇒ ⇒ 取号以**远端实况**为准（这一格由本刀**自己**的 `ls-remote` 复核过）｜**独立第二遍双查（自写扫描器，字面 split 计数，禁正则）** —— 面＝① 本机家族根 **213** 本 AGENTS.md ＋ ② `iBLOC/shadow` 远端 master 的父仓／桌面端两本 ＋ ③ `iBLOC/neuron` 远端 main 本本 ⇒ ⇒ 逐枚双零复核一致（**负控**：U+3E48 串 7 ／ 字形 2、U+3E40 串 29 ／ 字形 12、U+3E38 串 36 ／ 字形 25 ⇒ ⇒ **非零** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔）｜⚠️ **一刀一号、跨仓同号**｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）｜⚠️ 本刀**不退役任何号** ⇒ ⇒ **没有删除声明**（仓规的删除声明只在上头有退役时才写）。

⑥ **⚠ 仍然欠着的** ——
　❶ **真机级四格**（EP 初始化成功／tok-s／显存占用／驱动矩阵）—— 欠一次 Windows 整包出包；本刀**只补编译级**。
　❷ **出包级** —— 本刀**不编包**（不在本刀授权面内）。
　❸ **`asr_upstream_parity` 那条集成测试** —— 本刀只让它**编得过**（夹具到位）⇒ ⇒ 它本身要 `--features candle` ＋ 本机真权重才跑得起来 ⇒ ⇒ **它仍然是 ignored**，本刀**不取**它的那格读数。
　❹ **主检出的 `AGENTS.md` 同步** —— 主检出那 52 项在飞面**不碰** ⇒ ⇒ 本条只落在远端 main 上；主检出那份由**别的刀**同步。

Updated 2026-12-26 (**「GPU 硬件信息一律进程内读」（cudarc ＋ nvml-wrapper）那一刀的**台账补记** ＋ 推远端复核：这两笔**早已在 GitHub main 上** ⇒ ⇒ 本刀推不上去、也**不需要**推** —— 而这一刀真正的收获：**「远端 main 的水位比本地克隆的 `origin/main` 高 9 笔 ⇒ ⇒『快进 2 笔』那一句读数是**假前提** ⇒ ⇒ 推之前先判**祖先**」**与**「台账可以缺 ⇒ ⇒ **推之前必须先查台账**」** —— 用户 2026-12-26 14:3x 指示「合并推送清理打包」＋协调侧 14:1x 派单（neuron 那两笔要不要推 GitHub main），本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

> 信封：epoch=2026-12-26 | authority=measured（ls-remote 实读 ＋ 祖先判定实跑 ＋ reflog 实读 ＋ 树哈希实算 ＋ 家族根双查）| scope=repo | source=用户 2026-12-26 14:3x「合并推送清理打包」＋协调侧派单 | 改动=neuron〔**改** `AGENTS.md`（本条）〕—— **未动任何 Rust 代码**｜未新增第三方依赖｜未改任何面形状｜未改写任何已推历史 | 读数=见下 | status=active | supersedes=none

① **✅ 这一刀落了什么** —— 本条占 **U+3E48（㹈）**。
　❶ **台账补记（此前**没有条目**）** —— `11b07ea` ＋ `b0556cf9` 两笔**一个字节都没碰 `AGENTS.md`**（`git show --stat` 逐笔核过：两笔都是 19 个文件，**无 `AGENTS.md`**）⇒ ⇒ 本仓台账里**查无**「GPU 硬件信息一律进程内读」这一条（`git show 481bbfac:AGENTS.md` 里 `11b07ea`／`b0556cf`／「进程内读」**逐字零命中**）⇒ ⇒ 本刀**补记**这一条（这一刀是**台账补记刀**；代码那一刀本身早已合线并推远端）。
　❷ **推远端复核的结论 ＝ 这两笔早已在 GitHub main 上** —— GitHub main 尖端 `481bbfac` 的**第一父提交就是 `b0556cf9`**（`git log --format='%H %P' -1 481bbfac` ⇒ 双亲 `b0556cf9` ＋ `b6d8745`）⇒ ⇒ `merge-base --is-ancestor b0556cf9 481bbfac` ⇒ EXIT=**0**（**真在**）；反向（`481bbfac → b0556cf9`）EXIT=**1**（远端已在其上领先 11 笔）⇒ ⇒ 内容逐字比对：`git diff --stat b0556cf9 481bbfac -- src/accel.rs src/nvml_probe.rs src/cuda_probe.rs Cargo.toml Cargo.lock src/accel_tests.rs` ⇒ ⇒ **零行**（cudarc/nvml 那一族文件在远端尖端的树里与 `b0556cf9` **逐字相同** ⇒ ⇒ 后续那次合并**没有**把它们改回去）。
　❸ **「快进 2 笔」那句读数的根因** —— `C:\ct\br\neuron` 那份克隆的 `origin` 指向的是**本地主检出**（`remote.origin.url=C:\Projects\iBLOC\neuron`）⇒ ⇒ 它的 `origin/main` ＝ **`5823151`**（落后 GitHub **9** 笔）⇒ ⇒ `git log origin/main..b0556cf9` 自然给出 `11b07ea` ＋ `b0556cf` 两笔 ⇒ ⇒ 但 GitHub main 那时**已经是** `481bbfac` ⇒ ⇒ **「快进」是假前提** ⇒ ⇒ 推之前必须先判**祖先**（不能只看本地克隆的 `origin/main`）。
　❹ **推的实际结果 ＝ 被拒（非快进），远端零变化** —— 零 force、**一条 ref**、**默认路径**（全局 gitconfig `http.https://github.com.proxy=http://127.0.0.1:7897`，**该代理活着**（TCP 探测 True）⇒ ⇒ 默认路径 ＝ 经本机代理 7897 到 GitHub；**gitconfig 一个字未改**、**remote 配置未改**）⇒ ⇒ `git push https://github.com/iBLOC/neuron.git b0556cf9:refs/heads/main` ⇒ ⇒ **「! [rejected] b0556cf9 -> main (non-fast-forward)」**，git 原话「a pushed branch tip is behind its remote counterpart」⇒ ⇒ 推前推后 `git ls-remote https://github.com/iBLOC/neuron.git refs/heads/main` **逐字一致 ＝ `481bbfac`** ⇒ ⇒ **不 force**（force ＝ 改写已推历史 ⇒ ⇒ 会把那 11 笔抹掉）。
　❺ **这两笔的推远端时点在 reflog 里** —— `git reflog show refs/remotes/origin/main` 逐条：`b0556cf … @{2026-12-25 13:52:35}: update by push`（**乙案那一刀**推的：零 force 快进，三处 sha 一致、祖先判定全绿）⇒ ⇒ `481bbfa … @{2026-12-26 00:24:17}: update by push`（**KWS 那一刀**在其上又推了 11 笔）⇒ ⇒ **本刀不是第一推，是复核**。
　❻ **包内容不受影响（这一格最容易误判）** —— 这两笔**早就在远端**，且**早就在当前桌面整包内**（出包刀用的 neuron 就是 `b0556cf9`，包已产出）⇒ ⇒ **推远端不改变包内容**（远端尖端的树里那一族文件与包内那一版**逐字相同**）⇒ ⇒ **桌面端不需要追平重出**（追平＝重出包，25–45 分钟，而内容一字不变 ⇒ ⇒ 白跑）⇒ ⇒ **移动端不触及**（APK 内是脑面 `.so`（`libencephalon.so`），**不含 neuron**）。

② **⚠ 真撞（三条）** ——
　❶ **两句话各自为真，拼起来却是假前提** —— 「GitHub 远端 main ＝ 481bbfac」（读的是 GitHub）与「`git log origin/main..b0556cf9` ＝ 2 笔」（读的是**本地克隆的本地路径 remote**）**不是同一个水位** ⇒ ⇒ 单看任一句都会推出「快进」。
　❷ **「谁推的」不在 `git log` 里，在 reflog 里** —— `git log` 分不出「已推过」与「没推过」；`update by push` 那一条才是推的证据（且顺带给出时点）。
　❸ **台账可以缺** —— 这一刀就是没占号的那一类（两笔都没写台账）⇒ ⇒ **推之前必须先查台账**（不查就会把「没落笔」当成「已落笔」）。

③ **⚠ 读数（分档，不许用低档冒充高档）** ——
　❶ **判据级✔（官方取号闸）** —— `node scripts/check-ledger-codepoint-take.mjs --verify U+3E40`（**扫描面＝家族根 `C:\Projects\iBLOC`，Depth 7**）⇒ ⇒「字形命中 0 ／ 码位串命中 0 ⇒ ⇒ **CLEAN（真空闲）**」EXIT=**0**｜同一遍的**负控**＝U+3DF0 ⇒ 字形 28 ／ 串 81 ⇒ **非零** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔。
　❷ **独立第二遍双查（自写扫描器，字面 split 计数，禁正则）** —— 家族根逐本扫（AGENTS.md 本数 233 → 205 → 198，别的会话在退休工作树）⇒ ⇒ **家族水位 ＝ U+3E38**（被占：2 本、字形 10 处）⇒ ⇒ 候选窗 ＝ 水位+1 起八枚 ⇒ ⇒ 其中**三枚已被占**（字形与串都非零）、**两枚码位串命中非零**（只被当作「预留」提到 ⇒ ⇒ 预留也是占号）⇒ ⇒ 取**窗内最高的一枚双零** ＝ **U+3E40** ｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）｜⚠️ **一刀一号、跨仓同号**。
　❸ **⚠️ 编译级（本刀补跑）＝ 未取到 ＋ 缺什么** —— 缺的是**全机空闲编译窗**：候窗监督脚本 `C:\Projects\iBLOC\.local\tools\neuron-cargo-check-supervisor.ps1` 自 **14:41:16 到 15:56:53** 逐 **15 s** 探窗（判据：`cargo/rustc` ＝ 0 **且** 空闲内存 ≥ 2048 MB，**连续 4 次**＝ 60 s）⇒ ⇒ 全机 `cargo/rustc` **全程常驻 4–8 个**（桌面整包出包刀在编 Rust）⇒ ⇒ **窗一次没开**（探窗日志落盘 `C:\Projects\iBLOC\.local\logs\neuron-cargo-check-20261226.log`）⇒ ⇒ **按纪律不开编译、不抢窗、不终止任何人的进程** ⇒ ⇒ **这一格本刀没取到**。
　❹ **⚠️ 编译级（同树**历史**读数，2026-12-25）＝ neuron 本包自身的绿** —— 取证文档 `docs/architecture/2026-12-25-neuron-cuda-in-process-probe.md`（**该文档本身就在 `b0556cf9` 里**）逐字记着：`CARGO_HOME=C:\ct\cargohome CARGO_TARGET_DIR=C:\ct\neuron-check cargo check --lib --tests --message-format short` ⇒ ⇒ **EXIT=0**（`Finished dev profile in 36.29 s`、**零 error**、warnings 60 条**全是存量**）｜`cargo test --lib -- accel --test-threads=1` ⇒ ⇒ **117 passed / 0 failed / 1 ignored / 1307 filtered out** ⇒ ⇒ **EXIT=0**（本刀新增的三条判据逐条 `ok`）｜⚠️ **这一份读数与本刀推的那两笔是同一棵树**（树哈希**逐字一致**：`b0556cf9^{tree}` ＝ `11b07ea^{tree}` ＝ `94c6a491eabf5daabecc97571e526db4e204e793`；远端尖端 `481bbfac^{tree}` ＝ `78e7c3ab…`（KWS 那一刀在其上加了文件））⇒ ⇒ 它**就是**这两笔那一版的读数。
　❺ **⚠️ 桌面整包那次的绿只算**旁证** —— 2026-12-26 03:37 那次桌面整包编译用的就是 `b0556cf9`，Bevy/wgpu 段 **EXIT=0**（包已产出）⇒ ⇒ 它**只**证明「这一版的代码编得过」⇒ ⇒ **不许**拿它当 neuron 本包 `cargo` 的绿（本包的绿只认 ❹ 那一条，或本刀补跑那一遍）。

④ **⚠ 纪律自查** ——
　❶ **主检出那 52 项在飞面原样**（`git status --porcelain` 推前推后**同数同形**，逐项逐字比对）＋ 本地 `main` **刻意不推进**（仍 `5823151`）⇒ ⇒ **零 reset／零 read-tree／零 checkout-index -f／零 restore**（一条都没有）。
　❷ **推远端只走 `C:\ct\br\neuron` 那份克隆**（detached `b0556cf9`，工作树**干净**，`git status --porcelain` 零行）＋ **一次性 URL** ⇒ ⇒ **remote 配置零改动**（`remote.origin.url` 仍 `C:\Projects\iBLOC\neuron`）＋ **gitconfig 零改动**（全局 4 行／仓级 8 行，推前推后逐字一致）。
　❸ **台账落笔在隔离工作树里做**（`C:\ct\br\neuron-wt-ledger-20261226`，分支 `feat/ledger-cudarc-push-20261226`，基点 `481bbfac`）⇒ ⇒ 出包克隆的基线（`b0556cf9`）**一个字节没动** ⇒ ⇒ 桌面端**正在编的那个包不受影响**。
　❹ **未终止任何人的进程**；编译窗被占就**候窗**（逐 15 s 探窗，绝不抢窗、绝不杀进程）；被占期间的读数**如实记「未取到＋缺什么」**，不许拿别处的绿冒充。

⑤ **⚠ 圈码：本条占 U+3E48（㹈）** —— 官方口径（父仓 `scripts/check-ledger-codepoint-take.mjs --next`／`--verify`，**扫描面＝① 本机家族根 `C:\Projects\iBLOC`（Depth 7）＋ ② `iBLOC/shadow` 远端 master 的父仓／桌面端两本 ＋ ③ `iBLOC/neuron` 远端 main 本本（跨机落笔的号必须看得见）⇒ ⇒ 落笔前候选窗（家族水位 **U+3E40** 之上那一段）**逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ **整窗八枚全双零**（字形 **0** ／ 串 **0**）⇒ ⇒ 取**窗内最高的一枚双零** ＝ **U+3E48**｜⚠️ **旧号 U+3E40 已退役** —— 原因是与 shadow 父仓同日那一条（落笔 commit `cfbde756`，2026-12-26 15:47:06）**同号（撞号）**⇒ ⇒ 本条（`4ef1c58`，2026-12-26 15:58:53）是**后占者** ⇒ ⇒ 按「一刀一号、跨仓同号」由**本条改占**（旧号在正文里**只以裸号**出现、不带字形）｜⚠️ 同一遍的**负控**＝U+3E40 ⇒ 字形命中 **18** ／ 码位串命中 **27** ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **一刀一号、跨仓同号** ｜⚠️ **正文不写别的裸号当候选**。
**补节（承本条）—— 据实改占（neuron 本条 U+3E48）＋ 删除声明独占一行** —— 本节**只追加**，不改写上面任何一字；上面 ①／③／⑤ 里**旧号的字形**按家法**抹成裸号**（退役的号在正文里**只以裸号出现**）。

> 信封：epoch=2026-12-26 | authority=measured（官方取号闸实跑 ＋ 三面扫描实跑 ＋ 远端 sha 实读）| scope=repo | source=台账撞号（neuron 与 shadow 父仓同日各占 U+3E40）＋家族规矩「一刀一号、跨仓同号」 | 改动=neuron〔**改** `AGENTS.md`（本条改占 ＋ 本补节）〕 —— 未动任何产品代码｜未新增第三方依赖｜未改任何面形状｜未改写本条的事实部分 | 读数=见下 | status=active | supersedes=none

❶ **为什么必须改号（撞号，不是回填）** —— 本条先前占的那一枚 ＝ **U+3E40**（落笔 commit `4ef1c58`，2026-12-26 15:58:53）⇒ ⇒ 同一轮 **shadow 父仓**那一刀**也占了同一枚**（落笔 commit `cfbde756`，2026-12-26 15:47:06）⇒ ⇒ **同一枚码位被两仓各占一次** ⇒ ⇒ 家族规矩「**一刀一号、跨仓同号**」禁止 ⇒ ⇒ 撞了按**后占者**改号 ⇒ ⇒ shadow 那一笔落笔在前、本条落在后 ⇒ ⇒ **由本条改号**（shadow 父仓那一条**一个字未动**、它占的那一枚**不退役**）｜⚠️ **撞号根因（两条，都不是那一刀的取号造假）** —— ❶ 两把刀**各自以本机家族根扫面取号**（Ubuntu 机扫 `/home/ibloc/Projects`，Windows 机扫 `C:\Projects\iBLOC`）⇒ ⇒ **两台机的家族根互不可见** ⇒ ⇒ 跨机落笔的号**看不见**；❷ Windows 侧 shadow 检出**还停在旧 sha**（本机 `master` ＝ `0b84e958`，远端真值 ＝ `7d5a0872`）⇒ ⇒ 看不见 15:47 落笔后**已在远端**的那一条 ⇒ ⇒ **「读的是谁的面」决定了看见哪一半**。

❷ **改占的取号依据（官方口径，落笔前实跑）** —— 官方 `scripts/check-ledger-codepoint-take.mjs --next`（**扫描面＝家族根 `C:\Projects\iBLOC`**，Depth 7；本仓三面读的是 **`iBLOC/shadow` 远端 master `7d5a0872` 那三本**）⇒ ⇒ 父仓水位 **U+3E40**、候选窗 ＝ 它之上的 **8 枚**（末枚 **U+3E48**）⇒ ⇒ **整窗逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数；**面＝① 本机家族根 197 本 ＋ ② `iBLOC/shadow` 远端 master 三本 ＋ ③ `iBLOC/neuron` 远端 main 一本**）⇒ ⇒ **8 枚全双零**（字形 **0** ／ 串 **0**）⇒ ⇒ 取**窗内最高**的一枚双零 ＝ **U+3E48**｜**负控** ＝ 官方那条命令自带的负控（父仓水位那一枚 **U+3E40**）⇒ ⇒ 字形命中 **18** ／ 码位串命中 **27** ⇒ ⇒ **扫描器不是恒零的假读数** ✔｜⚠️ 字形由码位算出（`String.fromCodePoint`），不凭手打｜⚠️ **未占用的中间几枚一律不写裸号**（写了就是占号）。

❸ **新号在当前水位之上 ⇒ ⇒ 无回填空洞** —— **U+3E48** ＞ 水位 **U+3E40** ⇒ ⇒ 「最高+1」推号不会推出一个已被占过的号 ⇒ ⇒ 取号闸实跑**不判**它「A-backfill-hole」。

❹ **先前那一枚已退役** —— **U+3E40** ⇒ ⇒ **不再被声明**（正文只以**裸号**出现在「据实更正」与历史读数里，**不带字形**）⇒ ⇒ 取号闸按「**退役**」档放行它 ⇒ ⇒ **本刀零新增红**｜**删除声明**写在**改号这一笔**的提交信息里、**独占一行**（仓规）。

❺ **本刀的实质结论一个字未改** —— 那两笔（`11b07ea` ＋ `b0556cf9`）**早已在 GitHub main**、**编译级分档**（候窗 75 分钟窗一次没开 ＋ 同树历史读数）、**包影响**（桌面端不需追平重出／移动端不触及）等等**事实部分原样保留** ⇒ ⇒ **只改码位与相应的声明文字**。

❻ **⚠️ 仍然欠着的** —— **Windows 侧主检出 `C:\Projects\iBLOC\neuron` 的 `AGENTS.md` 仍待别的刀同步**（本刀**不碰**主检出的 **52 项**在飞面 ＋ 刻意不推进的本地 `main` `5823151`）⇒ ⇒ 那一格**归别的刀**｜⚠️ **本刀只推 GitHub main 一条 ref**、零 force、默认路径、**gitconfig 与 remote 配置零改动**。

**补节（承 U+3DF1 ＋ 承 U+3D51）—— 把「本地 main（含 CUDA 那一刀）＋ 上游 17 笔 ＋ 设备身份面那一刀」三头合到一起、验证并推远端** —— 本节**只追加**，不改写上面任何一字；**不另占号**（这一刀是**合线刀**，内容已分别记在 U+3DF1 与 U+3D51 那两条里）

> 信封：epoch=2026-12-24 | authority=measured（判据级实跑 ＋ 编译级实跑 ＋ 逐文件哈希实算 ＋ 三处 sha 实读）| scope=repo | source=用户原话「合并推送清理打包」＋ 主对话派单（合 origin/main ＋ 合设备身份面那一刀 ＋ 验证 ＋ 推 origin/main ＋ 三处 sha 回执）| 读数=见下 | status=active | supersedes=none

❶ **合线前三处现状（fetch 后逐处复核，与派单给定值逐字一致）** —— 本地 `main`＝`5ca4838`（ahead 4 ／ behind 17）｜`origin/main`＝`ls-remote origin main`＝`b3d93a9`｜设备身份面那一刀尖端 `3a140f8` 对 `origin/main` 的祖先判定 **EXIT=1**（确未合入）⇒ ⇒ **两侧各有独有内容** ⇒ ⇒ **不许 force、不许丢任何一侧**。

❷ **两刀合并（**全在隔离工作树 `.worktrees/merge-main-20261224`（分支 `merge/main-integration-20261224`）里做 ⇒ ⇒ 主检出**一个字节未碰**）** —— ❶ `merge: 并入 origin/main` ⇒ **合并提交 `1ebdc94`**（双亲 `5ca4838` ＋ `b3d93a9`，`--no-ff`）⇒ ⇒ **冲突仅 `AGENTS.md` 一处**：两边都在文件头追加台账条目（本地 U+3D51 本体 ＋ 承 U+3D51 的客户端补节；上游 U+3D65 本体 ＋ 承 U+3D65 的补节／续节、U+3D57 本体 ＋ 承 U+3D57 的补节）⇒ ⇒ **两侧条目一字未丢**，按仓内「码位降序」惯例排成 **U+3D65 → U+3D57 → U+3D51 → U+3D40**（共同祖先那条）⇒ ⇒ 冲突标记 **0** 处、文件模式仍 `100755`；`src/server/mod.rs` **自动合并**（上游的筛选路由 `models::filters::*` ＋ 本地 `handlers::runtime_ep_status` 同时在位）⇒ ⇒ **两侧功能都不丢**。❷ `merge: 并入 merge/accel-device-identity-20261224` ⇒ **合并提交 `d56d95c`**（双亲 `1ebdc94` ＋ `3a140f8`，`--no-ff`）⇒ ⇒ **冲突仅 `src/server/mod.rs` 一处**：设备身份面那一刀在 `/v1/accel/status` 之后加 `/v1/accel/devices`、本地 CUDA 那一刀在同一位置加 `/v1/runtime/ep-status` ⇒ ⇒ **两条路由都保留**（先 `/v1/accel/devices`，再 `/v1/runtime/ep-status`）⇒ ⇒ **只增面、不改面**；`pub(crate) mod accel_devices;` 声明自动合入（第 17 行）⇒ ⇒ 不漏模块声明。

❸ **合并后才暴露的一个真实语义缺口（**这一刀最值钱的一格**）** —— **E0004**：`runtime_artifacts::plan::EpTier` 多了 `Rocm` 变体（设备身份面那一刀加的、入口留好第 3 期才开），而本地 CUDA 那一刀写的 `src/server/handlers.rs::ep_tier_id`（`currentEp` 那一栏的机器名映射）**只覆盖四档** ⇒ ⇒ **两侧各自单跑都能编**（CUDA 那一刀**从未编过**；设备身份面那一侧**没有这个函数**）⇒ ⇒ **合到一起才红**（EXIT=**101** ／ 错误 **1** 条）⇒ ⇒ **补齐**：`EpTier::Rocm => "rocm"`（机器名沿用仓内既有口径 —— `plan.rs` 里就是 `cuda`／`openvino`／`directml`／`cpu` 这一族小写 id）⇒ ⇒ **不新增任何取值口径**，只把枚举变体补全。

❹ **判据级✔（在合并树上实跑）** —— `node scripts/check-accel-device-identity.mjs` ⇒ **EXIT=0**（全绿）｜`--selftest` ⇒ **10/10**、EXIT=**0**（正控 ＋ M1–M9 九条变异全被逮到）｜既有闸零回归：`check-model-catalog-contract.mjs` EXIT=**0**（自检 **61/61**）／`check-engine-impl-availability.mjs` EXIT=**0**（自检 **6/6**）／`check-embedding-dims-declared.mjs` EXIT=**0**（自检 **8/8**）／`check-engine-recommendation-contract.mjs` EXIT=**0**。

❺ **纪律自查** —— ❶ **主检出那 14 项在飞面一件未动**：合线前后逐件 **SHA-256** 取证（12 个已修改文件 ＋ 1 个未跟踪文档 ＋ `.scratch/` 树 118 个文件 ⇒ 共 **131** 个条目）⇒ ⇒ **逐字一致、Compare-Object 零差异**；`git status --porcelain` 合线前后都是 **14 项**（12 已修改 ＋ 2 未跟踪）⇒ ⇒ **形状未变**。❷ **主检出的本地 `main` 指针未动**（合线全程在隔离工作树内做）⇒ ⇒ 那 14 项在飞面**没有被合线盖住**。❸ **未 stash／未 reset／未 restore**；**未终止任何人的进程**；**未动任何工作树与分支的清理**（本刀的工作树与分支留存，待另一把刀按判据退休）。❹ **未新增第三方依赖**：Cargo.toml 只加 `ort-rocm = ["ort", "ort/rocm"]` 一个**空 feature 入口**（`ort-sys` 的 `rocm` 是空 feature ⇒ ⇒ 零新包）；**Cargo.lock 零改动**。❺ **编译窗纪律**：启动前**即时复查** `cargo/rustc`＝0、空闲内存 ≥ 2048 MB、C 盘 ≥ 100 GiB ⇒ ⇒ 串行、前台、`-j 1`；中途别的刀起了桌面端 release 出包编译 ⇒ ⇒ 按纪律**让路**（守窗作业在跑，连续多次 60 秒全机无 cargo/rustc 才开编）⇒ ⇒ **未抢窗**。❻ **日志**：全部落在 `C:\Projects\iBLOC\.local\logs\neuron-merge-20261224-*`，**未落仓根**。

❻ **仍然欠着的** —— ❶ **编译级／单测级的最终读数**（补齐 `Rocm` 那条臂之后的 `cargo test --offline --locked --lib -j 1`）—— 守编译窗中（别的刀在跑桌面出包 release）⇒ ⇒ **让路等窗**，读数待取；❷ **真机级**：设备身份面那一刀自己的真机读数（`GET /v1/accel/devices` ⇒ HTTP 200）在**它那笔**里已取到，本刀**不重复取**；但**合并后的树**上的真机读数（两刀合在一起的那一面）**未取** ⇒ ⇒ 归下一刀；❸ **出包级**：CUDA 那一族（落盘 **725,304,448 B ≈ 691.6 MiB**）与设备身份面那一族**都还不在任何包里** ⇒ ⇒ 归出包链；❹ **本刀的工作树与分支**：`.worktrees/merge-main-20261224` ＋ `merge/main-integration-20261224` ⇒ ⇒ **留存待退休**（退休是另一把刀，不在本刀范围）。

**补节（承 U+3DF1 ＋ 承 U+3D51）—— 编译级读数取到了：先红后绿，而那条红**不是合并引入的**（是本地 CUDA 那一刀自带的、一直没被跑到的红）** —— 本节**只追加**，不改写上面任何一字；**不另占号**（承上面那一刀）.

> 信封：epoch=2026-12-25 | authority=measured（编译级实跑 ×3 ＋ 逐 blob 比对 ＋ 闸实跑）| scope=repo | source=本刀（neuron 合线刀）的编译级收尾 | 读数=见下 | status=active | supersedes=none

❶ **编译级第一次读数＝红（EXIT=101 ／ 1 failed）** —— `cargo test --offline --locked --lib -j 1`（在 `debad53` 合并树上，串行 `-j 1`）⇒ ⇒ `test result: FAILED. 1413 passed; 1 failed; 17 ignored` ⇒ ⇒ 唯一失败＝`runtime_artifacts::device::tests::parses_nvidia_smi_vram_and_skips_na_rows`，panic 位置 **`src/runtime_artifacts/device.rs:302`**（`expect("应能解析")`）⇒ ⇒ 日志落在 `.local\logs\neuron-merge-20261224-11-cargo-test-lib-rerun.log`。

❷ **根因（一句话）** —— `parse_mib` 只认**裸数字**（`t.parse::<f64>()`），但它**自己的文档**与**自己的单测**喂的是 `24576 MiB` ⇒ ⇒ 带单位的字段整列被丢掉 ⇒ ⇒ 那一行被跳过 ⇒ ⇒ `parse_nvidia_smi_vram` 返回 `None` ⇒ ⇒ `expect("应能解析")` panic ⇒ ⇒ **纯函数、单测自带 fixture ⇒ 与本机有没有 NVIDIA 卡无关**（**不是环境性失败**，也不是真机依赖）。

❸ **不是这次合并引入的（逐 blob 比对）** —— `src/runtime_artifacts/device.rs` 在 **`5ca4838`（合并前的本地 main）与 `debad53`（合并树尖端）的 blob 逐字相同**（都是 `d63f5520`）⇒ ⇒ **合并一个字节没碰它**；上游 `b3d93a9` 那一版**根本没有** `parse_mib`／`parse_nvidia_smi_vram`／`VramFacts`／这条测试（121 行 vs 合并树 330 行）⇒ ⇒ **整块显存代码与这条测试都是本地 CUDA 那一刀带进来的** ⇒ ⇒ 那一刀的台账写着「编译级读数未取」⇒ ⇒ **这条红在合并之前就躺在本地 main 里**（合并只是**第一次真正跑了单测**，把它暴露出来）⇒ ⇒ **与设备身份面那一刀、与上游 17 笔都无关**。

❹ **修法（最小面）** —— `parse_mib` 接受**可选的 MiB 后缀**（按最后一个空格切开 ⇒ 不做字节切片 ⇒ 切不坏多字节字符）⇒ ⇒ `24576 MiB` 与 `24576`（`nounits` 那一档＝**生产路径**，那已经是 MiB）**两种写法同一口径**；同时给那条测试补上**裸数字**那一档的断言（把生产路径也钉住）⇒ ⇒ `src/runtime_artifacts/device.rs` **+17 −1** ⇒ ⇒ **未改任何面形状、未动其他函数、未新增依赖**。

❺ **修后读数（编译级，绿）** —— ❶ 单条：`cargo test --offline --locked --lib parses_nvidia_smi_vram_and_skips_na_rows -j 1` ⇒ ⇒ `test result: ok. 1 passed; 0 failed; 0 measured; 1430 filtered out` ⇒ ⇒ **EXIT=0**；❷ 全量：`cargo test --offline --locked --lib -j 1` ⇒ ⇒ `test result: ok. 1414 passed; 0 failed; 17 ignored; 0 measured; 0 filtered out; finished in 55.65s` ⇒ ⇒ **EXIT=0、0 failed**（1413 ＋ 修好的那一条 ＝ 1414）⇒ ⇒ 日志落在 `.local\logs\neuron-merge-20261224-14-fix-single-test.log` 与 `-15-full-lib-after-fix.log`。

❻ **仍然欠着的** —— ❶ **推远端与三处 sha 回执**（本地 main 仍 `5ca4838`／`origin/main` 仍 `b3d93a9`）⇒ ⇒ 待本刀收口时 CAS 对齐 ＋ 快进推；❷ **真机级**：合并后那一棵树上的真机读数未取（两刀合在一起的那一面）⇒ ⇒ 归下一刀；❸ **出包级**：CUDA 那一族与设备身份面那一族都还不在任何包里 ⇒ ⇒ 归出包链。

**续节（承 U+3DF1 ＋ 承 U+3D51）—— 推远端完成：三处 sha 逐字一致，祖先判定全绿** —— 本节**只追加**，不改写上面任何一字；**不另占号**（承上面那一刀）.

> 信封：epoch=2026-12-25 | authority=measured（推远端实跑 ＋ 三处 sha 实读 ＋ 祖先判定退出码 ＋ 逐件 SHA-256 实算 ＋ 闸实跑）| scope=repo | source=本刀收口 | 读数=见下 | status=active | supersedes=none

❶ **本地 main 怎么对齐的（不碰工作区）** —— `git update-ref refs/heads/main 2edab6c 5ca4838`（**带旧值比对** ＝ CAS）⇒ ⇒ **只移 `refs/heads/main` 这一个引用** ⇒ ⇒ **不碰索引、不碰工作区、不 checkout、不 stash／reset／restore** ⇒ ⇒ EXIT=**0**。

❷ **推远端（默认路径、零 force、只推默认分支那一条引用）** —— `git push origin merge/main-integration-20261224:main`（**没加任何一次性 `-c` 覆盖**，走 gitconfig 里那条 per-URL 代理 `http.https://github.com.proxy=http://127.0.0.1:7897`；gitconfig **一个字节未改**）⇒ ⇒ 远端回执 **`b3d93a9..2edab6c  merge/main-integration-20261224 -> main`**（**快进**，非 force）⇒ ⇒ EXIT=**0**。

❸ **三处 sha 逐字一致** —— 本地 `refs/heads/main` ＝ `refs/remotes/origin/main` ＝ `ls-remote origin main` ＝ **`2edab6c83a5cf9ff76c1474a4a1498f7244e5101`** ⇒ ⇒ **逐字一致**。

❹ **祖先判定退出码（全部 0）** —— `origin/main` 对本地 main **EXIT=0**｜上游 `b3d93a9` **EXIT=0**｜**设备身份面那一刀 `3a140f8` EXIT=0**（⇒ ⇒ 那一刀的改动**确已进入 main**）｜旧本地 main `5ca4838` **EXIT=0**｜`2edab6c` 对 `origin/main` **EXIT=0**。

❺ **判据级闸（复跑在 `2edab6c` 尖端上）** —— 9 支**全 EXIT=0**：设备身份面闸 **EXIT=0** ＋ `--selftest` **10/10**｜模型目录契约 **EXIT=0** ＋ 自检 **61/61**｜引擎实现可用性 **EXIT=0** ＋ 自检 **6/6**｜向量维数声明 **EXIT=0** ＋ 自检 **8/8**｜推荐面契约 **EXIT=0** ⇒ ⇒ **零回归**。

❻ **主检出那 14 项在飞面：逐件 SHA-256 复算 ⇒ 零差异** —— CAS 与推送前后各复算一次（13 条已修改／未跟踪文档 ＋ `.scratch/` 树 118 个文件 ＝ 共 **131** 个条目）⇒ ⇒ 与合线前的基线 `-02-inflight-hashes-before.txt` **逐字一致、Compare-Object 零差异** ⇒ ⇒ **一件未动、未带进任何提交**。⚠ **但 `git status --porcelain` 的条数从 14 变成 52** —— 原因是**只移了引用、没动索引与工作区** ⇒ ⇒ 索引仍停在 `5ca4838` ⇒ ⇒ 合并带进来的文件增删在 status 上以「已暂存差异」的形式显示 ⇒ ⇒ **那不是在飞面被改动**（字节层面零差异）⇒ ⇒ 索引重建（`git read-tree`／`git reset --mixed`）**不在本刀授权面内**，本刀**不碰**；等主检出那把刀把在飞面落定后自己复原形状。

❼ **本刀的工作树与分支** —— `.worktrees/merge-main-20261224` ＋ `merge/main-integration-20261224` ⇒ ⇒ **留存待退休**（退休是另一把刀，不在本刀范围）。

Updated 2026-12-24 (**「多厂商加速面」第 0 期（设备身份面）—— 卡有 id ＋ 三条腿接受卡级参数 ＋ 新端点 `/v1/accel/devices`** —— 而这一刀真正的收获：**「指名一张卡」的第一步不是选卡，是让卡**有名字**（`gpu:<n>` ＋ 稳定指纹）；而「探不到 ≠ 没有」要落在**每一格**上（显存余量今天没有读数 ⇒ ⇒ 那格就写 undetectable，不许拿总量冒充）** —— 承「neuron 多厂商加速面与选卡」那一件（契约草案 §2 ＋ 分期文档 §2 第 0 期），本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

> 信封：epoch=2026-12-24 | authority=measured | scope=project | source=事项「neuron 多厂商加速面与选卡」＋ 契约草案 §2 ＋ 分期文档 §2 第 0 期 | 改动=neuron〔**改** `src/accel.rs`（`GpuAdapter` 加 id／fingerprint／pci_slot／memory_source ＋ Windows **SetupAPI** 物理槽位探针 ＋ 逐卡算力代际探针 ＋ 卡级序号通道 `NEURON_DEVICE_INDEX` ＋ 卡绑定读回注册表）｜**改** `src/accel_tier_tests.rs`｜**新** `src/accel_devices.rs`（设备面 ＋ 判据）｜**新** `src/server/accel_devices.rs`（`GET /v1/accel/devices`）｜**改** `src/server/mod.rs`（注册新路由；既有面一字未动）｜**改** candle 各腿（`src/llm/candle_runtime.rs`／`src/embedding/candle.rs`／`src/embedding/gemma2/runtime.rs`／`src/rerank/{candle,jina,mxbai}.rs`／`src/asr/whisper.rs`／`src/chronos2/candle_runtime.rs`／`src/mage_vl/runtime.rs`／`src/music/ace_step_runtime.rs`／`src/imagegen/moss_image/mod.rs`）｜**改** `src/runtime_artifacts/ort_ep.rs`（`set_gpu_device` ＋ `with_device_id` ＋ `get_gpu_device` 读回）｜**改** `src/runtime_artifacts/plan.rs`（`EpTier::Rocm` 入口留好）｜**改** `src/ocr/ort_session.rs`｜**改** `src/llm/llamacpp_runtime.rs`（设备枚举 ＋ `with_devices` 承接）｜**改** `Cargo.toml`（新 `ort-rocm` 档，**没开**）｜**新** `scripts/check-accel-device-identity.mjs`（八条判据 ＋ 8 条变异探针）〕—— 未新增第三方依赖（`ort-sys` 的 `rocm` 是**空 feature** ⇒ ⇒ 包集合不变）｜未改 `/v1/accel/status` 的既有键｜**Rust 编译级读数未取**（见 ③）｜未推远端 | 读数=见 ③ | status=active | supersedes=none

① **✅ 这一刀落了什么** —— 本条占 U+3DF1（㷱）。
　❶ **卡有身份** —— `GpuAdapter` 加四栏：**设备 id**（`gpu:<n>`，**本次进程内**枚举序号，从 0 起）、**稳定指纹**（可选别名）、**物理槽位**、**显存来源**（证词）⇒ ⇒ 枚举出来的卡**能被指名**（今天它们没有名字）。
　❷ **物理槽位是真的探出来的** —— Windows 走 `setupapi.dll` 的 `SPDRP_LOCATION_INFORMATION`（**手工 FFI，零新依赖**，与本仓 DXGI 那条腿同一套手法）⇒ ⇒ 跨重启稳定；Linux／Android 走 sysfs 的 PCI 地址；**探不到 ⇒ ⇒ 不给槽位** ⇒ ⇒ 指纹落回「厂商 ＋ 名字」并**标着** `pci_slot: null`。
　❸ **三条腿都接受卡级参数** —— candle 十一处设备构造、ORT（`set_gpu_device` ＋ `with_device_id` ＋ `get_gpu_device` **上游读回**）、llama.cpp（设备枚举 ＋ `with_devices` **显式设备表**承接，**不做多卡切分**）⇒ ⇒ **默认 0 ⇒ ⇒ 行为逐字不变**。
　❹ **新端点 `GET /v1/accel/devices`** —— 逐设备给 id／aliases／kind／vendor／vendor_id／name／device_class（**带依据**：厂商 id ＋ 显存字节数）／memory（**带来源** ＋ 三态）／compute（三态）／backends（candle／llamacpp／ort 三条腿的支持度）＋ `probe_notes` ＋ `device_selection`（请求值 ＋ 各腿读回；⚠ **读回是那个上游自己的编号空间** ⇒ ⇒ 未必等于本面 `gpu:<n>` ⇒ ⇒ 要对上号靠 `fingerprint`）⇒ ⇒ 探针全 `undetectable` ⇒ ⇒ **503 `probe_unavailable`**（**判不了**，不报「只有 CPU」）。
　❺ **显存余量那一格留白** —— 今天全仓没有「总量－已用」这条读数 ⇒ ⇒ 那一格写 `undetectable` ＋ why ⇒ ⇒ **不许拿总量冒充余量**（新探针属第 2 期）。

② **⚠ 真撞（三条，本刀自查时坐实）** ——
　❶ **「指纹不许由会漂的东西拼成」** —— 契约草案写的是「厂商 ＋ 名字 ＋ PCI 槽位」，但 Linux 的 DRM 编号（`card0`／`card1`）**跨重启会漂** ⇒ ⇒ 把名字塞进「**稳定**指纹」＝ 让指纹骗人 ⇒ ⇒ 这一刀**收紧**成「厂商 ＋ **物理槽位**（探不到才退化成名字）」⇒ ⇒ 这是对契约草案的**收紧**，在报告里点名。
　❷ **「读回」不许拿请求值冒充** —— candle 的 `Device` **不吐**自己的卡号（`CudaDevice`／`MetalDevice` 的序号**没有公开读数**）⇒ ⇒ 那一腿的 `bound_device_index` 恒 `null`（＝没说）＋ note 说清「只能确认『点名第 N 张且设备打开成功』」；ORT 读回的是 **ORT/CUDA 编号**、llama.cpp 读回的是 **ggml 设备序号** ⇒ ⇒ 三个上游的编号空间**都未必**等于本面 `gpu:<n>` ⇒ ⇒ 要对上号只能靠 `fingerprint` ⇒ ⇒ 写进 `DeviceBinding` 的字段说明；另：DirectML／OpenVINO 那一档**确实在 GPU 上** ⇒ ⇒ 不许说「没绑卡」⇒ ⇒ 报 `undetectable`（读不到卡号）而不是 `absent`。
　❸ **`main_gpu` 不是「指名卡的载体」** —— 实读上游 llama.cpp（`llama_prepare_model_devices`）：**指名卡的真正载体是 `params.devices`**（显式设备表 ⇒ 模型只用这几张设备）；而 `main_gpu` 是「**模型设备表里的下标**」且**只在 `split_mode == NONE` 时才被消费**（默认 LAYER）⇒ ⇒ **拿卡号当 `main_gpu` 传是错的** ⇒ ⇒ 本刀**撤掉**了那次传参（钉卡改由 `with_devices` 单独承担），闸的 D3 那一段同步改成「必须承接 `with_devices`（**真载体**）＋ **不许**把卡号当 `main_gpu` 传」⇒ ⇒ 判据**没放宽**、反而多钉一格，并加 **M9** 变异探针钉住。

③ **⚠ 读数与权威等级** —— ❶ **判据级✔**：新闸 `node scripts/check-accel-device-identity.mjs` ⇒ 「✅ 设备身份面：卡级身份 ＋ 三腿贯穿 ＋ 新端点 ＋ 三态纪律 —— 全绿」EXIT=**0**；`--selftest` ⇒ **10/10**（正控 ＋ **9 条**变异探针，逐条「**改坏 ⇒ ⇒ 闸红**」：把任一条腿的 `device_index` 硬编回 0 ⇒ ⇒ 闸红；把卡号当 `main_gpu` 传 ⇒ ⇒ 闸红）EXIT=**0**。❷ **单测级：未测到**（新增判据 8 条：设备 id／指纹／槽位／去重／三态／依据／逐卡算力）⇒ ⇒ **编译级未取**（见 ④）⇒ ⇒ **不许拿判据级冒充单测级**。❸ **真机级：未测到**（欠出包；且**本机只有一张卡** ⇒ ⇒ 非 0 卡号的**物理分配**无法本机验证，只能验「参数贯穿」）。

④ **⚠ 仍然欠着的** —— ❶ **Rust 编译级读数未取**（`cargo test --offline --locked --lib`）：本机编译窗被桌面端出包链占着（候窗期间多次复查：`cargo/rustc`＝2～3、空闲内存 0.9～2.4 GB；**只要全机还有 cargo/rustc 在跑就不开编**）⇒ ⇒ 按纪律**不开编译**、**不终止任何人的进程** ⇒ ⇒ 这一面**还没编过**。❷ **真机级**：`/v1/accel/devices` 的**实跑 JSON**（欠一次 neuron 起服）。❸ **`/v1/accel/status` 的既有键一字未改**（新闸 D6 **逐字比对**钉住；移动端在读那一面 ⇒ ⇒ 零影响）。❹ **未合 main、未推远端** ⇒ ⇒ 待合。

⑤ **⚠ 圈码：本条占 U+3DF1（㷱）** —— 官方口径（父仓 `scripts/check-ledger-codepoint-take.mjs --verify`，家族根 `C:\Projects\iBLOC`，Depth 7）⇒ ⇒ 落笔前候选窗 **8 枚**（家族水位之上的那一段）**逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ 其中**一枚已被占用**、其余**双零** ⇒ ⇒ 取**最高的一枚双零** ＝ **U+3DF1**｜⚠️ 同一遍的**负控**＝家族水位那一枚 ⇒ 字形/串命中**非零** ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **一刀一号、跨仓同号** ｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）。

**续节（承 U+3DF1）—— 编译级**第一次**读数是红的（EXIT=101，错误 **1** 条），而那一格是**本刀自己写的手工 FFI** ⇒ ⇒ 「静态审读过了」**不等于**「编得过」** —— ❶ **E0308**（`src/accel.rs` 的 setupapi 段）：本仓的 `Library::open` 返回的是 **`Option`**（DXGI 那条腿是 `.ok_or(...)?` 才变成 `Result`）⇒ ⇒ 我把解构写成了 `let Ok(lib) = ...` ⇒ ⇒ 已改成 `let Some(lib) = ...`；❷ 本刀引入的 **9 条**「未用参数」告警（默认档**没编** cuda／metal ⇒ ⇒ 那一格用不上 `device_index`）⇒ ⇒ 9 处显式认领（`let _ = device_index;`）⇒ ⇒ 不留新告警。**修完的提交**：`d22c6e7`（9 文件 ／ **+10 −1**）｜**合线**：`f5f268c`（双亲 `ecea67c` ＋ `d22c6e7`，`--no-ff`，零冲突）｜**第一轮编译读数落盘**：`C:\Projects\iBLOC\.local\logs\neuron-accel-device-identity-cargo-test-20261224.log`（EXIT=**101** ／ 错误 **1** ／ 告警 **59**）｜**闸读数（修完复跑）**：判据级 EXIT=**0**、`--selftest` **10/10** EXIT=**0** ✔｜**第二轮读数（修完再编）**：候窗中（桌面端那条链又起了带 `ziti` 的下一轮 ⇒ ⇒ 按纪律**不抢**）⇒ ⇒ 后台守窗作业在跑，结论另起续节记。

**续节（承 U+3DF1）—— 编译级**绿**了（EXIT=**0** ／ **1408 passed ／ 0 failed** ／ 17 ignored ／ 63.94 s）＋ 单测级 ＋ 真机级（`GET /v1/accel/devices` ⇒ **HTTP 200**）都取到了** —— ❶ **编译级**：合并树（第二轮，`f5f268c`）上 `cargo test --offline --locked --lib -j 1` ⇒ EXIT=**0**；`test result: ok. **1408 passed; 0 failed**; 17 ignored; 0 measured; 0 filtered out; finished in 63.94s`；本刀新增的 **7 条**判据逐条 `ok`（`accel::tier_tests::{device_id_is_gpu_index, fingerprint_is_vendor_plus_stable_token, per_gpu_compute_capability_rows_are_parsed}` ＋ `accel_devices::tests::{duplicate_entries_collapse_into_one_physical_device, free_bytes_is_undetectable_not_measured, compute_is_undetectable_for_non_nvidia, device_class_always_carries_its_basis}`）｜**ORT 那一档的编译级**也过了：`cargo check --offline --locked --features ort --lib -j 1` ⇒ EXIT=**0**（⇒ ⇒ 本刀新写的 ORT 腿代码（`set_gpu_device`／`with_device_id`／`get_gpu_device`／`rocm_ep_dispatch`／`attach_ep`）**过了类型检查**）｜**日志落盘**：`C:\Projects\iBLOC\.local\logs\neuron-accel-device-identity-cargo-test-round2-20261224.log` ＋ 同目录 `…-cargo-check-ort-20261224.log` ＋ `…-compile-20261224.round2.summary.txt`。❷ **真机级**（⚠ **本仓没有可执行目标** —— neuron 只有 `[lib]`（`neuron_lib`）⇒ ⇒ 宿主在桌面端那侧 ⇒ ⇒ 本刀用仓内现成的 `examples/neuron_server.rs` 起服，它挂的就是**生产同一条** axum 路由（`neuron_lib::server::create_router`））⇒ `GET /v1/accel/devices` ⇒ **HTTP 200** ⇒ 本机真实读数：**RTX 3090**（`vendor_id 0x10de`、专用显存 **25 507 659 776** 字节、共享 **8 543 041 536** 字节、`source: dxgi`）、**同一张卡被 DXGI 列了 5 次 ⇒ ⇒ 合成一台物理设备**（`id: gpu:0` ＋ `aliases: [gpu:1…gpu:4]`）、**算力代际 `8.6`（measured）**、**`pci_slot: null`** ⇒ ⇒ SetupAPI 那一格**探不到**（友好名与 DXGI 描述对不上）⇒ ⇒ 指纹**落回「厂商 ＋ 名字」**（`gpu:nvidia:nvidia-geforce-rtx-3090`）**且面里明写 `pci_slot: null`** ⇒ ⇒ **不许**假装它唯一；**显存余量恒 `undetectable` ＋ why**；三条腿的 `backends[]` 在这一档**逐条说清为什么不在**（本 build 没编 cuda／llamacpp／ort）｜同一进程 `GET /v1/accel/status` ⇒ **HTTP 200** ⇒ ⇒ **既有键一字未动**（移动端在读那一面 ⇒ ⇒ 零影响）｜真机 JSON 落盘：`C:\Projects\iBLOC\.local\logs\neuron-accel-device-identity-devices-20261224.json` ＋ 同目录 `…-status-20261224.json`。❸ **真机级第一遍读数里 5 条用户可见消息带了多余空格**（多行字符串拼接留下的）⇒ ⇒ 逐条收紧（`ef657fd`）⇒ ⇒ **第二遍读数已干净**（落盘那份就是第二遍的）。❹ **落笔后取号复核**：官方闸 `--verify` 报「已被占」⇒ ⇒ 逐条查清**命中全部来自本刀自己的两个工作树**（字形 4）＋ 另一刀在**它自己**的台账里把这一枚记成「已被占」后**主动让开**（改取别的号）⇒ ⇒ **零撞号** ✔。
Updated 2026-12-23 (**「关键词唤醒（KWS）在 neuron 侧开成一个真能力槽」—— 而这一刀真正的收获:**「**开槽就得能用 ⇒ ⇒ 引擎真跑 ＋ 目录面真登记 ＋ 端点真在**」**＋「**权重层可再分发 ≠ 训练数据层也可再分发** —— 两层许可分开取证、分开结论」** —— 承「shadow 移动端模型下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（隔离工作树 `.worktrees/feat-auto-20261223-261b2703`，分支 `feat/auto-20261223-261b2703`，基线 `b3d93a9`，**未合 main、未推远端**）**：**新增** `src/kws/{mod,sherpa,required,registry}.rs`（能力槽内核 ＋ sherpa `KeywordSpotter` 接线 ＋ 必需件尺 ＋ 注册表 ＋ **单测 13 条**）；**改** `src/models/{registry,category,source,supported,contract}.rs`（`EngineType::Kws` ＋ 能力词表 ＋ 类型轴 ＋ 扩展名口径 ＋ 下载白名单 ＋ 两枚登记模型 ＋ 契约回声）、`src/capabilities/catalog.rs`（能力槽 `("kws", &["sherpa"])` ＋ 两条能力条目）、`src/engine/registry.rs`（两处穷举臂）、`src/server/{mod,handlers,state,contract_handlers}.rs`（**端点 `POST /v1/audio/kws`** ＋ `/v1/info` ＋ 槽名 ＋ 注册面 ＋ 启动扫盘）、`src/vad/mod.rs`（判定表那一行改成「已开槽」）、`scripts/check-engine-impl-availability.mjs`（**闸要跟着新族一起长**：`SLOTS` ＋ `ENGINE_TYPE_TO_SLOT` 各加一行）、`models/manifest/sources.json`（**许可台账登记**）、四版文档（`docs/reference|zh/reference/models.md` ＋ `docs/concepts|zh/concepts/capabilities.md`）、`AGENTS.md`（本条）。**未新增第三方依赖**｜**只加面、不改面**（既有字段与端点一字未动）｜**权重不在仓内**｜**客户端一行代码未落**。

① **✅ 这一刀落了什么** —— 本条占 **U+3E0F（㸏）**（据实改占，见 ⑫）。
　❶ **能力类型登记** —— `EngineType::Kws`（`as_str()` ＝ `"kws"`）＋ 能力词表 `REGISTERABLE_CAPABILITIES` 加 `"kws"` ＋ 类型轴 `ENGINE_ORDER` 加一档（12 族）＋ 能力面 `CAPABILITY_ENGINE_NAMES` 加 `("kws", &["sherpa"])` ⇒ ⇒ **客户端侧按 `kws` 筛就筛得到**（客户端已按此登记 ⇒ ⇒ 两端同词）。
　❷ **目录约定与可用件判据** —— 落位 `<model_root>/kws/<model_id>/`（与 VAD 同形）＋ env `NEURON_KWS_MODEL_PATH`；**必需件** ＝ `tokens.txt`（建模单元词表）＋ `keywords.txt`（**唤醒词表**）＋ encoder/decoder/joiner **四套任一**（int8／fp32 × epoch-12／epoch-99）⇒ ⇒ 判据用**既有那把尺** `crate::models::required::dir_status`（**一份实现、三个家族共用**）⇒ ⇒ 加载面与登记面同吃 ⇒ ⇒ 「登记面说齐了、加载面才炸」不可能发生。
　❸ **引擎接线** —— sherpa-onnx 的 `KeywordSpotter`（`src/kws/sherpa.rs`）：照上游官方示例逐字接（encoder／decoder／joiner ＋ tokens ＋ `keywords_file`；**不设** `modeling_unit`）⇒ ⇒ **喂完补 0.66 s 尾静音**（上游同款，否则最后几帧冲不出来）＋ **命中后 `reset`**（否则同一个词反复报）⇒ ⇒ 回应回「命中了哪个词 ＋ token 时间戳 ＋ 这一档认的唤醒词清单」。
　❹ **端点真在** —— `POST /v1/audio/kws`（multipart：`file` ＋ 可选 `model`）＋ `/v1/info` 的 `capabilities` 加 `"kws": true` ＋ 槽名清单（两处）＋ 注册面 `"kws" => …`（引擎名不受理 ⇒ 400，与 VAD 同形）⇒ ⇒ **不许造「选得到、调不了」的条目**这一格是真跑通的。
　❺ **两枚登记模型** —— `sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01`（中文，**随包内置**；**sources ＝ 空** ⇒ ⇒ **不上可下载面**）＋ `sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01`（英文，**可下载**，ModelScope 源 ＋ 白名单六件 ≈ 5.5 MB）⇒ ⇒ **「用户下载别的来代替内置那一档」那条路有可下载的东西**。

② **⚠ 真撞（三条）** ——
　❶ **闸要跟着新族一起长（否则新族进了目录面却判不了）** —— 开槽后第一次跑 `check-engine-impl-availability.mjs` ⇒ ⇒ **红 3 条**（E1 ×2「EngineType::Kws 没有对应能力槽」＋ E7「CAPABILITY_ENGINE_NAMES 的 kws 列了 "sherpa"，注册面 parse() 不受理它」）⇒ ⇒ 已把 `SLOTS` 与 `ENGINE_TYPE_TO_SLOT` 各加一行 ⇒ ⇒ 复跑绿。**这 3 条就是「改前红」的读数** ⇒ ⇒ 这把尺不是恒绿的假读数。
　❷ **许可分两层，合起来一句「可再分发」是错的** —— 权重层 **Apache-2.0**（上游模型卡与随包 README 逐字写明）**但**训练数据层是 WenetSpeech（**CC BY 4.0 ＋ 数据集卡的「非商用下载」措辞**）⇒ ⇒ 商用再分发那一格**未清** ⇒ ⇒ 用户拍板的硬闸（那 5 件不许上可下载面）**照办**：中文那一支 `sources` 留空 ⇒ ⇒ 客户端不会把它显示成「可下载」⇒ ⇒ 而「可下载的替代品」另给许可两端都干净的 gigaspeech 那一支。
　❸ **随包那 5 件里**缺**唤醒词表** —— 移动端资产目录实读：只有 encoder／decoder／joiner（int8，epoch-12）＋ `tokens.txt` ＋ 一份 `weights.json`（974 B）清单；**清单里点名的 `keywords.txt`（42 B，sha256 F37A914A…）不在盘上** ⇒ ⇒ 按 `dir_status` 那一格就是「缺件」⇒ ⇒ 宿主落地时**必须补上**，否则这一档永远判「不齐」⇒ ⇒ **不是**「装上了、唤不醒」的静默坏法。

③ **⚠ 读数（分档，不许用低档冒充高档）** ——
　❶ **判据级✔** —— `node scripts/check-model-catalog-contract.mjs` ⇒ **EXIT=0（绿）**｜`check-engine-impl-availability.mjs` ⇒ **EXIT=0** ＋ `--selftest` ⇒ **6/6（EXIT=0）**｜`check-engine-recommendation-contract.mjs` ⇒ **EXIT=0**｜`check-embedding-dims-declared.mjs` ⇒ **EXIT=0**｜**改前红✔**（开槽后未补闸时那 3 条）｜**家族取号闸** `shadow/scripts/check-ledger-codepoint-take.mjs` ⇒ **全绿（无新增取号违例）**。
　❷ **格式级✔** —— `rustfmt --edition 2024 --check` 对四个新文件 ⇒ **零 diff**（本仓整体不是 rustfmt 干净 ⇒ ⇒ 只校新增区段）。
　❸ **✅ 编译级／单测级：已测到（2026-12-25，窗开即跑）** —— 守窗纪律全程守住（空闲 ≥2048 MB **且** `cargo/rustc` ＝ 0，串行、前台、`-j 1`；**不抢别刀的窗、不终止他人进程**）：`cargo check --offline --locked --lib --features sherpa -j 1` ⇒ ⇒ **EXIT=0**（`Finished dev profile … in 24.40s`；lib **30 warnings 全在本刀没碰的文件里**）｜`cargo test --offline --locked --lib --features sherpa -j 1` ⇒ ⇒ **EXIT=0**（`running 1468 tests` ⇒ ⇒ **1451 passed / 0 failed / 17 ignored**，53.79 s）｜**本刀 13 条 KWS 新单测逐条全绿**（`kws::registry` 5 ＋ `kws::sherpa` 4 ＋ `kws::required` 4，落在那 1451 条里）｜⚠️ **首跑那一遍有 1 条红、且是本刀引入的**（目录面新增了**可下载**的 KWS 行 ⇒ `models::catalog::tests::every_catalog_entry_offers_exactly_the_addresses_the_old_table_did` 的**旧表地址快照**少了这一行）⇒ ⇒ 已把该行补进快照 ⇒ ⇒ **复跑 EXIT=0**｜⚠️ **那两类红（`E0599 with_dirs` ×5／`E0433 acestep` ×1）在本档根本没出现**（测试二进制**编出来了**、1468 条跑完）⇒ ⇒ 它们**只在移动档**（不带 candle）出现 ⇒ ⇒ **出在父仓移动档基线自身** ⇒ ⇒ **不记成本刀引入的失败，也不当绿**（⚠️ 未在 main 上实跑，属**静态同源判定**）。⚠️ **以下是 12-23 那一遍的留档（当时未测到）** —— 本机 `cargo/rustc` **仍在跑**（另一把刀），空闲内存 0.997–2.706 GiB 波动 ⇒ ⇒ 按守闸（`cargo/rustc` ＝ 0 **且** 空闲内存 ≥ 2048 MB）**不开编** ⇒ ⇒ 缺什么数据：**借用检查器／类型面读数**（`cargo check --offline --locked --lib --features sherpa -j 1`）＋ **本刀 13 条新单测**（`cargo test --offline --locked --lib --features sherpa -j 1`）⇒ ⇒ 补测条件＝ 空闲内存 ≥ 2048 MB **且** 无别的 cargo/rustc ⇒ ⇒ 串行、前台、`-j 1`｜⚠️ **默认 feature 集是 candle ⇒ 不带 `--features sherpa` 编译不到 KWS 代码** ⇒ ⇒ 补测命令**必须**带那一档。｜⚠️ **本轮续记（12:11）**：① 占用窗的是**另一个仓** `diencephalon`（`cargo build --release --no-default-features --offline -j 1`，已 8 h+）⇒ ⇒ 不同 target 目录 ⇒ **无锁争用**，但抢同一台机器内存（**总内存 15.9 GB，空闲仅 500–3519 MB 波动**，另有 2.2 GB `svchost` ＋ 1.16 GB「内存压缩」⇒ 系统已在承压）⇒ ⇒ **42 分钟守窗探针 84 次全 `PROCS=3` ⇒ 窗一次没开 ⇒ 不开编**；② `cargo metadata --offline --locked` ⇒ **EXIT=0，packages=351，workspace_members=1** ⇒ ⇒ 不是「缺包/缺网」；③ `sherpa-onnx-sys` 的 build.rs **先查** `<target>/sherpa-onnx-prebuilt/<资产名>`、命中就**完全不联网** ⇒ ⇒ 已预置静态资产 **123,206,268 B** ＋ 共享 **8,032,957 B**（Windows 默认链接模式走 **Static**）⇒ ⇒ 编译期零联网；④ **手机真跑的那一档是 `--no-default-features --features sherpa`**（脑仓 `mobile-android` ＝ `neuron{default-features=false}` ＋ `sherpa=["neuron/sherpa"]`）⇒ ⇒ 依赖树最小 ⇒ ⇒ 补测**先跑这一档**：`cargo check --offline --locked --lib --no-default-features --features sherpa -j 1`，再跑桌面档 `--features sherpa`；⑤ 已布防**自带守窗闸**的监督式构建脚本（工作树 `target/kws-build.ps1`）⇒ ⇒ 每 20 s 探「空闲 ≥2048 MB **且** `cargo/rustc`=0」⇒ ⇒ **窗开那一刻**才按序开编（每步一个 `.ok` 标记 ⇒ 可断点续跑）⇒ ⇒ 四步退出码汇总在 `target/kws-build-logs/status.json`。｜⚠️ **12:3x 续记**：占用窗的那把刀**换了并行档**（`cargo build --bins --features tauri/custom-protocol --release`，同时 **13 个 rustc** 在跑：bevy／datafusion／zenoh／goosefs／xet…）⇒ ⇒ 窗更不可能开 ⇒ ⇒ 本刀仍**不开编**；已起的监督脚本**进程仍在**（powershell pid 50140，还在守窗），但 harness 的任务追踪被运行时重启**标成 lost** ⇒ ⇒ 读数**不靠通知**、靠**落盘**（`target/kws-build-logs/status.json` ＋ 每步一个 `.ok` 标记）⇒ ⇒ 下一次回来看那两处即可。
　❹ **⚠️ 真机级：未测到** —— 真起进程打 `/v1/audio/kws`（模型库指向主检出的 `models/`，那一族有 `keywords.txt` 286 B ⇒ ⇒ 可跑真权重）**本轮没跑**。

④ **⚠ 仍然欠着的** ——
　❶ **编译级／单测级**（见 ③❸）—— 补测条件同上。
　❷ **真机级** —— 真起 neuron ＋ 真 HTTP 打 `/v1/audio/kws`（用主检出那份 25 件权重）⇒ ⇒ 「命中了哪个唤醒词」那一格要真读数。
　❸ **脑面（`encephalon`）那一格** —— `src/lobes/manifest.rs` 的 `Capability` 枚举要加 `Kws` ＋ 路由 `"/v1/audio/kws"` ＋ `as_str` ＋ `ALL`；`api/neuron_public.rs` 的 `VALID_CAPABILITIES` **自动**含 `"kws"`（它引用本仓 `REGISTERABLE_CAPABILITIES`）⇒ ⇒ 脑面**已经认这个词**，但**没有探针**（认得 ≠ 有探针）⇒ ⇒ 按 VAD 的先例补一条最小推理探针。
　❹ **父仓契约登记（`shadow/scripts/neuron-bundled-models.json` ＋ `scripts/neuron-channels.json` 的 `mobile-android.bundled_models`）** —— ⚠️ **物理上在 shadow 仓**（不在本刀执行目录）⇒ ⇒ 按「写工作目录以外的文件要先拍板」的纪律，本刀**出可直接粘贴的行**（见交付报告 §5）**不代写**。
　❺ **宿主落地那一件**：`filesDir/models/kws/sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01/` 必须落 **5 件 ＋ `keywords.txt`**（那一件 42 B，清单已钉 sha256）⇒ ⇒ 缺它 ⇒ 这一档永远判「不齐」。
　❻ **许可那一格**：训练数据层（WenetSpeech 非商用措辞）⇒ ⇒ 要么取得上游对「WenetSpeech 衍生权重」的书面确认，要么产品侧接受该条款 ⇒ ⇒ 在这之前中文那一支**不上可下载面**。
　❼ **`zh-en-3M-2025-12-20` 那一支未登记**（发布件的文件名未取证）⇒ ⇒ 若要它当**中文**可下载替代品 ⇒ ⇒ 得先取它的文件名与许可。
　❽ **arm64 Android 档仍一条读数没有**（本机只接着 ARMv7，按约定不动）。

⑤ **⚠ 圈码（据实改占 ＋ 删除声明独占一行）：本条占 U+3E0F（㸏）** —— ⚠️ **据实更正（改号那一笔见 ⑫）**：本条 **2026-12-23 当时那一遍**占的那一枚（**U+3DAD（㶭）**）**已退役**（它**低于父仓落地面现水位** ⇒ ⇒ 合线即判「A-backfill-hole（回填历史空洞）」）⇒ ⇒ 据实改占 **U+3E0F（㸏）**（**落笔前那一遍**逐枚双查：字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN（真空闲）**；负控＝父仓落地面水位那一枚 字形 **31** ／ 码位串 **85** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔）｜**当时那一遍的取号依据（留档）**：官方口径（`shadow/scripts/check-ledger-codepoint-take.mjs --verify`，家族根 `C:\Projects\iBLOC`、Depth 7，**207** 本 AGENTS.md ＋ 父仓三面）⇒ ⇒ 候选窗（父仓水位 U+3DA7 之上 8 枚）**逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ 其中 **3 枚已被占用**（U+3DA8 ＝ 0／2、U+3DAE ＝ 2／4、U+3DAF ＝ 15／15）⇒ ⇒ 其余双零 ⇒ ⇒ 取**最高**的一枚双零 ＝ **U+3DAD（㶭）**（**已退役**）｜落笔前 `--verify U+3DAE` 的同一遍**负控**（U+3DAF）字形 15 ／ 码位串 15 ⇒ ⇒ 扫描器**不是恒零的假读数** ✔｜⚠️ **一刀一号、跨仓同号**（与父仓／海马体／synapse 同一枚号）｜⚠️ 正文不写别的裸号当候选（写出来＝占号）｜⚠️ **落笔后复核读数（要这么读，不许当成违例）**：同一支闸对**改占后那一枚**复跑 `--verify` ⇒ **EXIT=1 且判「已被占用」**，但命中**只在我自己这一本**（本工作树 `AGENTS.md`）⇒ ⇒ **别处零命中 ⇒ 不是撞号**（该 `--verify` 是落笔**前**的选号闸 ⇒ ⇒ 落笔后必然把本条自己算成占用）｜⚠️ **替换字符闸**：本条新增区段 **U+FFFD ＝ 0**（`b3d93a9` 基线 0 ／ 本条写完仍 0）✔

⑫ **⚠️ 补节（承 ⑤）—— 据实改占 ＋ 删除声明独占一行** —— 本节**只追加**，不改写上面任何一字。
　❶ **为什么必须改号（不是笔误，是闸的判决）** —— 本条 2026-12-23 那一遍占的那一枚**低于父仓落地面现水位**（落地面＝父仓 `origin/master` 尖端那一面，**提交树面**为准；该面**已声明最高码位 ＝ U+3E08**）⇒ ⇒ 那一枚落在水位**之下** ⇒ ⇒ 取号闸实跑判它「**A-backfill-hole（回填历史空洞）**」⇒ ⇒ 合线即红 ⇒ ⇒ 据实改占。
　❷ **改占的取号依据（官方口径 `check-ledger-codepoint-take.mjs`，`LEDGER_FAMILY_ROOT=C:\Projects\iBLOC`）** —— 候选窗 ＝ **落地面水位之上的 8 枚** ⇒ ⇒ **整窗逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ 其中 **4 枚已被占**（占用源＝**在飞工作树的台账文本** ⇒ ⇒ 按「写出来＝占号」也算占）⇒ ⇒ 其余双零 ⇒ ⇒ 取**窗内最高**的那一枚双零 ＝ **U+3E0F（㸏）**｜**落笔前那一遍** `--verify U+3E0F` ⇒ **字形 0 ／ 码位串 0 ⇒ CLEAN（真空闲）**（EXIT=0）｜负控（落地面水位那一枚）字形 **31** ／ 码位串 **85** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔。
　❸ **为什么取「窗内最高」而不是「最低／第一枚空号」** —— 家法＝**取窗内最高的那一枚双零**（承父仓在飞两把刀各自的取法）⇒ ⇒ 且必须**高于家族此刻全部已声明／已被占的号**（在飞工作树已把父仓那一面抬到 U+3E08 ⇒ ⇒ 之下那些号**落进水位之下** ⇒ ⇒ 落地即成空洞）。
　❹ **删除声明** —— 旧号**已退役**；删除声明写在**改号那一笔**的提交信息里、**独占一行**（格式：「删除台账条目 <字形>（<码位>）」）。
　❺ **⚠️ 本条不写别的裸号当候选**（写出来＝占号）｜⚠️ 字形由码位算出（`String.fromCodePoint`），不凭手打｜⚠️ **替换字符闸**：本节 U+FFFD ＝ 0 ✔｜⚠️ **编译红根因已修**（`src/server/state.rs` 补一行同名局部绑定 ⇒ E0425 消失；提交 `0b5d868`）｜⚠️ **编译级／单测级退出码（2026-12-25）**：**check EXIT=0** ＋ **test EXIT=0**（1468 条 ⇒ 1451 passed / 0 failed / 17 ignored，含本刀 13 条 KWS 单测全绿）｜⚠️ 首跑那 1 条红**是本刀引入的**（目录面新增可下载 KWS 行 ⇒ 旧表地址快照少一行）⇒ 已把该行补进快照 ⇒ 复跑 EXIT=0｜⚠️ **台账闸的 cwd 坑**：那几道闸要读**本仓（shadow）**的基线 commit ⇒ ⇒ 在别的仓的 cwd 下跑会 **EXIT=2「判不了」**（**不是红**）⇒ ⇒ 跑它们**必须 `cd` 到 shadow 仓**


Updated 2026-12-22 (**「基础架构 加速方案 后端引擎都支持筛选」—— 而这一刀真正的收获：**「三根筛选轴共用**同一段实现** ⇒ ⇒ 两端读到的是同一个数」**＋**「后端词表不许有第二份 —— 真相源只能是**腿表**」**＋**「两批目录面语义不许各说各话 ⇒ ⇒ 缺腿的那一行要**写明为什么**」** —— 用户逐字（「基础架构 加速方案 后端引擎都支持筛选」）＋承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（隔离工作树 `.worktrees/feat-auto-20261219-d661981e`，分支 `feat/model-type-categories-20261219`（沿用前两刀那一支 ⇒ 同一支上三刀），基线 `3536bb0`（＝「架构筛选」那一刀的 tip），**未合 main、未推远端**）**：**新增** `src/models/filters.rs`（三根筛选轴的词表内核 ＋ 三段筛选 ＋ 两个包装处理器 ＋ **16 条单测**）；**删** `src/models/architecture.rs`（上一刀那一份内核 ⇒ 本刀**并进** `filters.rs` ⇒ ⇒ **一处实现、一套口径**）；**改** `src/models/mod.rs`、`src/models/contract.rs`（两张面每一行加 `architectures`／`accels`／`engines` ＋ 顶层 `filter` 回声 ＋ **缺腿那一行的 `engine_unavailable_reason`**）、`src/models/category.rs`（三根维度 ＋ 两根新轴 ＋ `model_accels`／`model_engines` ＋ `counts` 六格 ＋ **后端词元多一格 `available`**）、`src/server/mod.rs`（两张面的路由改指带筛选的包装器）、`src/capabilities/catalog.rs` ＋ `src/models/supported.rs`（**去 `const`** —— 见 ②❸）、`tests/model_catalog_contract.rs`（＋10 条 HTTP 级判据 ⇒ ⇒ 全表 **43** 条）、`scripts/check-model-catalog-contract.mjs`（规则 ❾ 扩到三维 ＋ **新规则 ❿** ＋ 变异探针 **+8** ⇒ ⇒ 自检 **61/61**）、两版 `model-catalog-contract.md`、两版 `model-type-categories.md`、`AGENTS.md`（本条）。**未新增第三方依赖**｜**只加面、不改面**（既有字段一字未动，只**加**新字段与 `filter` 回声 ⇒ ⇒ 既有客户端照旧可用）｜**老面 `/v1/models` 一字未动**｜**权重不在仓内**｜**客户端一行代码未落**。

**三根筛选轴（两张目录面都吃）**：`GET /v1/models/supported?architecture=…&accel=…&engine_impl=…` ＋ `GET /v1/models/available?…` ⇒ ⇒ **三段共用同一段实现**（`apply_filters` ＋ `entry_matches`）⇒ ⇒ **大小写不敏感的精确匹配**、**逗号分隔 ＝ 或**、**未知值 ⇒ 200 ＋ 空清单**（不报错，与老面 `?engine=` 同一口径）、回声 `filter` 三格（没筛时都是 `null`）、`count` 永远等于 `data` 的长度、**三段之间是「与」**。

**五条承重不变量**：❶ **筛选由 neuron 执行**（客户端不自己筛；三段共用一段实现 ⇒ ⇒ 两端读到的是同一个数）｜❷ **「没说」不许被当成「有」** —— 那一维是**空数组**的条目 ⇒ ⇒ **按任何值筛都不命中**｜❸ **筛选 ≠ 分档** —— 分档那一维仍然是类型轴（架构答「哪一族」、加速档答「哪一档加速能跑」、后端答「哪个后端服务」，三个都答不了「这是哪一类模型」）｜❹ **后端词表只有一个来源**（腿表 ⇒ 见 ②❶）｜❺ **缺腿的那一行要写明为什么**（见 ②❷）。

① **✅ 这一刀落了什么** —— 本条占 **U+3D65（㵥）**。
　❶ **后端词表改成「从腿表派生」** —— **删掉**手写的 `EXECUTION_BACKENDS`（第二份名单＝漂移源）⇒ ⇒ 词元由 `catalog::ENGINE_LEGS` 派生：一条腿的主人 ＝ 腿表里同一条腿的第一行 ⇒ ⇒ 别名归回主人（`gguf` → `llamacpp`、`onnx` → `tract`；`burn` 那条腿叫 `voxcpm|ming3`、主人是 `burn`）｜candle 腿上的**统统是 `candle`**（`mage_vl`／`gemma2`／`mxbai`／`jina`／`bge`／`moss-image`… ⇒ ⇒ **模型族不是后端 id**）｜无条件受理的名字就是它自己（`ort`／`paddle-ocr`）｜**`cloud`／空串／远端 API（`cohere`）拿不到词元** ⇒ ⇒ 那一族的 `engines` 是**空数组** ⇒ ⇒ 「Cloud」那一档在后端引擎轴上**结构上**长不出来。
　❷ **缺腿的那一行补上原因** —— 三张面（支持面／可得面／类型面）都带 `engine_unavailable_reason`（**与 `catalog::leg_unavailable_reason` 同源同句**）⇒ ⇒ 可得面那一格 `engine_impl` 变成 `unavailable` 时，客户端**拿得到为什么**；类型面那一维的每个后端词元另带 `available`（这一版大脑有没有编那条腿）⇒ ⇒ 客户端可以把那个筛选项标成「这台大脑没编那条腿」。
　❸ **加速档那一张表补 `paddle-ocr`** ⇒ cpu —— PP-OCR 的**默认执行器是 tract**（`src/ocr/paddle_runtime.rs` 的原话：「Default is tract — pure Rust, no external runtime binary — with `ort` as the explicit fast path」）⇒ ⇒ 默认那条腿只有 CPU；`ort` 那条路是**运行期环境变量**选的 ⇒ ⇒ **不是静态能力声明** ⇒ 不进那张表。
　❹ **判据闸升到内容级（规则 ❿）** —— ❶「**架构筛选这一格没生效**」（三段筛选那一段里三个维度字段名都得在 ＋ 两个包装处理器都得调 `apply_filters`）｜❷「**支持面／可得面两处口径不一致**」（两面每一处 `"architectures":` 都必须来自 `filters::dimensions` ＋ 走同一段实现的调用点必须够数：支持面 2 ＋ 可得面 2 ＋ 手放 1）｜❸ 后端词元必须从腿表派生（**代码里不许出现字面量 `"cloud"`** ＋ 不许再手编第二份名单）｜❹ 加速档那一张表的键**必须是腿的主人**（双向：键 ∈ 主人 ＋ 目录里真在用的主人必须有一行）。
　❺ **HTTP 级判据 +10 条**（全表 43 条）—— 两面同一枚条目的三根维度**逐字一致**｜后端词元从腿表派生｜缺腿那一行在两面都带原因｜未知值在两面都 200 ＋ 空清单。

② **⚠ 真撞（三条）** ——
　❶ **两个来源必然漂** —— 本刀原先手写的 `EXECUTION_BACKENDS`（9 枚）与 main 的腿表是两族东西 ⇒ ⇒ 本刀改成**从腿表派生** ⇒ ⇒ **真相源只剩一个**（闸里有一条钉住「不许再出现第二份」）。
　❷ **两批目录面语义不许各说各话** —— main 那一刀把「缺腿」写成了 `unsupported_reason`（只在支持面），可得面那一格 `engine_impl` 变成 `unavailable` 却**没有为什么** ⇒ ⇒ 本刀三张面统一补 `engine_unavailable_reason`（**同一句话**）⇒ ⇒ 客户端不会拿着一个空 `engines` 自己猜。
　❸ **⚠️ main 那一刀**（ASR 500 的产品修法，`bf10496`）**在稳定版 Rust 上编不过** —— 它把 `leg_feature`／`leg_name`／`feature_on`／`advertised_engine_impl`／`known_engine` 写成 `const fn`，而**在 `const fn` 里比较 `str`（`==`）与 `match` `&str` 至今还不稳定**（E0658）⇒ ⇒ **整个仓 21 个错误、编不出来**（那一刀的台账自己写着「编译级未测到」⇒ ⇒ 那一刀**从未编过**）⇒ ⇒ 本刀**去 `const`**（**行为一字未变**；仓里也没有 `const` 上下文用它们）⇒ ⇒ 编得过。**这条是真缺陷，不是本刀引入的** ⇒ ⇒ 记在这里，免得下一个人再撞。

③ **⚠ 读数（分档，不许用低档冒充高档）** ——
　❶ **判据级✔** —— `node scripts/check-model-catalog-contract.mjs` ⇒ **EXIT=0**（绿）｜`--selftest` ⇒ **61/61**（原 53 仍全绿 ＋ **新 8 条**变异探针全被逮到：云端被算成一个后端／后端词表又变成手编的第二份／加速档那一张表的键不是腿的主人／目录里真在用的后端在加速档表里没有一行／**架构筛选那一格没生效**／有一个包装处理器不调筛选／**支持面与可得面两处口径不一致**／有一面不走同一段实现／缺腿的那一行没有理由）｜**改前红✔** —— 把同一支闸拷进 `origin/main`（4cc36e1）的干净导出树 ⇒ ⇒ **红（1 条：缺 `src/models/filters.rs`）EXIT=1** ⇒ ⇒ 这把尺子不是恒绿的假读数 ｜既有闸 `check-engine-impl-availability.mjs` **EXIT=0**（自检 6/6）｜`check-engine-recommendation-contract.mjs` **EXIT=0**｜`check-embedding-dims-declared.mjs` **EXIT=0**｜`node scripts/perf-lint.mjs perf/neuron-perf.txt` ⇒ **ok**。
　❷ **编译级✔（部分）** —— `cargo check --offline --locked --lib -j 1` ⇒ **EXIT=0**；lib 档 warning **37**（其中 **E0133 ×1**）⇒ ⇒ **本刀触及的八个源文件零警告**（警告全在 `src/music/*`／`src/mage_vl/*`／`src/models/huggingface.rs`／… 等**本刀没碰**的文件里）⇒ ⇒ **零新增**。
　❸ **⚠️ 单测级：未测到** —— `cargo test --offline --locked --test model_catalog_contract`（**43** 条）＋整库 `cargo test --offline --locked --lib` **本刀还没跑完** ⇒ ⇒ 守闸：空闲内存掉到 **0.61 GiB < 2 GiB** ＋ 别的刀正在 `cargo build --release` ⇒ ⇒ **不开编** ⇒ ⇒ 那一格**欠着**（补测条件＝ `cargo/rustc` ＝ 0 **且** 空闲内存 ≥ 2048 MB **且** C 盘 ≥ 100 GiB（本机 815 GiB ✔）⇒ ⇒ 串行、前台、`-j 1`）。
　❹ **⚠️ 真机级：未测到** —— 真起服务读数（端口 19100、独立 target 目录）**要重新跑** ⇒ ⇒ 上一刀那一遍读数里 `EXECUTION_BACKENDS` 口径的格子（加速档 8 枚／后端 8 枚）**已经过期**（本刀把后端词表改成派生、加了 `paddle-ocr`、加了 `available` 那一格）⇒ ⇒ **旧读数不许引用**。

④ **⚠ 仍然欠着的** ——
　❶ **单测级**（见 ③❸）—— `cargo test --offline --locked --test model_catalog_contract` ＋ 整库 `--lib`。
　❷ **真机级**（见 ③❹）—— 真起进程 ＋ 真 HTTP 重跑三根筛选的读数（含缺腿那一行的 `engine_unavailable_reason` 实际长什么样 ＋ 轴上 `available` 的取值）。
　❸ **客户端那一端：三根筛选轴一行代码未落** —— 两端客户端的解析器只留四个字段 ⇒ ⇒ **未声明字段被丢** ⇒ ⇒ 迁移清单 **D11–D14／M8–M11**（本批**只给清单、不落客户端代码**）｜类型面那一半**已落地**（shadow master 的 `b79d3dc0`，26 个文件）⇒ ⇒ **「Cloud」那一档在两端真的消失了**（`neuronCapabilityWords` 已成**死代码**，全仓无调用点）。
　❹ **能力面（`/v1/capabilities/*`）那一格仍写声明名** —— 那一刀（ASR 500 产品修法）自己记的**已知缺口** ⇒ ⇒ 本刀**没动它**（本刀只修客户端真读的那两面）⇒ ⇒ 归另一刀。
　❺ **与「多引擎 benchmark 与推荐」那一刀的对齐建议仍开着** —— 两边**后端标识域**不一致（那边混进 `candle-bge`／`candle-mxbai`／`candle-jina`／`cohere`）＋ **加速档形态**不同（那边是 `device=cpu` 这种复合串）＋ **字段名**不同（`engines[]` vs `backend`）⇒ ⇒ 三条建议（后端标识域取一份 ＋ 加速档拆成 `device`／`dtype` 两栏 ＋ 推荐面也接三维筛选）写在交付文档两版里 ⇒ ⇒ **本刀不动那一刀的文件**（它已合进 main ⇒ ⇒ 归另一刀）。
　❻ **arm64 Android 档仍一条读数没有**（本机只接着 ARMv7 设备，按约定不动）。

⑤ **⚠ 圈码：本条占 U+3D65（㵥）** —— 官方口径（`shadow/scripts/check-ledger-codepoint-take.mjs --verify`，家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ **一次单遍扫 17 枚**：字形／码位串双查（禁正则、字面 split 计数）⇒ ⇒ 其中 **4 枚不可取**（已被别的刀占用 ⇒ ⇒ 占用即占号，预留也算）⇒ ⇒ 取**最高**的双零 ＝ **U+3D65**｜⚠️ 同一遍的**负控** U+3D4F（㵏）⇒ 字形 **28** ／ 码位串 **46** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **一刀一号、跨仓同号**（与父仓／海马体／synapse 同一枚号）｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）。

**补节（承 U+3D65）—— 把这一刀送进默认分支（补齐编译级／单测级／真机级读数 ＋ 合线 ＋ 推送 ＋ 三处 sha 读回）** —— 本节**只追加**，不改写上面任何一字；并**明确接管**本条 ③❸／③❹ 那两格「未测到」（那两格写于本刀还没跑编译与真机的时候）。

> 信封：epoch=2026-12-22 | authority=measured | scope=repo | source=本条 U+3D65 的落笔后收尾（补齐三级读数 ＋ 合线 ＋ 推送 ＋ 三处 sha 读回） | 读数=见下 | status=active | supersedes=none

❶ **单测级✔（本条 ③❸ 那格「未测到」在此作废）** —— 编译窗口（`cargo/rustc` ＝ 0 **且** 空闲内存 ≥ 2048 MB **且** C 盘 ≥ 100 GiB）开时补跑：整库 `cargo test --offline --locked --lib -j 1` ⇒ ⇒ **1401 passed / 0 failed / 17 ignored**（EXIT=0）｜`cargo test --offline --locked --test model_catalog_contract -j 1` ⇒ ⇒ **43 passed / 0 failed**（HTTP 级全表 43 条）｜**本刀补的那三条既有判据逐条点名通过**（`test_catalog_entries_lists_all_supported`／`test_catalog_lists_unsupported_qwen3_8_models_with_reasons`／`every_catalog_entry_offers_exactly_the_addresses_the_old_table_did`）—— 那三条在 `origin/main`（4cc36e1）上**本来就是红的**（真因＝main 那一刀让 `unsupported` 那一格**两族共用**，而判据仍拿 `unsupported.is_none()` 当「有地址的那一族」的筛法）⇒ ⇒ **本刀只改判据分母、不改产品语义**（`Catalog::counts()` 早就按同一口径算）⇒ ⇒ 断言仍承重、且与 feature 集无关。

❷ **真机级✔（本条 ③❹ 那格「未测到」在此作废）** —— 真起进程（`target/debug/examples/neuron_server.exe`、端口 19100、独立 `NEURON_MODELS_DIR`）＋ **真 HTTP**：
　　❶ **三根筛选轴真的筛得动** —— 支持面 **61** 条／可得面 **54** 条｜`?accel=cuda` 45｜`?accel=CUDA` 45（逐字同一份清单）｜`?accel=cpu,cuda` **55**｜`?accel=metal` 23｜`?accel=vulkan` 9｜`?accel=qnn` 5｜`?accel=no-such-accel` **200 ＋ 0 条**（不报错）｜`?engine_impl=candle` 23｜`sherpa` 5｜`tract` 1｜**`paddle-ocr` 3**｜`ort` 7｜**`cloud` 0**｜**`cohere` 0**｜`no-such-backend` 0｜`sherpa,tract` 5｜三维交集 `architecture=bert&accel=cpu&engine_impl=candle` **5**｜`bert&accel=vulkan` **0**｜可得面 `?accel=cuda` 43｜`?engine_impl=candle` 23｜`?engine_impl=paddle-ocr` 1。
　　❷ **目录面与注册面同源同形（main 那一刀的缺口补上了）** —— 后端引擎轴 **9** 枚（burn 4／candle 23／litert 3／llamacpp 3／mistralrs 7／ort 7／**paddle-ocr 3**／sherpa 5／tract 1）＋ 每枚带 `available`（这一版大脑**只**编了 candle／ort／paddle-ocr 那三条腿）｜加速档轴 cpu **55/54**｜cuda 45/44｜metal 23/23｜directml 12/12｜nnapi 12/12｜openvino 12/12｜qnn 5/5｜vulkan 9/9。
　　❸ **缺腿的那 21 行写明了为什么** —— `engine_impl="unavailable"` ＋ `engine_unavailable_reason`（**与 `catalog::leg_unavailable_reason` 同源同句**）：`asr/qwen3-asr-0.6b` ⇒「这台大脑没编 llamacpp 那条腿 ⇒ ⇒ 这一枚 asr 服务不了（这一枚要的是 llamacpp 那条实现）」；`asr/sensevoice-small` ⇒ 同一句句式说的是 **sherpa** 那条腿，而它的 `engines` 仍写 `["sherpa","tract"]` ⇒ ⇒ **静态那一格保留声明的后端，行级那句话说的是这一版大脑服务不了什么**。
　　❹ **「Cloud」在两根轴上都长不出来** —— `engines`／`accels` 为空的只有 **6** 条（3 条云端 ＋ 3 条盘上手放：`asr/cohere-transcribe-2.0`／`-nano`、`llm/qwen2.5-0.5b-q4_k_m`）｜OCR 三条**不再**为空（`engines=paddle-ocr`、`accels=cpu`）｜`?engine_impl=cloud` **0** 条、`?engine_impl=cohere` **0** 条 ⇒ ⇒ **结构上**长不出来。
　　❺ **类型轴与类别轴** —— 类型轴 **9 档**：llm **20**／tts 7／asr 9／rerank 3／embedding 6／vision 7／ocr 3／imagegen 1／vad 1（合计 57）｜类别轴：`local_ready` 33／`local_downloadable` 21／`local_runtime_only` 3／`cloud_only` 3（`local=false`）／`hardware_insufficient` 1（`local=false`）／`architecture_unsupported` 0。

❸ **判据级✔（在**合并后的树**上复跑）** —— `node scripts/check-model-catalog-contract.mjs` ⇒ ⇒ **绿，EXIT=0**｜`--selftest` ⇒ ⇒ **61/61**（EXIT=0）｜既有闸 `check-engine-impl-availability.mjs` EXIT=0（自检 6/6）／`check-engine-recommendation-contract.mjs` EXIT=0／`check-embedding-dims-declared.mjs` EXIT=0｜**改前红✔**（同一支闸拷进 `origin/main` 4cc36e1 的干净导出树 ⇒ ⇒ **红 1 条、EXIT=1**）｜⚠️ **合并树与分支尖端的 `src`／`tests`／`scripts` 三面逐字节相同**（`git diff --stat` 空）⇒ ⇒ 上面那些编译级／单测级读数**逐字适用于合并后的树**。

❹ **合线（在隔离工作树里做，主检出一个字节不许碰）** —— 工作树 `C:\Projects\iBLOC\neuron\.worktrees\merge-3d-20261222`（分支 `merge/model-filters-20261222`，基点＝**合线前的远端 `origin/main`＝`4cc36e1`**）｜**特性提交 `982ed69`**（两版交付文档读数表改写；其上依次是 `34108af` 判据分母修复、`d515fe0` 交付文档、`fe53d2d` 台账本条、`f654bd7` 去 `const`、`1e86908` 与新腿口径对齐、`f89fa5c` 先并 main）｜`git merge-tree --write-tree 4cc36e1 feat/model-type-categories-20261219` ⇒ ⇒ **EXIT=0**（结果树 `ad3e067`，零冲突）｜`git merge --no-ff` ⇒ ⇒ **合并提交 `b7d9005`**（双亲 **`4cc36e1` ＋ `982ed69`**）｜冲突标记 **0** 处｜**15 文件 ／ 3132 增 157 删**（含**新** `src/models/filters.rs` ＋ 闸的新规则与判据）｜**未改任何版本号｜未增删任何端点｜未改任何面形状**（只**加**新字段与 `filter` 回声）｜**未新增第三方依赖**｜**老面 `/v1/models` 一字未动**。

❺ **推送与三处 sha 读回** —— 走一次性 `-c http.https://github.com.proxy=` 直连（**两个 gitconfig 一个字未改**）｜**只推默认分支那一条远端引用**（不建 PR／不发 Pages／不删分支／不动别的远端引用）｜远端回执 **`4cc36e1..b7d9005  b7d9005 -> main`**（快进，**零 force**）｜**三处 sha 逐字一致**：隔离工作树 HEAD ＝ `refs/remotes/origin/main` ＝ `git ls-remote origin main` ＝ **`b7d900520d08c79cae493ce9f8223d1b55c2c13f`** ✔｜**祖先判定** `merge-base --is-ancestor 4cc36e1 refs/remotes/origin/main` ⇒ ⇒ **EXIT=0**｜⚠️ **主检出一个字节未碰**：`git status --porcelain` 仍 **14 项**（12 已修改 ＋ 2 未跟踪），主检出的本地 `main` 指针仍停在 `aeefb09` ⇒ ⇒ 那 14 项在飞面**没有被合线盖住**。

❻ **⚠ 仍然欠着的** —— ❶ **客户端那一端：三根筛选轴一行代码未落**（两端解析器只留四个字段 ⇒ ⇒ 未声明字段被丢）⇒ ⇒ 迁移清单 **D11–D14／M8–M11**（本批**只给清单、不落客户端代码**）｜类型面那一半**已落地**（shadow master 的 `b79d3dc0`，26 个文件）⇒ ⇒ **「Cloud」那一档在两端真的消失了**（`neuronCapabilityWords` 已成**死代码**）｜❷ **能力面（`/v1/capabilities/*`）那一格仍写声明名** ⇒ ⇒ 本刀**没动它**（本刀只修客户端真读的那两面）⇒ ⇒ 归另一刀｜❸ **与「多引擎 benchmark 与推荐」那一刀的后端标识域仍不一致**（那边混着 `candle-bge` 等模型族 id ＋ 加速档是 `device=cpu` 这种复合串 ＋ 字段名 `backend` vs `engines[]`）⇒ ⇒ 三条建议写在两版交付文档里 ⇒ ⇒ 归另一刀｜❹ **真机级只覆盖目录面与筛选**（**没跑**真正的下载／加载／推理链）｜❺ **arm64 Android 档仍一条读数没有**（本机只接着 ARMv7 设备，按约定不动）｜❻ **本补节自己还要再合一次线**（它写的是上面的合并提交 `b7d9005` ⇒ ⇒ 补节本身另起一笔、`--no-ff` 再合一次、推一次）⇒ ⇒ 那一笔的 sha 与回执由下一次推送读回。

**续节（承 U+3D65）—— 本补节那一笔的合线与推送回执（承上节 ❻❻）** —— 本节**只追加**，不改写上面任何一字。

> 信封：epoch=2026-12-22 | authority=measured | scope=repo | source=本条 U+3D65 补节的落笔后收尾（补节自身那一笔的合线 sha ＋ 推送回执） | 读数=见下 | status=active | supersedes=none

❶ **补节那一笔的合线** —— 工作树 `.worktrees/merge-3d-20261222`（分支 `merge/model-filters-20261222`，基点＝**`b7d9005`**＝上节那一刀的合并提交）｜特性提交 `efc1469`（**只改** `AGENTS.md` 21 行＝本补节本身）｜`git merge --no-ff` ⇒ ⇒ **合并提交 `1fb5209`**（双亲 **`b7d9005` ＋ `efc1469`**）｜冲突标记 **0** 处｜**1 文件 ／ 21 增 0 删**。

❷ **推送与三处 sha 读回（第二次）** —— 走一次性 `-c http.https://github.com.proxy=` 直连（**两个 gitconfig 一个字未改**）｜**只推默认分支那一条远端引用**｜远端回执 **`b7d9005..1fb5209  1fb5209 -> main`**（快进，**零 force**）｜**三处 sha 逐字一致**：合并工作树 HEAD ＝ `refs/remotes/origin/main` ＝ `git ls-remote origin main` ＝ **`1fb52095fd0031b1507924418aa72fcb8d53b667`** ✔｜**祖先判定**：`4cc36e1` 与 `b7d9005` 对新尖端**各 EXIT=0** ｜⚠️ **主检出一个字节未碰**：`git status --porcelain` 仍 **14 项**（12 已修改 ＋ 2 未跟踪），本地 `main` 指针仍停在 `aeefb09` ⇒ ⇒ 那 14 项在飞面**没有被合线盖住**。

❸ **本续节这一笔（直落在合并后的树上 ⇒ ⇒ 推后远端 `main` 的尖端就是本笔）** —— 本节写在上节之后 ⇒ ⇒ 它自己**不是**特性分支的合并（父＝`1fb5209`）⇒ ⇒ 推后远端默认分支上，本刀在 neuron 这一侧的落点**到此闭合**。

❹ **清理** —— 按「工作区干净 ＋ 已在远端默认分支 ＋ 无进程占用」三条件判：本刀**只**清掉那次合线用的**临时合线工作树**（`.worktrees/merge-3d-20261222` ＋ 分支 `merge/model-filters-20261222`）｜**特性工作树** `.worktrees/feat-auto-20261219-d661981e`（分支 `feat/model-type-categories-20261219`）**保留** —— 它存着本刀的交付文档与接续笔记 `RESUME.md`，留着也便于复核本刀那一支的历史；⚠️ 主检出的 **14 项在飞面一件不许碰** ⇒ ⇒ 那一格**不在**清理范围内。

Updated 2026-12-22 (**「neuron 目录面与注册面那一格必须同源同形」—— 而这一刀真正的收获:**「**客户端照目录面递 ⇒ ⇒ 目录面说错一个字，服务器就背 500 的锅**」** —— 承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

> 信封：epoch=2026-12-22 | authority=measured | scope=project | source=事项「neuron 模型目录与下载」＋ 主对话口径「目录面广告的 engine_impl 必须落在注册面 parse 在本构建里受理的那一集合里」 | 改动=neuron〔**改** `src/capabilities/catalog.rs`（**新** ENGINE_LEGS 腿表 ＋ CAPABILITY_ENGINE_NAMES 受理表 ＋ advertised_engine_impl／leg_unavailable_reason 等助手）｜**改** `src/models/supported.rs`（**新** advertised_engine_impl／engine_leg 两个访问器 ＋ 两条单测）｜**改** `src/models/catalog.rs`（/v1/models 出仓那一格 ＋ 缺腿那一行标「不支持」＋原因）｜**改** `src/models/contract.rs`（支持面／可得面两处出仓那一格 ＋ 支持面的 supported／unsupported_reason）｜**改** `src/llm/mod.rs`（LlmImpl::parse 补 "mage_vl" 臂 ＋ 一条单测）｜**改** `src/server/state.rs`（注册面 engine_error：十一条槽 ＋ 未知能力名 ⇒ 400 ＋ 一条单测）｜**新** `scripts/check-engine-impl-availability.mjs`（六条判据 ＋ 6 条变异自检）｜`AGENTS.md`（本条）〕—— 未新增第三方依赖｜未改任何面形状（只多了「那一格的值」与「缺腿那一行的原因」）｜**Rust 编译级读数未取**（见 ③❸）｜未改本仓 main 的任何文件（主检出的在飞改动是别的会话的） | 读数=见 ③ | status=active | supersedes=none

① **✅ 这一刀落了什么** —— 本条占 U+3D57（㵗）。
　❶ **广告那一格按「本构建真有的腿」出仓** —— 目录面不再无条件广告 `llamacpp`／`sherpa`／`litert`／`mistralrs`／`burn` 那几条可能没编进去的腿 ⇒ ⇒ 缺腿时广告 **`unavailable`**（沿用 `AsrImpl::as_str()` 既有的口径，不新造词）⇒ ⇒ **客户端照目录面递 ⇒ ⇒ 递不出一个注册面认不得的名字**。
　❷ **缺腿的那一行要「明确不支持」＋一句原因** —— `/v1/models` 与 `/v1/models/supported` 两面都带 `supported:false` ＋「这台大脑没编 xxx 那条腿 ⇒ ⇒ 这一枚 xxx 服务不了」⇒ ⇒ 不再是「看着能下、下完注册不上」。
　❸ **注册面把错分成三类，都不再 500** —— ❶「这个引擎名存在、这台大脑没编那条腿」⇒ ⇒ 400 ＋ 点名那条腿；❷「这个能力槽压根不认这个引擎名」⇒ ⇒ 400 ＋ 列出这槽认谁；❸ 别的解析失败 ⇒ ⇒ 原样带出去 ⇒ ⇒ **500 的语义还给「服务器自己坏了」**（客户端递错引擎不是服务器坏了）。
　❹ **腿名认全** —— `LlmImpl::parse` 补 `"mage_vl"` 臂（candle 上的模型族实现 ⇒ ⇒ 受理它＝受理 candle 那条腿 ⇒ ⇒ 门控跟着 candle 走）⇒ ⇒ 那一枚从「任何构建注册它都 500」变成「candle 编进来就能注册」。
　❺ **判据闸与目录面同刀落地** —— `scripts/check-engine-impl-availability.mjs`：**六条判据**（受理／同名同源／出仓走那一格／缺腿要说明／注册面不许 500／腿名认全）＋ **6 条变异探针自检**。

② **⚠ 真撞（三条）** ——
　❶ **闸自己先撞了一次真读数**：闸的头一版按「文件里第一个 parse()」取受理臂 ⇒ ⇒ `vision/mod.rs` 里有**两个** parse（`VisionTask` 与 `VisionImpl`）⇒ ⇒ 闸把 7 枚 vision 目录条目误判成「注册面不受理」⇒ ⇒ **是闸的错，不是代码的错** ⇒ ⇒ 改成**按 impl 块取臂**才逐条对上。
　❷ **「这条腿有没有」有两种算法**：目录面那一格的门控与注册面受理臂的门控**必须同一组 feature** ⇒ ⇒ 只按「feature 在不在 default」判会**假绿**（默认构建里 candle 在 ⇒ 看着安全，可 `--no-default-features` 一编就红）⇒ ⇒ 闸比的是**同名同源**，不是「在不在 default」。
　❸ **tts 的 burn 那条腿是两个 feature 的任一**（`voxcpm`／`ming3`）⇒ ⇒ 旧解析器把 `cfg(any(...))` 当成「无条件」⇒ ⇒ 那一枚差点被漏掉 ⇒ ⇒ 新闸逐条读臂的门控谓词。

③ **⚠ 读数（分档，不许用低档冒充高档）** ——
　❶ **判据级✔** —— `node scripts/check-engine-impl-availability.mjs` ⇒ **EXIT=0**（目录面 **54** 枚条目逐条对上；默认构建下 **21** 枚缺腿 ⇒ 如实标 `unavailable` ＋ 原因）｜`--selftest` ⇒ **6/6 枚变异被逮到、EXIT=0**（每枚各把对应判据打红）｜**负控**＝闸自身的六枚变异全红 ⇒ ⇒ 这把尺子不是恒绿的假读数 ✔
　❷ **既有闸未回归** —— `check-model-catalog-contract.mjs` ⇒ **EXIT=0**｜`check-embedding-dims-declared.mjs` ⇒ **EXIT=0**（上一刀那把）｜`rustfmt` 对**本次新增区段**无异议（仓内本来就不是全仓 rustfmt 干净 ⇒ ⇒ 只校新增区段，不整体重排无关行）。
　❸ **⚠️ Rust 编译级／单测级：未测到** —— 本机空闲内存 **899 MB < 2048 MB** 且有 **3** 个 rustc/cargo 在跑（另一把刀在编）⇒ ⇒ 按守闸**本轮不开编** ⇒ ⇒ `cargo test --offline --locked --lib` **没跑** ⇒ ⇒ 本刀那几条单测（目录面↔注册面逐条受理／缺腿⇒unavailable／mage_vl 不再 Err／引擎错是 400）**只写了、没跑** ⇒ ⇒ **欠着，不许拿判据级冒充编译级**。

④ **⚠ 仍然欠着的** ——
　❶ **编译级与单测级**（见 ③❸）—— 补测条件＝ `cargo/rustc` ＝ 0 **且** 空闲内存 ≥ 2048 MB **且** C 盘 ≥ 100 GiB（本机 838.5 GiB ✔）⇒ ⇒ 串行、前台、`-j 1`。
　❷ **真机级** —— 桌面端选 Qwen3-ASR ⇒ ⇒ **不许再出 500**（要下一个 Windows 整包带上这批 neuron 代码；⚠️ 客户端那层「红色浮层盖住任务行」属 shadow 仓桌面端 UI ⇒ ⇒ 归客户端那一刀，不在本条）。
　❸ **能力面（`/v1/capabilities/*`）那一格仍写声明名** —— 本条修的是**客户端真读的那两面**（`/v1/models`／`/v1/models/supported`／`/v1/models/available`）⇒ ⇒ 能力面说的是「哪一族实现」，本条**没动它** ⇒ ⇒ 记为**已知缺口**，不算本刀完成。
　❹ **`gte-base` 实测维数**与**「记忆／向量检索」真跑**仍归另两刀（本条不越界）。

⑤ **⚠ 圈码：本条占 U+3D57（㵗）** —— 官方口径（`shadow/scripts/check-ledger-codepoint-take.mjs --verify`，家族根 `C:\Projects\iBLOC`，Depth 7，**189** 本 AGENTS.md ＋ 父仓三面）⇒ ⇒ 落笔前 **字形 0 ／ 码位串 0 ⇒ CLEAN（真空闲）**｜负控 U+3D4F（㵏）字形 **15** ／ 码位串 **25** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔｜⚠️ **一刀一号、跨仓同号**｜⚠️ 本条正文**只写自己这一枚**（写别人的裸号＝占号）。

**补节（承 U+3D57）—— 把这一刀送进默认分支（合线 ＋ 推送 ＋ 三处 sha 读回）** —— 本节**只追加**，不改写上面任何一字。

> 信封：epoch=2026-12-22 | authority=measured | scope=repo | source=本条 U+3D57 的落笔后收尾（合线 ＋ 推送 ＋ 三处 sha 读回） | 读数=见下 | status=active | supersedes=none

❶ **合线（在隔离工作树里做，主检出一个字节不许碰）** —— 工作树 `C:\Projects\iBLOC\neuron\.worktrees\feat-asr-engine-availability-20261222`（分支 `feat/asr-engine-availability-20261222`，基点＝**合线前的远端 `origin/main`＝`aeefb09`**）｜**特性提交 `bf10496`**（8 文件 ／ 936 增 40 删：六个 Rust 文件 ＋ 新闸脚本 ＋ AGENTS.md）｜`git merge-tree --write-tree` 预演 **EXIT=0**（零冲突，结果树 `12a868e`）｜`git merge --no-ff` ⇒ ⇒ **合并提交 `59d0d2c`**（双亲 **`aeefb09`** ＋ **`bf10496`**）｜冲突标记 **0** 处｜**未改任何版本号｜未增删任何端点｜未改任何面形状**（只多了「那一格的值」与「缺腿那一行的原因」）｜**未新增第三方依赖**。
❷ **闸读数（合线后复跑）** —— 新闸 `scripts/check-engine-impl-availability.mjs` **EXIT=0**（目录面 **54** 枚条目逐条对上；默认构建下 **21** 枚缺腿 ⇒ 如实标 `unavailable` ＋ 原因）｜`--selftest` **6/6（EXIT=0）**｜既有闸 `check-model-catalog-contract.mjs` **EXIT=0**｜`check-embedding-dims-declared.mjs` **EXIT=0**｜台账三闸：圈码 **EXIT=0**（提交树面 1242 条条目、零违规）｜可读性 **EXIT=0**（工作树／索引／提交三面各 6/6）｜替换字符 **EXIT=1 ＝ 3 处基线既有**（AGENTS.md 两处 ＋ `shadow-desktop/src-tauri/src/lan_shared/client.rs` 一处）⇒ ⇒ **本刀零新增红**。
❸ **推送** —— 直连一次性代理覆盖（`-c http.https://github.com.proxy=`）、一次一仓、**只推默认分支那一条远端引用**、**零 force**、两个 gitconfig 逐字未改 ⇒ ⇒ 回执 `aeefb09..59d0d2c`；推后三处 sha 逐字一致＝ **`59d0d2c`**（本地 HEAD ＝ 本地 `refs/remotes/origin/main` ＝ `ls-remote origin main`）｜祖先判定：特性提交 `bf10496` 与旧尖端 `aeefb09` 对新尖端 **各 EXIT=0** ⇒ ⇒ 全为快进。
❹ **编译级／单测级：未测到** —— 同上（本机空闲 899 MB ＜ 2048 MB 门槛 ＋ 另一把刀在编）⇒ ⇒ 本刀那几条单测（目录面↔注册面逐条受理／缺腿⇒unavailable／mage_vl 不再 Err／引擎错是 400）**只写了、没跑**；补测条件＝ `cargo/rustc` ＝ 0 且空闲内存 ≥ 2048 MB 且 C 盘 ≥ 100 GiB（本机 838.5 GiB ✔）⇒ ⇒ 串行、前台、`-j 1`。
❺ **仍然欠着的** —— 真机级（桌面端选 Qwen3-ASR ⇒ ⇒ 不许再出 500；欠下一次 Windows 整包带上这批 neuron 代码；⚠️ 客户端那层「红色浮层盖住任务行」归 shadow 仓客户端那一刀）｜能力面（`/v1/capabilities/*`）那一格仍写声明名 ⇒ ⇒ 记为**已知缺口**（本刀只修客户端真读的那两面）｜`gte-base` 实测维数与「记忆／向量检索真跑」归另两刀。
**补节（承 U+3D51）—— 客户端那一格也补上了（同一刀 ⇒ ⇒ 不另占号）**：本条 ④❹ 写「客户端显示那一格未做」⇒ ⇒ **那一句已被本补节取代**：桌面端 `shadow-desktop/src/pages/EncephalonStatusPage.tsx` 已在「系统状态」页加了一张「推理档位（GPU / CPU）」卡片（当前 EP／**降级原因原文**／选档原因／显存事实／读不到时的一句说明），每 5 秒随状态一起轮询；⚠ **纯显示，不参与决策**（选档判断归 neuron 内部 —— 用户 2026-12-24 口径）；⚠ **读不到就不显示**（不猜、不报错 —— 档位是附加信息，不该把「取不到」变成整页的错）。⇒ ⇒ shadow 侧第二笔提交 `f34d8f43`（合入 master 的合并提交 `8f9ab28`）。⚠ **前端未跑 tsc／vitest**（本刀硬约束：不开编译）⇒ ⇒ 类型级／组件级读数**未取**。⚠ ④❹ 其余各条（编译级／出包级／真机四格／许可文案／Linux 侧那一族）**仍然欠着**。

Updated 2026-12-24 (**「CPU 与 CUDA 打进同一个包、CUDA 组件全部随包、选档归 neuron 内部」—— 而这一刀真正的收获:**「**照旧清单装是错的**（cuDNN 与 cuFFT 不是依赖）**与**『有卡』不等于『这张卡装得下』」** —— 用户 2026-12-24 19:3x–19:4x 连拍两条（合包形态＝甲／自动选档归 neuron 内部）＋取证报告 `C:\Projects\iBLOC\.local\cuda-unified-package-forensics-20261224.md`，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

> 信封：epoch=2026-12-24 | authority=measured（PE 导入表实跑 ＋ 归档哈希实算 ＋ NVIDIA 官方 redistrib JSON 交叉核对）＋ static-only（本刀**未编译**，见 ③）| scope=project | source=用户拍板「CUDA 最好还是带在客户端里避免用户网络问题导致的无法下载」＋「自动选最优当然是 neuron 内部」 | 改动=neuron〔**改** `scripts/neuron-runtime-artifacts.json`（CUDA 集合改 CUDA 13 一代七件、去掉 cuDNN/cuFFT、kind 改 bundled、install_path 对齐 exe 同级、补 VC++ 说明条目）｜**新** `src/runtime_artifacts/tier_state.rs`（降级原因的可查询状态）｜**改** `src/runtime_artifacts/device.rs`（显存事实：total/free/测法）｜**改** `src/runtime_artifacts/plan.rs`（选档纳入**显存余量**判据）｜**改** `src/runtime_artifacts/ep.rs`（随包 CUDA 档 ＋ 按体量再算一次 ＋ 随包组件清单）｜**改** `src/runtime_artifacts/cache.rs`（随包＝exe 同级这条写进模块头）｜**改** `src/runtime_artifacts/mod.rs`｜**改** `src/server/handlers.rs` ＋ `src/server/mod.rs`（**新** 面 `/v1/runtime/ep-status`）｜**改** `src/llm/candle_runtime.rs`（eprintln! ⇒ tracing ＋ 降级状态）｜**改** `src/ocr/ort_session.rs`（按模型体量复核档位 ＋ ORT 腿降级记录）〕＋ shadow〔**改** `shadow-desktop/src-tauri/tauri.conf.json`（bundle.resources 加 CUDA 七件 ＋ 许可三件，裸文件名 ⇒ 落 exe 同级）｜**改** `shadow-desktop/src-tauri/installer-hooks.nsh`（装完写 GPU 说明：需自装 NVIDIA 驱动 ＋ 首次运行自检 ＋ VC++ 那一条）｜**新** `scripts/cuda-runtime-artifacts.json` ＋ **改** `scripts/fetch-bundled-models.mjs`（第三本账）〕＋ encephalon〔**新** `src/api/runtime_tier.rs`（`/api/encephalon/runtime/tier` 透传）｜**改** `src/api/mod.rs` ＋ `src/api/system_status.rs`〕—— 未新增第三方依赖｜未改任何既有面形状（**新**加两个面）｜**Rust 编译级读数未取**（见 ③）｜未推远端 | 读数=见 ②③ | status=active | supersedes=none

① **✅ 这一刀落了什么** —— 本条占 U+3D51（㵑）。
　❶ **运行物清单改对了**（`scripts/neuron-runtime-artifacts.json`）—— CUDA 集合＝**CUDA 13 一代七件**（onnxruntime.dll(CUDA-EP 版)／providers_cuda／providers_shared／providers_tensorrt／cudart64_13／cublas64_13／cublasLt64_13）⇒ ⇒ **cuDNN 与 cuFFT 移出集合**（实跑证明非依赖）⇒ ⇒ 全部 **kind=bundled**、**install_path 对齐 exe 同级**（裸文件名）⇒ ⇒ 另补一条 **VC++ 运行库说明条目**（kind=user-installed：Windows 自带，但缺了症状是「ORT EP 加载失败」）。
　❷ **prepare() 认「随包」CUDA 档** —— `resolve_existing` 的 bundled 分支对齐 `bundled_root()`（exe 同级）＋ 清单落位 ⇒ ⇒ **两条链都覆盖 exe 同级**（ORT 的 provider 命名约定 ＋ cudarc 的 Windows DLL 搜索顺序）⇒ ⇒ 不需要新增任何搜索路径机制。
　❸ **EP 选档纳入显存余量**（`plan.rs`）—— 原来**只看设备存在性** ⇒ ⇒ 现在按**测到的** free/total 判：余量 < 这一档要装下的字节 ⇒ ⇒ 不选 CUDA 档并写明原因；free=0 ⇒ ⇒ 不选；**探不到 ⇒ ⇒ 不排除**（探不到 ≠ 不够）。
　❹ **档位与降级原因有面了** —— neuron 新面 `/v1/runtime/ep-status`（currentEp／reasons／unavailable／降级原文／随包组件清单／显存事实）⇒ ⇒ 脑仓透传 `/api/encephalon/runtime/tier` ⇒ ⇒ 客户端只呈现（**不参与选档**）。
　❺ **降级原因从 eprintln! 升为 tracing ＋ 可查询状态**（`tier_state.rs`）—— candle 腿与 ORT 腿各记一处「从哪降到哪＋原因原文」⇒ ⇒ **一处写入，两处可读**（日志 ＋ 面）。

② **⚠ 实跑证据（这一刀最值钱的两格）** —— ❶ **PE 导入表实跑（cuda13 变体）**：`onnxruntime_providers_cuda.dll`（195,548,512 B）导入 **cublasLt64_13.dll／cublas64_13.dll／onnxruntime_providers_shared.dll／MSVCP140.dll／VCRUNTIME140.dll／VCRUNTIME140_1.dll／api-ms-win-crt-***／dxgi.dll／KERNEL32.dll** ⇒ ⇒ **没有 cuDNN、没有 cuFFT、没有 cudart**（cudart 是**链 A 的 cudarc** 要的 ⇒ ⇒ 仍必须随包）。
　❷ **归档哈希**：cudart 13.4.92 的归档 sha256 **与 NVIDIA 官方 `redistrib_13.4.2.json` 发布的值逐字一致**（621a70c4…fa249）⇒ ⇒ 独立第三方核对 ✔；⚠ **cuBLAS 13.4.1.3 的归档哈希未与上游交叉核对**（NVIDIA 发布的是 13.8.0.4 等版本，没有 13.4.x 那一版）⇒ ⇒ 那一件**只算自算**；⚠ ORT gpu_cuda13 归档哈希亦为自算（上游未附校验文件）。

③ **⚠ 读数与权威等级** —— ❶ **静态级✔**：清单 JSON 解析通过（集合成员七件全部有对应条目；win 侧无 cuDNN/cuFFT 残留）；改动过的 11 个 Rust 文件 **rustfmt --edition 2024 解析零错误**（只当语法级读数，**不是类型级**）。❷ **编译级／单测级未测到**：本刀**硬约束不开编译**（编译窗被桌面出包链占着）⇒ ⇒ `cargo test --offline --locked --lib` **没跑** ⇒ ⇒ 新加的两条 plan 单测与 tier_state 单测**都没跑过**。❸ **真机级未测到**（欠出包；且这一格只有海马体那条链真跑起来后才有真值）。

④ **⚠ 仍然欠着的** —— ❶ **编译级**（补测条件：`rustc/cargo` ＝ 0 且空闲内存 ≥ 2048 MB 且 C 盘 ≥ 100 GiB ⇒ ⇒ 串行、前台、`-j 1`）。❷ **出包级**：本刀**没有编出一个包** ⇒ ⇒ CUDA 那一族（落盘 **725,304,448 B ≈ 691.6 MiB**；压缩后约 **542,147,418 B ≈ 517.1 MiB**，按 zip 实测压缩字节近似 NSIS LZMA）**还不在任何包里** ⇒ ⇒ 下一版出包前必须先跑 `node scripts/fetch-bundled-models.mjs`（不带 --check）把那十件拉齐（**约 700 MiB 落盘**）⇒ ⇒ 桌面出包链会因此变慢一轮。❸ **真机四格**（EP 初始化成功／tok-s／显存占用／驱动矩阵）。❹ **客户端显示那一格未做**（任务里它是「可选」：把档位与降级原因显示在现有系统状态面 ⇒ ⇒ 本刀**只做到脑仓透出面**，**前端那一层未接**）。❺ **许可文案未写**（按任务口径只留占位 ＋ 注明「需法务确认」；cuBLAS/cudart 随包触发 NVIDIA SDK SLA §1.1.2 六条）。❻ **Linux 侧仍未统一**（本清单的 CUDA 成员全是 win-x64 ⇒ `ep_sets_for` 会把这一档在 Linux 上滤掉 ⇒ ⇒ Linux 的 CUDA 13 一代构件清单与代数统一**未实测**）。❼ **「换档必须重启进程」这条硬语义仍在**（ort 的 dylib 是进程级 OnceLock）⇒ ⇒ 本刀的「按体量再算一次」只改**档位**（不挂 CUDA EP），**不改 ORT_DYLIB_PATH**。

⑤ **⚠ 台账** —— 本条占 **U+3D51（㵑）**；⚠️ **取号纪律**：官方 `shadow/scripts/check-ledger-codepoint-take.mjs --next`（桌面端 space 水位 U+3D4E）给出候选窗八枚 ⇒ ⇒ 逐枚 `--verify`：U+3D58／U+3D57／U+3D55／U+3D54／U+3D53／U+3D52／U+3D50 **双非零（已占）**、**U+3D51 字形 0 ／ 码位串 0 ⇒ CLEAN（真空闲）** ⇒ ⇒ 取它；同一遍的**负控**＝U+3DE9（㷩）⇒ 字形命中 20 ／ 码位串命中 40 ⇒ ⇒ 扫描器**不是恒零的假读数** ✔；⚠️ **一刀一号、跨仓同号** —— 桌面端与脑仓那两本**本刀不另占号**（本条把三仓这一刀一并记全）。

Updated 2026-12-21 (**「记忆库那一列的实际维度」—— 而这一刀真正的收获:**「**『客户端不许自己猜』只有一种落地方式：让知道真相的那一侧把那一格端出来**」** —— 承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

> 信封：epoch=2026-12-21 | authority=measured | scope=project | source=事项「记忆与向量检索」＋ 父仓同刀那一条 | 改动=neuron〔**新** `src/server/storage_defaults.rs`（记忆库那一列的实际维度）｜改 `src/server/mod.rs`（**新** 路由 `/v1/preview/storage-defaults`）〕—— 未新增第三方依赖｜未改任何既有面形状｜**Rust 编译级读数未取**（见 ③）｜未改本仓 main 的任何文件（主检出的在飞改动是别的会话的） | 读数=见 ③ | status=active | supersedes=none

① **✅ 这一刀落了什么** —— 本条占 U+3D40（㵀）。
　❶ **新面 `/v1/preview/storage-defaults`** —— 报出**记忆库那一列的实际维度**（memoryEmbeddingDim ＋ 是哪一枚模型 ＋ 全部候选）⇒ ⇒ 客户端**不许自己猜** 384。
　❷ **真值来自注册表** —— 只有**真的注册在这台机器上**的向量化模型才会写进记忆库 ⇒ ⇒ 那一列的宽度就是它输出的宽度 ⇒ ⇒ 目录里没有声明的维数**留空**（= 没说），不许拿标称值顶上。
　❸ **读不到就说读不到** —— 一枚都没注册 ⇒ ⇒ 回 null ＋ 一句 reason（不是 0，也不是猜的 384）。

② **⚠ 真撞** —— 「**读不到 ≠ 没有**」：这台机器零模型时那一列根本没有真值 ⇒ ⇒ 报 null ＋ reason 才是不说谎；报 384 就是把标称值冒充读数（那一族老规矩）。

③ **⚠ 读数与权威等级** —— ❶ **判据级✔**（父仓跨仓闸）：改后绿 **4/4**｜改前红 **4/4**｜变异 **5/5**。❷ **编译级／单测级未测到**：本机空闲内存 **1129 MB < 2048 MB** 且有 cargo/rustc 在跑 ⇒ ⇒ 按纪律**本轮不开编译** ⇒ ⇒ 这一面**还没编过**。❸ **真机级未测到**（欠出包；且这一格只有海马体那条链真跑起来后才有真值，否则报出来的仍是标称值）。

④ **⚠ 仍然欠着的** —— ❶ 编译级（补编译条件：空闲内存 ≥ 2048 MB 且 cargo/rustc ＝ 0 且 C 盘 ≥ 100 GiB〔本机 778.2 GiB 已满足〕）。❷ 真机级四格（欠出包）。❸ 未合 main、未推远端 ⇒ ⇒ 建议合线顺序：**neuron 独立**（与前两仓无依赖）。

⑤ **⚠ 圈码：本条占 U+3D40（㵀）** —— 官方口径（父仓 scripts/check-ledger-codepoint-take.mjs --verify，家族根 C:\Projects\iBLOC，Depth 7，**191** 本 AGENTS.md ＋ 父仓三面）⇒ ⇒ 落笔前 **字形 0 ／ 码位串 0 ⇒ CLEAN**｜负控 U+3D3F（㴿）**18 ／ 18** ✔｜⚠️ **一刀一号、跨仓同号** —— 与父仓／海马体／synapse 同一枚号。

# neuron (神经元) — AGENTS guide

⑥ **⚠ 台账补节（这一刀已合线并推远端，2026-12-22 凌晨）** —— 承本条（U+3D40），**不另起号**。
　❶ **合线**：`main` ← `feat/embedding-endpoint-runtime-20261221`，`--no-ff` 合并提交 **efc97c4**（双亲 `918acbf` ＋ `ffe521f`）⇒ ⇒ **零冲突**（本仓合线前的 main 尖端就是该分支的基点）⇒ ⇒ 台账条随支带过，本仓在飞面一字未碰。
　❷ **圈码纪律**：与父仓同一枚（U+3D40）⇒ ⇒ 落笔前双查命中源逐条查清全是本刀自己那四本 ⇒ ⇒ **不改号**。
　❸ **闸读数**：跨四仓判据闸 **4/4 绿（EXIT=0）**｜自检 **5/5（EXIT=0）**｜改前那一面 **4/4 红（EXIT=1）**；台账三闸相对基线零新增红；端脑残留闸（干净导出树）**7/7、EXIT=0**、自检 **48/48、EXIT=0**。
　❹ **推送**：直连一次性代理覆盖、一次一仓、只推默认分支那一条远端引用 ⇒ ⇒ 零 force、两个 gitconfig 逐字未改；三处 sha 对齐＝ **efc97c4**；推前旧 sha `918acbf` 的祖先判定 **EXIT=0**。
　❺ **编译级／单测级：未测到** —— 同父仓那一段（内存门槛 ＋ 另一把刀在编）⇒ ⇒ 这一面（`/v1/preview/storage-defaults`）**还没编过**；补测条件＝ `cargo/rustc` ＝ 0 且空闲内存 ≥ 2048 MB 且 C 盘 ≥ 100 GiB ⇒ ⇒ 串行、前台、`-j 1`。
　❻ **仍然欠着的**：真机级四格（欠下一次 Windows 整包出包；且这一格只有海马体那条链真跑起来后才有真值）。
Updated 2026-12-21 (**「neuron 目录面的向量维数缺口」那一刀：把 BERT 族四枚里**真机实测过**的三枚的输出维数补进目录面，第四枚保持「没说」** —— 而这一刀真正的收获：**「空＝没说」是一格**判据**，不是「待填的空」**与**「维数只能来自实测：标称值不是读数」** —— 承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

> 信封：epoch=2026-12-21 | authority=measured | scope=project | source=用户事项「neuron 模型目录与下载」＋ 主对话口径「目录面的向量维数缺口只补真机实测值，未实测的保持没说」 | 改动=neuron〔**改** `src/models/supported.rs`（`model_embedding_dimensions()` 三枚实测值 ＋ 每枚带实测出处 ＋ `gte-base` 明确留空）＋ **新增** `scripts/check-embedding-dims-declared.mjs`（六条判据 ＋ 7 条自检）＋ `AGENTS.md`（本条）〕—— 未新增第三方依赖｜未改任何面形状（`dimensions` 只是多了三个值）｜**Rust 编译级读数未取**（见 ②❹）｜未改本仓 master 的任何文件（主检出的在飞改动是别的会话的） | 读数=见 ② | status=active | supersedes=none

① **✅ 这一刀落了什么** —— ❶ **只补实测值** —— `src/models/supported.rs` 的 `model_embedding_dimensions()` 加上三枚：`all-minilm-l6-v2`＝**384**／`bge-base-en-v1.5`＝**768**／`e5-base-v2`＝**768**（**读回的真机向量长度**，不是标称值）｜❷ **`gte-base` 继续留空** —— 那一枚**至今未实测**（实测那刻本机空闲内存 797 MB ＜ 闸的 1500 MB ⇒ 被跳过）⇒ ⇒ 目录面那一格**继续是「没说」** ⇒ ⇒ **不许拿标称值顶上**（新闸 D2 钉住）｜❸ **每枚实测值都带出处** —— 注释逐字写明**实测日期** ＋ **实测端点**（`POST /v1/embeddings`）＋ **HTTP 状态** ＋ **耗时** ⇒ ⇒ 防「塞一个没有来源的数字」（新闸 D3 钉住）｜❹ **函数头注释同步改写** —— 旧句逐字写着「BERT 族…这一格**留空**（= 没说），不许拍」⇒ ⇒ 补了三枚之后那句话**已不成立** ⇒ ⇒ 改写成「三枚已实测补上、第四枚仍未实测继续留空」⇒ ⇒ **注释不许说假话**｜❺ **新闸** `scripts/check-embedding-dims-declared.mjs` —— **六条判据**：实测过的必须写着（D1）／没测过的必须留空（D2）／每个实测值必须带出处（D3）／既有两枚不许消失（D4）／返回类型必须仍是 `Option<u32>`（D5：空＝没说 ≠ 0 维）／声明必须真的上线（D6：目录面两处真的调它）＋ **7 条自检**（正控 ＋ 6 条变异探针）。

② **⚠️ 读数（分档，不许用低档冒充高档）** —— ❶ **真机实测（2026-12-21，脑面 `http://127.0.0.1:8123`）** —— `all-minilm-l6-v2` ⇒ HTTP **200** ／ **539 ms** ／ 读回向量长度 **384**｜`bge-base-en-v1.5` ⇒ HTTP **200** ／ **1906 ms** ／ **768**｜`e5-base-v2` ⇒ HTTP **200** ／ **1072 ms** ／ **768**｜`gte-base` ⇒ **SKIPPED**（freeMem 797 MB ＜ 1500 MB）＝**未实测**（脚本自带内存闸：逐枚之前实读空闲物理内存）｜❷ **判据级** —— `node scripts/check-embedding-dims-declared.mjs` ⇒ 「✅ 向量维数声明全绿」EXIT=**0**｜`--selftest` ⇒ **7/7 全按预期判色** EXIT=**0**（正控 ＋ 6 条变异探针）｜❸ **既有闸未回归** —— `node scripts/check-model-catalog-contract.mjs` ⇒ 「模型目录契约闸：绿」EXIT=**0**｜❹ **⚠️ Rust 编译级读数未取** —— 本刀只到**源码级 ＋ 判据级** ⇒ ⇒ 本机此刻被并发的**出包编译**占着（`rustc/cargo`＝6）⇒ ⇒ 按守候闸（`rustc/cargo`＝0 **且** 空闲内存 ≥ 2048 MB **且** C 盘 ≥ 100 GiB）**不开编** ⇒ ⇒ `cargo test --offline --locked --lib` **本刀没跑** ⇒ ⇒ 那一格**欠着**，不许拿判据级冒充编译级。

③ **⚠️ 仍然欠着的** —— ❶ **这批值要下一个包才带上** —— 正在编的那个 Windows 包钉的是 `C:\Projects\iBLOC\.local\deps-nsis-20261219` 的 neuron 快照（`d876fbe8`）⇒ ⇒ **那份快照里的 BERT 族仍是空** ⇒ ⇒ 下一个包（先刷新 deps 快照再出包）才带上这三个值｜❷ **`dimensions` 这个键本身也是新的** —— 此刻在跑的那台脑（`8123`）的 `GET /v1/models/available` **连 `dimensions` 键都没有** ⇒ ⇒ 那一代脑的 neuron 里**没有这一键**（`d0c425c`＝2026-12-17 21:24 把这个键加进目录面的那一笔）⇒ ⇒ 「改前」那一读里这个字段**整个不存在**｜❸ **客户端目前不读这个字段** —— 桌面端 `shadow-desktop/src` 与移动端 `shadow-mobile/lib` 对 `dimensions` **零命中** ⇒ ⇒ 补声明**不改变两端现有行为**（改动面纯在 neuron 目录面）｜❹ **`gte-base` 那一格** —— 仍欠一次实测（要空闲内存 ≥ 1500 MB 的那一档）⇒ ⇒ 补上之后才解｜❺ **`cargo test --offline --locked --lib`** —— 本刀没跑（见 ②❹）｜❻ **「记忆／向量检索能不能跑」仍是另一刀** —— 真因在海马体侧（`EMBEDDING_API_BASE` 每次用时取当前脑面地址 ＋ 向量列按实际维度建 ＋ 脑面暴露记忆库向量维度）⇒ ⇒ 归海马体仓 ＋ 桌面端 Rust，本刀**只查死并写明归属**，未越界改。

⚠️ **台账**：本条占 **U+3D2F（㴯）**；⚠️ **取号纪律**：家族水位（父仓 U+3D27）之上的候选窗 **8 枚逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数；扫面＝家族根 `C:\Projects\iBLOC` 的 **231 本** AGENTS.md，另有官方 `--verify` 的 124 本 ＋ 本仓三面）⇒ ⇒ 取**最高**的一枚双零 ＝ **U+3D2F**；⚠️ 落笔前 `--verify`（官方 `shadow/scripts/check-ledger-codepoint-take.mjs`，家族根 Depth 7）⇒ ⇒ 字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN（真空闲）**；同一遍的**负控**＝家族水位那一枚 ⇒ ⇒ 字形/串命中**非零** ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）｜⚠️ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）。

**补节（承 U+3D2F）—— 把这一刀送进默认分支（合线 ＋ 推送 ＋ 三处 sha 读回）** —— 本节**只追加**，不改写上面任何一字。

> 信封：epoch=2026-12-21 | authority=measured | scope=repo | source=本条 U+3D2F 的落笔后收尾（合线 ＋ 推送 ＋ 三处 sha 读回） | 读数=见下 | status=active | supersedes=none

❶ **合线（在隔离工作树里做，主检出一个字节不许碰）** —— 工作树 `C:\Projects\iBLOC\neuron\.worktrees\feat-embed-dims-20261221`（分支 `feat/embed-dims-declared-20261221`，基点＝**合线前的远端 `origin/main`＝`84892b2`**）｜**特性提交 `99c937c`**（3 文件 ／ 212 增 1 删：`src/models/supported.rs` ＋ `scripts/check-embedding-dims-declared.mjs` ＋ `AGENTS.md`）｜`git merge-tree --write-tree` 预演 **EXIT=0**（零冲突，结果树 `2a8d0ca`）｜`git merge --no-ff` ⇒ ⇒ **合并提交 `0f276329814b337ab2cd17bdc157a6cb6faa3220`**（双亲 **`84892b2`** ＋ **`99c937c`**）｜冲突标记 **0** 处｜**未改任何版本号｜未增删任何端点｜未改任何面形状**（`dimensions` 那一格只是多了三个值）｜**未新增第三方依赖**。

❷ **主检出的在飞面：一件未碰** —— 合线与推送**都在隔离工作树里做** ⇒ ⇒ neuron 主检出的 `git status --porcelain` 仍 **14 项**（12 已修改 ＋ 2 未跟踪）｜⚠️ **主检出的本地 `main` 指针刻意没动** ⇒ ⇒ 那 14 项在飞面绑在它上面 ⇒ ⇒ 移动指针会让 `git status` 的语义翻转 ⇒ ⇒ **在飞面读数不被污染**。

❸ **闸读数** —— ❶ **neuron 新闸** `scripts/check-embedding-dims-declared.mjs` ⇒ ⇒ 「✅ 向量维数声明全绿」EXIT=**0**｜`--selftest` ⇒ ⇒ **7/7 全按预期判色** EXIT=**0**（正控 ＋ 6 条变异探针）｜❷ **neuron 既有闸** `scripts/check-model-catalog-contract.mjs` ⇒ ⇒ 「模型目录契约闸：绿」EXIT=**0**（本刀改的是声明**取值**，面**形状**一字未动 ⇒ ⇒ 无回归）｜❸ **取号闸（落笔后那一遍）** —— 官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3D2F` ⇒ ⇒ 字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN**；⚠️ **那一遍的扫面不含 neuron 的工作树**（官方扫面＝家族根 `C:\Projects\iBLOC\shadow\.worktrees` Depth 7，共 124 本）⇒ ⇒ **另跑一遍覆盖全家族**（`C:\Projects\iBLOC` 递归 **231 本** AGENTS.md，合并后逐字计数）⇒ ⇒ **命中文件数＝1**（只有本条自己：字形 **1** ／ 码位串 **2**）⇒ ⇒ **零撞号**；同一遍的**负控**＝家族水位那一枚 ⇒ ⇒ 字形/串命中**非零** ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔。

❹ **推送与三处 sha 读回** —— 走一次性 `-c http.https://github.com.proxy=` 直连（**两个 gitconfig 一个字未改**）｜**只推默认分支那一条远端引用**（`0f27632:main`；不建 PR／不发 Pages／不删分支／不动别的远端引用）｜远端回执 **`84892b2..0f27632  0f27632 -> main`**（快进，非 force）｜**三处 sha 逐字一致**：隔离工作树 HEAD ＝ `refs/remotes/origin/main` ＝ `git ls-remote origin main` ＝ **`0f276329814b337ab2cd17bdc157a6cb6faa3220`** ✔｜**祖先判定** `merge-base --is-ancestor 0f27632 refs/remotes/origin/main` ⇒ ⇒ **EXIT=0**。

❺ **本刀的诚实边界** —— ❶ **Rust 编译级读数未取** —— `cargo test --offline --locked --lib` **本刀没跑** ⇒ ⇒ 守闸（`rustc/cargo`＝0 **且** 空闲内存 ≥ 2048 MB **且** C 盘 ≥ 100 GiB）**不放行** ⇒ ⇒ 不抢并发的出包编译 ⇒ ⇒ 那一格**欠着**｜❷ **`gte-base` 仍未实测** ⇒ ⇒ 目录面那一格**继续是「没说」**｜❸ **这批值要下一个包才带上**（在编的包钉的是 `deps-nsis-20261219` 快照 `d876fbe8`，其 BERT 族**仍是空**）｜❹ **客户端目前不读 `dimensions`** ⇒ ⇒ 两端现有行为**零变化**。

**续节（承 U+3D2F）—— 可得面也补上向量维数（客户端读的那张面）** —— 本节**只追加**，不改写上面任何一字。

> 信封：epoch=2026-12-21 | authority=measured | scope=repo | source=本条 U+3D2F 的第二刀（装机级读数暴露出来的真缺口） | 读数=见下 | status=active | supersedes=none

❶ **这一刀补的是哪个缺口** —— 上一刀把维数**声明**补进了 `src/models/supported.rs`，但**声明要吐到面上**客户端才读得到 ⇒ ⇒ 复读装机级读数时发现：**客户端读的那张面**（`GET /v1/models/available` → `src/models/contract.rs` 的 `available_surface()`）**连 `dimensions` 键都没有**（支持面有、可得面没有）⇒ ⇒ 客户端要拿向量维数**只能猜**（默认 384）⇒ ⇒ 这一刀把 `dimensions` 补进**可得面**。

❷ **落了什么（4 个文件）** —— ❶ `src/models/contract.rs`：`available_surface()` 的**两处**构造各补 `"dimensions": super::supported::model_embedding_dimensions(...)`（下载清单那一支 ＋「盘上有但不在下载清单里」那一支）⇒ ⇒ **两支都带**；❷ **两版契约文档**（`docs/reference/model-catalog-contract.md` ＋ `docs/zh/reference/model-catalog-contract.md`）：可得面字段表**各加一行** `dimensions`（英文版 JSON 示例同步加 `"dimensions": null`）；❸ `scripts/check-embedding-dims-declared.mjs`：判据 **D6 收紧**为「**两张面都要有**」（整文件调用点 ≥4 ／ 可得面 ≥2 ／ `"dimensions": Value::Null` 恰 1）＋ 新增**变异探针 ❼**（可得面不再带 dimensions ⇒ ⇒ 红）。

❸ **闸读数（改前 ／ 改后逐项）** —— ❶ **既有闸** `scripts/check-model-catalog-contract.mjs` ⇒ ⇒ **改前 EXIT=1**（红 **2** 条 ＝ 两版文档的 available 面字段表缺 `dimensions` ⇒ ⇒ **代码已加而文档没写**，闸正确地红了）→ **改后 EXIT=0**（绿）｜`--selftest` ⇒ ⇒ **38/38 全按预期判色** EXIT=0（**既有闸一个字没改弱** —— 红的是文档缺口，不是把闸放宽）｜❷ **本条新闸** `scripts/check-embedding-dims-declared.mjs` ⇒ ⇒ EXIT=0｜`--selftest` ⇒ ⇒ **8/8**（正控 ＋ **7** 条变异探针，含新增的 ❼）EXIT=0。

❹ **合线与推送** —— 工作树 `C:\Projects\iBLOC\neuron\.worktrees\feat-embed-dims-20261221`（分支 `feat/embed-dims-available-20261221`，基点＝取基点那刻的远端 `origin/main`＝**`d3decc9`**）｜**特性提交 `b491151`**（4 文件 ／ 30 增 2 删）｜`git merge-tree --write-tree` 预演 **EXIT=0**（零冲突，结果树 `b915d3b`）｜**--no-ff** ⇒ ⇒ **合并提交 `2a3d1658c11c5031355443eb92141fd17df3cdda`**（双亲 **`d3decc9`** ＋ **`b491151`**）｜冲突标记 **0** 处｜**未改任何版本号｜未增删任何端点｜未新增第三方依赖**｜**未改任何面形状**（`dimensions` 那一列本来就存在于支持面 ⇒ ⇒ 可得面只是**多带**同一列）｜推送走一次性 `-c http.https://github.com.proxy=` 直连（**两个 gitconfig 一个字未改**）｜远端回执 **`d3decc9..2a3d165  2a3d165 -> main`**（快进，非 force）｜**三处 sha 逐字一致**：隔离工作树 HEAD ＝ `refs/remotes/origin/main` ＝ `git ls-remote origin main` ＝ **`2a3d1658c11c5031355443eb92141fd17df3cdda`** ✔。

❺ **本刀的诚实边界（哪些格子还欠着）** —— ❶ **Rust 编译级读数仍未取** —— `cargo test --offline --locked --lib` 本刀**没跑**（守闸：`rustc/cargo`＝0 **且** 空闲内存 ≥ 2048 MB **且** C 盘 ≥ 100 GiB ⇒ ⇒ 此刻并发会话的出包编译在跑 ⇒ ⇒ **不开编**）⇒ ⇒ 本刀仍只到**源码级 ＋ 判据级**｜❷ **`gte-base` 仍未实测** ⇒ ⇒ 那一格**继续是「没说」**（`null`）｜❸ **客户端此刻还不读这一列** —— 两端客户端对 `dimensions` 仍是**零命中** ⇒ ⇒ 这一刀只让**面**带上它 ⇒ ⇒「客户端据此建向量列」仍是**另一刀**（桌面端 Rust ＋ 海马体侧）｜❹ **这批值要下一个包才带上**（在编的包钉的 neuron 快照里，`dimensions` 这一列还不存在）｜❺ **本续节不另占码位**（承 **U+3D2F**，一刀一号）｜⚠️ **正文不写别的裸号**（写出来＝占号 ⇒ ⇒ 桌面端那一本另占一枚，见该本台账）。


Updated 2026-12-20 (**「多引擎 benchmark 推荐」那一刀的**收尾**：取证文档的裸行号全换成符号锚点 ＋ 两仓合线推远端 ＋ 三处 sha 读回** —— 而这一刀真正的收获：**「一个漂了的行号比没有引用更坏」**与**「一次失败先判通道再判内容」** —— 用户授权（「合线 ＋ 推远端 ＋ 三处 sha 读回，并把取证文档里会漂移的行号改成符号锚点」）＋承「neuron 模型 benchmark 与最优引擎推荐」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（收尾这一刀，只追加不改写）**：**改** `docs/architecture/2026-12-20-neuron-multiencine-benchmark-forensics.md`（全文 **60+ 处裸行号** → 「路径 ＋ 符号/内容锚点」）＋ `docs/reference|zh/reference/benchmark-multi-engine-spec.md`（两版各 4 处同改）⇒ ⇒ **四份文档复查零裸行号**；**合线**：neuron `main` 合并提交 **`c01ef99a61b813ff313cf2e015511eb43cd07f1b`**（双亲 `d876fbe8` ＋ `11490dc`，`--no-ff`，**零冲突**；`git merge-tree` 预演 EXIT=0）｜shadow `master` 合并提交 **`0c34f6ec4bfcb26b938bee6e5ab55b23266e27d2`**（双亲 `8e83576e` ＋ `874641c6`，`ort` 零冲突 ⇒ ⇒ 是在**专用合线工作树** `.worktrees/merge-bench-20261220` 里做的）⇒ ⇒ **只推默认分支那一条远端引用**（不建 PR、不发 Pages、不删分支、不动别的远端引用；**两个 gitconfig 一个字未改** ⇒ ⇒ 走一次性 `-c http.https://github.com/proxy=` 直连，常驻代理 127.0.0.1:7897 已死）。**未新增第三方依赖**｜**权重不在仓内**｜**两仓 `AGENTS.md` 只追加不改写**（shadow 那本在别的会话的在飞面 ⇒ ⇒ 本条只在 neuron 仓落，把 shadow 侧这一刀一并记全）。

**三条承重不变量**：❶ **合线不许盖住在飞面**（neuron 主检出 12 已修改 ＋ 2 未跟踪、shadow 主检出 21 项 ⇒ ⇒ 合线**前**逐件取 SHA-256、合线**后**再取逐件比）｜❷ **远端只推默认分支那一条引用**｜❸ **台账只追加不改写**。

**读数（合线级 ＋ 推送级 ＋ 闸级）**：❶ **在飞面逐件核对** —— neuron 主检出 12 个已修改文件 **12/12 逐件 SHA-256 一致**（同=12／异=0）＋ `git status --porcelain` 仍 **14 项**（12 已修改 ＋ 2 未跟踪：`.scratch/`、`docs/architecture/2026-12-18-tensa-vs-neuron-comparison.md`）⇒ ⇒ **主检出的在飞面一件未碰**；shadow 主检出 21 项一件未动｜❷ **三处 sha 读回** —— neuron 本地 `main` ＝ `refs/remotes/origin/main` ＝ `ls-remote origin main` ＝ **`c01ef99a61b813ff313cf2e015511eb43cd07f1b`**（三处逐字一致；**这是合线那一笔的 sha，台账这一笔叠在它上面**）｜shadow 本地 `master` ＝ `origin/master` ＝ `ls-remote origin master` ＝ **`1fbc88ad9d797fb7fc64954c1591bef5d58981bb`**（读数取于那一刻；随后 shadow 侧又前进到 `0d9bbd3c1e694450c4ba0e3deac21f8de3ee033a`）⇒ ⇒ **承重的判据是「祖先关系」而不是「某个 sha 停在那儿」**（sha 会随别的会话推上去而前移 ⇒ ⇒ 钉 sha 就会漂）⇒ ⇒ 我的合并提交 `0c34f6ec` 是 `origin/master` 的**祖先**（`merge-base --is-ancestor` EXIT=0）⇒ ⇒ 确已进远端默认分支｜❸ **5 条推荐进远端树** —— `git show origin/main:docs/benchmarks/data/recommendations/recommendations.json` ⇒ **5 条**（android 3 ＋ windows 2：`android:mobile-android:minicpm5-2b`／`android:mobile-android:qwen2.5-0.5b`／`android:mobile-android:qwen2.5-1.5b`／`windows:desktop-cpu:qwen2.5-0.5b`／`windows:desktop-gpu:microsoft/Mage-VL`）＋ 人读那份 `recommendations.md` 也在树里｜❹ **闸复跑（合线树上）** —— neuron `scripts/check-engine-recommendation-contract.mjs` ⇒ 「✅ 推荐面契约闸全绿」EXIT=0｜`--selftest` ⇒ **13/13** 全绿｜shadow `scripts/gen-neuron-recommendation.mjs --check` ⇒ 「✅ 推荐 artifact 与统一表一致（5 条，自检通过）」。

**★ 本刀自己踩的坑（三格）**：⓿ **「一个漂了的行号比没有引用更坏」** —— 取证文档 60+ 处裸行号 ⇒ ⇒ **两处当场坐实漂了**：`supported.rs` 那个位置实读是 `pub const fn info(self) -> SupportedModelInfo`（**不是**「每个 id 只挂一条 engine_impl」）｜`catalog.rs` 那个位置实读是 `CANDLE_HOSTED_MODEL_FAMILIES`，而那**三条** `engine_impl == "cloud"` 的条目在**别处** ⇒ ⇒ 改法：全部换成「路径 ＋ 符号/内容锚点」（可 grep）＋ 补上「那一族没有本地权重 ⇒ 类型面归 `cloud_only`」这条事实 ⇒ ⇒ **纪律**：**证据引用钉符号，不钉行号**；❶ **「一次失败先判通道再判内容」** —— shadow 推送前 **6 次**全挂在 `Failed to connect to github.com:443`／`Connection was reset` ⇒ ⇒ 是**通道**不是内容 ⇒ ⇒ 退避重试 ＋ 一次性清代理 ⇒ ⇒ **第 7 次**才成（neuron 侧第 1 次就成）⇒ ⇒ 同一个「失败」在两个仓上是两种病，不许一锅端；❷ **「合线的工作树要挑对」** —— shadow 主检出的 `AGENTS.md` 正在别的会话的在飞面（与新 master 差 257 行）⇒ ⇒ 在主检出上快进会**覆盖他们** ⇒ ⇒ 改在专用合线工作树里合（`--no-ff`）⇒ ⇒ 主检出一件未碰。

**⚠️ 本刀的诚实边界**：❶ **Windows 空闲机长跑仍欠**（本刀不自行启动；桌面 CPU 那两格是**争用下**的读数 ⇒ ⇒ **不是**干净机上的产品读数）｜❷ **Windows 两档的权重复核仍是「判不了」**（产出那两轮没记权重件身份 ⇒ ⇒ 面上报 `weight_unknown` ⇒ ⇒ **不假绿、但也不等于「已核对」** ⇒ ⇒ 驱动已修好，填上要**重测那两格**）｜❸ **那 252 格状态变化尚未逐条复核**（矩阵重生成后 554 格）｜❹ **文档站构建未验证**（VitePress 本地构建没跑）｜❺ **客户端迁移未派**（只把契约与面写好；「客户端零自派生」那一条还要客户端侧真读数）｜❻ **shadow 仓的台账没写**（它的 `AGENTS.md` 在别的会话的在飞面 ⇒ ⇒ 本条在 neuron 仓把 shadow 侧这一刀一并记全）｜❼ **release 档的测试目标没跑**（读数取自 debug 档）｜❽ **release 构建代价**：llama.cpp 的 C++ 侧要重编（11:38→12:33）⇒ ⇒ 一小时上限会杀掉它 ⇒ ⇒ 用 2 小时上限续跑（Rust 侧续跑 14 分 07 秒编成）。

**★ 复核轮补记（2026-12-20 下午 —— 主对话实测两处对不上 ⇒ ⇒ 查清了，**并把闸本身修了**）**：❶ **「shadow 的 `--check` 是红的」＝ 闸的**假红**，不是数据对不上** —— 复现：在 shadow 主检出根目录**不带参数**跑 `node scripts/gen-neuron-recommendation.mjs --check` ⇒ 「❌ 推荐 artifact 与统一表对不上 ⇒ ⇒ 重新生成」EXIT=1；但**同一份 master 数据**补上 `--neuron`＋`--snapshots` ⇒ ⇒ 「✅ 一致（5 条）」EXIT=**0** ⇒ ⇒ 证法：`git diff 0c34f6ec master -- benchmark/suites/neuron-unified-table.json benchmark/suites/neuron-engine-recommendation.json` ⇒ **空** ⇒ ⇒ **统一表没被别的会话动过**（shadow master 那一笔仍是 0c34f6ec 的后代）⇒ ⇒ **表与 artifact 是一致的**；⇒ ⇒ 真因＝`--check` 的逐字比里**含版本戳**（`version_stamp`／`neuron_commit`／`engines`），而版本戳**依赖 `--neuron`／`--snapshots` 才能当场取到** ⇒ ⇒ 缺输入时**逐字比一定不成立** ⇒ ⇒ 那**不是**「对不上」，是「**判不了**」⇒ ⇒ 而原判据给的建议还是「重新生成」⇒ ⇒ **照着做会把已记好的版本戳洗成空**（那是真数据损坏路径，不是红字那么简单）｜❷ **第二处假红路径**：运行时模型表（`neuron-android-runtime-models.json`）读不到 ⇒ ⇒ 量化后缀认不出 ⇒ ⇒ **模型族算错** ⇒ ⇒ id 全变 ⇒ ⇒ 同样被喊成「对不上」｜**修法（shadow 侧 `scripts/gen-neuron-recommendation.mjs`，分支 `fix/bench-check-false-red-20261220` → 合线提交 `565e60f4`）**：❶ `--neuron`／`--snapshots` **默认从上层找兄弟仓 `neuron`**（找到带 `Cargo.toml` 的那层为止）⇒ ⇒ **不带参数跑 `--check` 也能拿到真判**；❷ `--check` 分**三种结局**：✅ 一致（0）／❌ **数据面**不同（1，列出不一致的 id）／⚠️ **判不了**（2，版本戳那一面取不到 ⇒ ⇒ 明说「**不要**按重新生成处理」）；❸ 写模式取不到版本戳 ⇒ ⇒ **拒绝写**（除非显式 `--allow-stamp-less`）⇒ ⇒ 免得把版本戳洗成空；❹ 运行时模型表读不到 ⇒ ⇒ **判不了**（2）｜**判据读数（合线后的 master 树上）**：`node scripts/gen-neuron-recommendation.mjs --check`（**主检出根目录、不带参数**）⇒ 「✅ shadow 仓内副本：与统一表逐字一致（5 条）」＋「✅ neuron 仓快照：与统一表逐字一致（5 条）」EXIT=**0**｜neuron 契约闸 ⇒ 「✅ 推荐面契约闸全绿」EXIT=0｜`--selftest` ⇒ **13/13** EXIT=0｜**变异读数**：统一表被改过 ⇒ ⇒ **❌ 真红**并列出 5 个不一致的 id（EXIT=1）｜版本戳取不到 ⇒ ⇒ **⚠️ 判不了**（EXIT=2）｜运行时模型表缺失 ⇒ ⇒ **判不了**（EXIT=2）｜写模式缺戳 ⇒ ⇒ **拒绝写且不落文件**（EXIT=2）｜写模式参数齐全 ⇒ ⇒ 写出的那份与仓内那份**逐字一致**（只差 `generated_at`）｜⚠️ **本段属同一刀 ⇒ ⇒ 不另占码位**（仍是 U+3CF9）｜⚠️ **过程中我自己踩了一个坑**：变异脚本把工作树里的统一表**原地改写了** ⇒ ⇒ 已用 `git checkout --` **在自己的工作树里**复原（该文件与 `origin/master` 逐字节一致、diff 为空）⇒ ⇒ **主检出的在飞面一件未动**（shadow 23 项、neuron 14 项）。

⚠️ **台账**：本条占 **U+3CF9（㳹）**；⚠️ **取号纪律**：家族水位（父仓 U+3CF1）之上的候选窗 **8 枚逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ U+3CF2（**已占**）／U+3CF3（0／0 ✔）／U+3CF4（0／0 ✔）／U+3CF5（0／0 ✔）／U+3CF6（**已占**）／U+3CF7（0／0 ✔）／U+3CF8（0／0 ✔）／U+3CF9（0／0 ✔）⇒ ⇒ 取**最高**的一枚双零 ＝ **U+3CF9**；⚠️ 落笔前 `--verify`（官方 `shadow/scripts/check-ledger-codepoint-take.mjs`，家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ 字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN（真空闲）**；同一遍的**负控**＝家族水位那一枚 U+3CF1 ⇒ 字形 **32** ／ 码位串 **42** ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）。

Updated 2026-12-20 (**「neuron 模型 benchmark 与最优引擎推荐」第一刀：把「同一枚模型 × 多个引擎 ⇒ 速度对比 ⇒ 给出最优引擎推荐」落成可跑的机制 —— 规格 ＋ 取证 ＋ neuron 侧推荐面（**已实现**）＋ 桌面 CPU 第一刀** —— 而这一刀真正的收获：**「『同一模型两引擎并存』在结构上可以、在接口上选不到、在 pin 上是进程级 ⇒ ⇒ 『同时跑』今天必然是两个进程」**与**「546 格那张矩阵今天**根本跑不起来**（锚点搬家）⇒ ⇒ 它冻结在 12-08 ⇒ ⇒ 205 格被误判成『渠道带不了这个后端』」** —— 用户逐字（「neuron 中我觉得同一个模型我们可以支持多引擎支持同时进行推理速度对比便于给出推荐方案 支持能力广泛之外我们还要有一个 benchmark 来实现最优推理方案推荐 这个肯定是跟随版本更新的 同时不同平台的方案可能还是有差异的具体还是要实测」）＋承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（两个隔离工作树，同名分支 `feat/bench-recommendation-20261220`）**：neuron 侧 `.worktrees/feat-bench-recommendation-20261220`（基线 `main@d876fbe`）⇒ **新增** `src/models/recommendation.rs`（推荐面 ＋ 版本戳过期判定）、`scripts/check-engine-recommendation-contract.mjs`（推荐面契约闸：**9 条规则 ＋ 13 条变异探针**）、`docs/architecture/2026-12-20-neuron-multiencine-benchmark-forensics.md`（取证，带文件路径行号）、`docs/reference|zh/reference/benchmark-multi-engine-spec.md`（规格两版）、`docs/benchmarks/engine-recommendation-v1.md`（第一刀报告）、`docs/.vitepress/theme/data/recommendation.ts` ＋ `components/EngineRecommendation.vue`（文档页由数据渲染）、`docs/benchmarks/data/recommendations/recommendations.json`（推荐 artifact 快照，**5 条真推荐**）＋ `recommendations.md`（**由同一份 artifact 生成的人读片段**）、`docs/benchmarks/data/windows/{firstcut-release-candle,firstcut-release-llamacpp}/`（**桌面 CPU 第一刀的两轮已同步进仓的快照**，含 4 件原始证据，逐件核对字节数 ＋ sha256 通过）⇒ **改** `build.rs`（构建指纹 ＋ 引擎版本）、`src/models/recommendation.rs`（**第五种过期判定 `weight_unknown`** ＋ 权重复核改**逐文件**）、`src/models/mod.rs`、`src/server/mod.rs`（新路由 `GET /v1/engines/recommendation`）、`docs/.vitepress/theme/index.ts`、`docs/benchmarks/index.md` ＋ `docs/zh/benchmarks/index.md`（各加一节）。shadow 侧 `.worktrees/feat-bench-recommendation-20261220`（基线 `master@3786f536`）⇒ **新增** `scripts/gen-neuron-recommendation.mjs`（推荐 artifact 生成器：**版本戳里的引擎版本取自产出那一轮的 neuron commit**，用 `git show <commit>:Cargo.lock`）＋ `benchmark/suites/neuron-engine-recommendation.json`（artifact 的仓内副本）⇒ **改** `benchmark/suites/neuron-change-manifest.json`（**一处失效锚点**：那条目里 `knife` 描述与 `anchors` 数组**两处**都写着已搬走的 `weight_bytes_on_disk` ⇒ ⇒ 两处都改成 dispatch.rs 侧现存的 `llm_resident_weight_bytes`（`dispatch.rs:103`））＋ `benchmark/suites/neuron-android-matrix.json`（**重生成**）＋ `benchmark/suites/neuron-unified-table.json`（**重生成并入 554 格矩阵 ＋ 桌面 CPU 那两行真读数**）＋ `benchmark/src/neuron_windows.rs`（**Windows 驱动记权重件身份**：按**后端**挑能力槽扫权重目录）＋ `benchmark/src/neuron_android_weight.rs`（大文件摘要改**流式**）。**未新增第三方依赖**｜**未合、未推远端**（按本刀的约定，产出可合提交即可；且 shadow 侧另有刀在合 master ⇒ ⇒ 改完先重读 HEAD 再合）｜**权重不在仓内**。

**三条承重不变量**：❶ **推荐由 neuron 持有并对外给接口**（家族口径：能力提供方实现接口并持有状态，客户端只调接口 ⇒ ⇒ 客户端**零自派生**）｜❷ **推荐必须带版本戳**（引擎版本／模型版本／平台／构建指纹）⇒ ⇒ 版本更新后能识别「这条推荐已过期、需重测」⇒ ⇒ 面上一律带 `stale` ＋ **理由**｜❸ **平台结论分列**（键里带 `platform` ＋ `channel` ⇒ ⇒ Windows 的 CUDA 与 Android 的 QNN **不合并**）。

**取证结论（带行号，详见取证文档）**：❶ **现成 bench** —— `benches/backend_matrix.rs` **就是**「同一模型 × 多后端」那一台（每格一个**新**注册表 ⇒ ⇒ 两端**从不共进程** ⇒ ⇒ 天然是规格里的**模式 A 串行隔离**；p50 口径在 `:104`–`:110`、`:320`–`:325`；环境变量 `:48`–`:56`）；但 `benches/backends/llama_cpp_compare.rs:36` 是**空壳**（"binding not yet wired"）｜❷ **后端面** —— `LlmImpl`（`src/llm/mod.rs:224`）＝ candle/litert/mistralrs/llamacpp/mnn ＋ stub；⚠️ `engine_impl` **不总是后端**（`src/capabilities/catalog.rs:63`–`:75`：mage_vl/gemma2/mxbai/jina 是 candle 上的**模型族**）⇒ ⇒ **推荐轴必须是「后端轴」**｜❸ **路由/注册面** —— `LlmRuntimeRegistry`（`src/llm/registry.rs:23`）：`registered` 是 **Vec**（同一 model_id 可挂两个 impl）＋ `loaded` 的键含 `impl_id`（`src/llm/mod.rs:314`）⇒ ⇒ **两份 runtime 可并存**；但 `runtime_for` 是 **首个匹配**（`registry.rs:201`）⇒ ⇒ **第二个引擎选不到**；而 pin 是**进程级**（`src/server/state.rs:134`）⇒ ⇒ **「同时跑」今天 ＝ 两个进程**｜❹ **支持面** —— `SupportedModel::ALL`（`src/models/supported.rs:555`）**54 条**，**每个 id 只挂一条 `engine_impl`**（`:614`）⇒ ⇒ 「同一模型两引擎」在支持面里**不是一行两行**，而是**跨 id／跨权重件**（qwen3-0.6b ⇄ Qwen/Qwen3-0.6B；qwen2.5-0.5b ⇄ qwen2.5-0.5b-q4_k_m）。

**读数（判据级 ＋ 承载级）**：矩阵侧 —— **重生成后 554 格**（原 546）＋ **252 格状态变化** ⇒ ⇒ `not-in-channel` **从一堆变成 0** ⇒ ⇒ 陈旧渠道表误判了 **205 格**（llamacpp/litert/mistralrs/ort/ocr/tract 在桌面渠道上）；矩阵推导**曾经跑不起来**（改动清单的锚点 `weight_bytes_on_disk` 已从 `src/server/dispatch.rs` 搬到 `src/llm/registry.rs:389` ⇒ ⇒ 改成 dispatch.rs 侧现存的 `llm_resident_weight_bytes`（`dispatch.rs:103`）⇒ ⇒ 推导恢复，EXIT=0）｜本机同族两腿的权重件**已落位**（硬链接，不复制字节：`~/.neuron/models/llamacpp/qwen2.5-0.5b-q4_k_m/model.gguf` ＝ 491,400,032 B）⇒ ⇒ `windows:desktop-cpu:qwen2.5-0.5b@candle/device=cpu` 与 `windows:desktop-cpu:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu` 两格**都是 ready**。

**推荐面读数（真读数 ⇒ 真推荐，5 条）**：统一表里**18 行真产品读数**（Android 真机 15 行 ＋ Windows CUDA 1 行 ＋ **桌面 CPU 2 行**）⇒ ⇒ 按「平台 × 渠道 × **模型族**」归并 ⇒ ⇒ **5 条推荐**（android 3 ＋ windows 2）—— `android:mobile-android:qwen2.5-1.5b`（mnn/cpu，**5 个候选**：npu／opencl／vulkan 三档回落成 partial 仍可见）｜`android:mobile-android:qwen2.5-0.5b`（llamacpp/q4_k_m，**4 个候选**）｜`android:mobile-android:minicpm5-2b`（llamacpp/q8_0，2 个候选）｜`windows:desktop-gpu:microsoft/Mage-VL`（candle/cuda，**只有 1 个候选** ⇒ ⇒ 「这一族只有这一套方案」，**不是**「它比别的快」）｜**`windows:desktop-cpu:qwen2.5-0.5b`（本刀的桌面 CPU 第一刀）**（candle/cpu，tok/s p50 **0.94**、TTFT 62 008 ms、峰值常驻 2 042.4 MiB、**答对**「42」；落选的 llamacpp/q4_k_m 那腿 tok/s p50 **1.50**、TTFT 42 533 ms、峰值常驻 495.0 MiB，但**答错**「32」⇒ ⇒ **不进排名**，仍留在候选表里带着判定 ⇒ ⇒ **这一档推荐 candle 不是因为它更快，而是因为答错的那一腿不许被推荐**）。⚠️ **那 18 行里只有 12 行答对** —— `qwen3-0.6b`（3 行）、`qwen3.5-4b`（1 行）与桌面 CPU 的 llamacpp 那腿**全部答错**（`correctness.verdict = mismatch`，输出里没有期望答案）⇒ ⇒ **答错的那族不给推荐**（答错的候选不进排名）⇒ ⇒ **「测到了但不合格」与「没测到」是两句话**，产物里分得开（前者整族没有条目，后者整族没有读数）。⚠️ **桌面 CPU 那两格是争用下的读数** —— 测量窗口里本机 CPU **100.0 %** 忙（别的会话在编），candle 腿样本跨度 ≈ 4.9×、llama.cpp 腿 ≈ 148×（0.03 → 4.42 tok/s）⇒ ⇒ 生成器**自动把这句话写进 reason**（「争用下的读数 ⇒ ⇒ 要干净的产品读数得在空闲机上重测」）⇒ ⇒ 数字是**真的**，但**不是干净机上的产品读数**。**版本戳四件套的来源全是真值**：平台戳 ← 那次 run 的 `device{}`（ABI ⇒ arch；SoC ⇒ CPU 型号；没记的字段留 null）｜模型戳 ← **权重件本身**（字节数 ＋ sha256 前缀 ＋ 量化／dtype 真读）｜引擎版本 ← **`git show <产出那一轮的 neuron commit>:Cargo.lock`**（⇒ ⇒ 是**那一版真用的**引擎版本，不是今天树上的）｜bench 戳 ← 那一轮的 run id。⚠️ **构建指纹是空的**（那一轮 bench 没记）⇒ ⇒ 面上报 `neuron_build_unknown`（「**判不了**是否过期」）⇒ ⇒ **既不说「变了」也不说「没变」**。⚠️ **权重复核也分「变了」与「判不了」** —— 产出时**没记权重件身份**（字节数 0、文件清单为空）⇒ ⇒ 面上报 **`weight_unknown`**（**第五种**过期判定）⇒ ⇒ **沉默 ≠ 已核对** ⇒ ⇒ 两种「判不了」是一等答案（契约闸第九条规则 ＋ 一条变异探针钉住）。⚠️ **单测读数**：`cargo test --offline --locked --lib --features candle,llamacpp recommendation` ⇒ ⇒ **9 passed / 0 failed**（含两条新判据：「没记权重件身份 ⇒ 判不了」与「没记落位信息 ⇒ 也判不了」）｜⚠️ **release 档的测试目标没跑**（读数取自 debug 档）⇒ ⇒ release 侧只验到「产物编成 ＋ 面答得出」。⚠️ **活读数（真起服务 ＋ 真 HTTP，12:54 重建后的那个二进制）**：`GET http://127.0.0.1:8083/v1/engines/recommendation` ⇒ **HTTP 200**、**5 条**、`contract=neuron.models.engine-recommendation/1`、`schema=neuron.engine-recommendation/1`、**五种过期判定齐**（`neuron_build_changed`／`platform_changed`／`weight_changed`／`neuron_build_unknown`／`weight_unknown`）、`current.neuron={version 0.0.1, profile release, features [CANDLE,DEFAULT,LLAMACPP], build_fingerprint a33378534ef33f013d5dc197cbc38085}`、`current.platform={windows, x86_64, 12}`；**逐档理由**：三条 Android ＝ `neuron_build_unknown` ＋ `platform_changed`（1.5b 那条**仍正确**多出 `weight_changed`＝本机那份是 LiteRT 的件）｜两条 Windows ＝ `neuron_build_unknown` ＋ **`weight_unknown`**（那一轮**没记**权重件身份 ⇒ ⇒ 「判不了」）⇒ ⇒ **没有假红**（桌面 CPU 那档仍然**没有** `weight_changed`）。

**★ 本刀自己踩的坑（四格，都值得单记）**：⓿ **「加了字段却没改测试构造器 ⇒ ⇒ 这一刀的单元测试一次都没跑起来」** —— `WeightIdentity` 加了 `files`（权重件文件清单）⇒ ⇒ 三处单测里的构造器没跟着补 ⇒ ⇒ **lib test 目标直接编译不过**（3 个 E0063）⇒ ⇒ 也就是说**「单测全绿」这句话在那一版是假的** ⇒ ⇒ 补齐后 **7 条全绿**（`cargo test --offline --locked --lib --features candle,llamacpp recommendation`）⇒ ⇒ **纪律**：**判据自己编译不过 ⇒ ⇒ 判据根本没跑 ⇒ ⇒ 「读过数」与「跑过判据」是两件事**；❸ **「bench 侧 Windows 驱动压根没记权重件身份」** —— 那一版的 `to_cell_record` 把 `weight` 硬落 `None`（注释写「宿主侧扫不到」）⇒ ⇒ 第一刀那两格在结构化数据里**量化／dtype／文件清单全是空**（Android 那 19 格里 14 格有）⇒ ⇒ 面上只能报「判不了」⇒ ⇒ 修法：驱动改成**按后端挑能力槽**再扫权重目录（本机同一个模型 id 在 `llm` 与 `llamacpp` 两个槽位下都有 ⇒ ⇒ 挑错就记成**另一份**权重件 ⇒ ⇒ 假红）＋ 大文件摘要改**流式**（988 MB 的 safetensors 整读会吃穿内存）＋ 3 条单测；⚠️ **已交付的那两轮读数仍是空的** ⇒ ⇒ 填上要**重测**（本刀内存只有 0.3 GiB 空闲 ⇒ ⇒ 不在本刀重跑 Windows 那两格）；❹ **「比较目录总字节是假红」** —— 权重目录里还有 `config.json`／`tokenizer.json`／`README.md` ⇒ ⇒ 几乎每格都会误报 `weight_changed` ⇒ ⇒ 改成按 artifact 记的**文件清单逐文件**比；❺ **「报告自己的字节数也得从文件读」** —— 第一版报告里写着 `neuron_server.exe` **29 611 520 B** ⇒ ⇒ 那个数**不是从文件读出来的**（是上一版构建留下的印象）⇒ ⇒ 盘上实际是 **29 863 936 B** ⇒ ⇒ ⇒ 「数字必须实测」这条纪律**管到报告自己身上**（连自己产物的字节数都不能凭印象）；❶ **「锚点会搬家」—— 推导闸不是「过期的注释」，是「过期的清单」** —— 改动清单里那条 `src/server/dispatch.rs` 的锚点还写着 `weight_bytes_on_disk` ⇒ ⇒ 那个函数早已搬进 `src/llm/registry.rs` ⇒ ⇒ **矩阵推导直接判不了（退出码 2）** ⇒ ⇒ 而 Node 包装脚本把真错误吞了（离线跑失败 ⇒ 它带 `--config net.offline=false` 重试 ⇒ ⇒ Rust 子命令不认这个参数 ⇒ ⇒ 报的是「未知参数 --config」**而不是**真因）⇒ ⇒ **「闸崩了」与「闸判红」必须分得开**，而这一族里**连崩的原因都被重试掩盖了**；❷ **「磁盘布局的口径两边不一致」** —— 矩阵的资产判定探的是 `~/.neuron/models/{能力槽}/{模型 id}`（`neuron_android_matrix.rs:1836`–`:1850`），而 llama.cpp 运行时找的是 `{llamacpp,candle}/<id>/model.gguf`（`src/llm/llamacpp_runtime.rs:1459`–`:1500`）⇒ ⇒ 且盘上那份 GGUF 的**目录名自称** `qwen2.5-0.5b-instruct-q4_k_m`、登记 id 却是 `qwen2.5-0.5b-q4_k_m` ⇒ ⇒ **目录名只是自称**（那一族纪律）⇒ ⇒ 本刀按两边的布局**硬链接落位**（同卷、不复制字节、权重件身份不变）⇒ ⇒ 并把这一格标成 `needs-assets → ready`（**真值变化**，不是改名）。

**⚠️ 本刀的诚实边界**：❶ **桌面 CPU 第一刀：读数取到了，但是**争用下**的** —— 本机内存长期低于 4 GiB（实测低至 **0.01 GiB** 空闲、18 个 rustc 并行）⇒ ⇒ release 构建（candle ＋ llama.cpp 的 C++）**第一次**崩在 Rust 侧（`rustc` `0xc0000409` ＝ `STATUS_STACK_BUFFER_OVERRUN`，整机只剩 0.08–0.30 GiB 空闲；llama.cpp 的 C++ 静态库**已经编出来了**：`llama.lib` 49 MB／`mtmd.lib` 16 MB／ggml 一套）⇒ ⇒ **第二次**在内存宽裕时**编成了**（`target/release/examples/neuron_server.exe` 29 611 520 B）⇒ ⇒ 随后两格都跑完（candle ＋ llama.cpp，各 1 预热 ＋ 5 次重复）⇒ ⇒ **但测量窗口里本机 CPU 100 % 忙**（别的会话在编）⇒ ⇒ 读数**是真的**，但**不是空闲机上的产品读数** ⇒ ⇒ 生成器把争用写进 reason、报告 §7 把「空闲机重测」列为仍欠 ⇒ ⇒ **不许把它当干净数对外说**；❷ **链条用 release 版 neuron 跑通了**（harness → neuron → cells → 统一表 → 推荐 artifact → 快照进仓）⇒ ⇒ 中途还踩了两个真坑：**tok/s 那一格需要 tokenizer**（Windows 侧没给 `--tokenizer` ⇒ ⇒ usage 空 ⇒ **token 数数不出来 ⇒ ⇒ tok/s 未测到** ⇒ ⇒ 本机 python ＋ `tokenizers` 是有的，只是没传）｜**`--only` 给了两个只留最后一个** ⇒ ⇒ 一格被漏跑 ⇒ ⇒ 改成**一格一次调用**；❸ **Android 那腿本刀不跑**（排期由用户定）⇒ ⇒ 只交方案与前置条件（见规格 §8）；❹ **推荐面已实现且数据面非空** —— `GET /v1/engines/recommendation` 已挂、版本戳与过期判定已落、artifact 已编进产物 ⇒ ⇒ 快照里**5 条真推荐**（每条带版本戳 ＋ **落选候选的读数** ⇒ ⇒ 谁赢可被复核）⇒ ⇒ 客户端拿到的是**可用的推荐** ＋ 每档的 `status`／`stale_reasons`；⚠️ **构建指纹为空**（那一轮 bench 没记）⇒ ⇒ 面上报 `neuron_build_unknown` ⇒ ⇒ 客户端能看见「该重测确认」；❹′ **没跑成的格不许进推荐、答错的格也不许** —— 生成器只从**有真读数且答对**的候选里选，一个都没有就**没有推荐**（不假绿）；❺ **矩阵重生成（554 格）已并入统一表**（原 546）—— 用户补的事实是「推导卡在 dispatch.rs 的两处锚点，已解封」⇒ ⇒ 本刀把那条目里**两处**旧锚点（`knife` 描述 ＋ `anchors` 数组）都改成 `llm_resident_weight_bytes` ⇒ ⇒ 推导 EXIT=0 ⇒ ⇒ 重推与仓内那份**逐格 0 差异** ⇒ ⇒ 统一表随之重生成：**+8 格** ＋ **桌面 CPU 那 2 行新读数** ＋ **既有 16 行读数一条没变** ⇒ ⇒ 但**那 252 格状态变化本身尚未逐条复核** ⇒ ⇒ 合并前仍需复核那一处；❻ **客户端侧迁移未派**（本刀只把契约与面写好）；❼ **两仓都未合、未推**；❽ **权重复核对 Windows 那两档仍是「判不了」** —— 已交付的两轮读数**没有**权重件身份（bench 侧驱动当时不记）⇒ ⇒ 面上报 `weight_unknown` ⇒ ⇒ **不假绿、但也不等于「已核对」** ⇒ ⇒ 驱动已修好（下一轮会带身份）⇒ ⇒ **填上这一格要重测那两格**（本刀内存不足 ⇒ ⇒ 不在本刀重跑）。

⚠️ **台账**：本条占 **U+3CDF（㳟）**；⚠️ **取号纪律**：家族水位（父仓 U+3CD0）之上的候选窗 **8 枚逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ U+3CD9（0／**35**）／U+3CDA（**12**／36）／U+3CDB（0／**6**）／U+3CDC（0／0 ✔）／U+3CDD（0／0 ✔）／U+3CDE（0／0 ✔）／U+3CDF（0／0 ✔）／U+3CE0（**已被兄弟刀占**——「架构筛选」那一刀**原**取它，后因那一枚被别的刀占用而**改号**（现占 U+3D64））⇒ ⇒ 取**最高**的一枚双零 ＝ **U+3CDF**；⚠️ 落笔前 `--verify`（官方 `shadow/scripts/check-ledger-codepoint-take.mjs`，家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ 字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN（真空闲）**；同一遍的**负控**＝家族水位那一枚 U+3CD0 ⇒ 字形 **85** ／ 码位串 **118** ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）。
Updated 2026-12-19 (**「模型支持的架构在模型列表返回不可以吗 接口支持架构筛选不就可以了」—— 架构**本来就在**三张面返回，缺的是**筛选**；而仓里真正**全**的那份架构词表是 `families`（60 枚全覆盖），不是 `architecture`（只有 6 枚）** —— 而这一刀真正的收获：**「架构是**筛选**那一维，不是**分档**那一维 —— 按 `qwen3` 筛会把 chat/ASR/embedding 混在一起；而那三条云端条目**连权重架构都没有**（`architecture` 是 null）⇒ ⇒ 架构答不了「为什么本地跑不了」，那一句只有分类面有」**与**「词表要取**并集**（声明架构 ∪ 家族标签）⇒ ⇒ 严格声明只有 6 枚、并集覆盖全部 60 枚 —— 真机读数里 `?architecture=bert` 筛出 **5** 条（严格声明只有 4 条，多出来的是 `rerank/mxbai-rerank-base-v2`）」** —— 用户逐字（「模型支持的架构在模型列表返回不可以吗 接口支持架构筛选不就可以了」）＋承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（隔离工作树 `.worktrees/feat-auto-20261219-d661981e`，分支 **`feat/model-type-categories-20261219`**（沿用上一刀那一支 ⇒ 同一支上两刀），基线 `da75b06`（＝上一刀的 tip），**未合 main、未推远端**）**：**新增** `src/models/architecture.rs`（架构词表内核 ＋ 筛选 ＋ 两个包装处理器）；**改** `src/models/mod.rs`（`pub mod architecture;`）、`src/models/contract.rs`（支持面／可得面**每一行**加 `architectures`）、`src/models/category.rs`（`ClassifiedModel.architectures` ＋ **第三根轴** `architectures[]` ＋ `model_architectures` ＋ `architecture_axis`）、`src/server/mod.rs`（两张面的路由改指**带筛选的包装器**）、`tests/model_catalog_contract.rs`（＋7 条 HTTP 级判据）、`scripts/check-model-catalog-contract.mjs`（规则 ❾ ＋ 9 条变异探针）、`docs/reference|zh/reference/model-catalog-contract.md`（筛选语义 ＋ 三张字段表 ＋ 架构轴小节）、`docs/reference|zh/reference/model-type-categories.md`（交付文档两版补这一刀）、`AGENTS.md`（本条）。**未新增第三方依赖**｜**只加面、不改面**（两张面的**既有字段一字未动**，只**加**了每行的 `architectures` 与顶层的 `filter` 回声 ⇒ ⇒ 既有客户端照旧可用）｜**老面 `/v1/models` 一字未动**（它的处理器住在主检出的**在飞面**里 ⇒ ⇒ 这一刀**绕开**它，只落在客户端真读的两张面）｜**权重不在仓内**。

**筛选面（两张目录面都吃）**：`GET /v1/models/supported?architecture=…` ＋ `GET /v1/models/available?architecture=…` ⇒ ⇒ **大小写不敏感的精确匹配**、**逗号分隔 ＝ 或**、**未知架构 ⇒ 200 ＋ 空清单**（不报错，与老面 `?engine=` 同一口径）、回声 `filter.architecture`（没筛时是 `null`）、`count` 永远等于 `data` 的长度。

**三条承重不变量**：❶ **筛选由 neuron 执行**（客户端不自己筛；两张面共用**同一段实现** ⇒ ⇒ 两端读到的是同一个数）｜❷ **「没说」不许被当成「有」** —— 一枚既没有声明架构、也没有家族标签的条目，词元集合是**空数组** ⇒ ⇒ **按任何架构筛都不命中**（HTTP 级判据里**真在盘上放了一枚**目录外的模型来钉这一格）｜❸ **架构是筛选那一维，不是分档那一维** —— 分档那一维仍然是类型轴；架构轴另带 `local_count`（本地成员数）⇒ ⇒ 客户端靠它决定某个架构值要不要在本地模型页摆出来。

**读数（判据级 ＋ 承载级 ＋ 真机级）**：契约闸**绿**｜`--selftest` **47/47**（原 38 仍全绿 ＋ 新 9 条变异探针：筛选那一段被掏空／路由不再指向带筛选的处理器／架构轴被删／**「没说」的条目也会命中**／两面的词元字段被删／英文文档缺筛选语义／**中文文档缺筛选语义**／架构词表算法被改名／命中口径被改写）｜契约测试 **34 passed / 0 failed**（上一刀 27 ＋ 本刀 7 条 HTTP 级）｜整库 `cargo test --offline --locked --lib` ⇒ **1379 passed / 0 failed / 17 ignored**（基线 1373 ＋ 本刀 6 条单测）｜`cargo check --offline --locked --lib` ⇒ EXIT=**0**、lib 档 warning **32**（＝基线同数 ⇒ **零新增**）｜`cargo check --all-targets` ⇒ **本刀触及的四个文件零警告**｜既有闸 `node scripts/perf-lint.mjs perf/neuron-perf.txt` ⇒ **ok**｜**真起服务读数**（neuron 真起进程 ＋ 真 HTTP，端口 18083）：`GET /v1/models/categories` ⇒ 200、`counts={types:9, categories:6, models:60, architectures:47}` ⇒ ⇒ **架构轴 47 枚词元**（`architecture` 严格声明只有 6 枚 ⇒ ⇒ 词表**取并集**才有用）；`?architecture=bert` ⇒ 支持面 **5** 条（严格声明只有 4 条 ⇒ ⇒ 多出来的是 `rerank/mxbai-rerank-base-v2`）｜`?architecture=BERT` 与之**逐字同一条清单**（大小写不敏感）｜`?architecture=bert,whisper` ⇒ **10** 条（逗号 ＝ 或）｜`?architecture=no-such-architecture` ⇒ **200**、`count=0`、空清单、回声原值（**不报错**）｜`?architecture=qwen3`（可得面）⇒ **2** 条｜**轴上唯一 `local_count == 0` 的词元是 `qwen3.8`**（count=**4**：三条 `cloud_only` ＋ 一条 `hardware_insufficient`）⇒ ⇒ **客户端靠 `local_count` 就能把那一档挡在本地模型页之外** ⇒ ⇒ 「Cloud」那一档在**架构轴上**也长不出来｜云端三条在面上是 `architecture=`（**null**）、`architectures=["qwen3.8"]` ⇒ ⇒ **它们没有权重架构**（连权重都没有）⇒ ⇒ 架构答不了「为什么跑不了」。

**★ 本刀自己查到的一件要紧事（值得单记 —— 「架构」这个词在仓里其实有**两份**，而**全的那份不是** `architecture`）**：`src/models/supported.rs` 的 `model_architecture()` 只对 **6 枚**有值（`bert`／`gemma2`／`qwen35`…）⇒ ⇒ 照它筛，**94% 的条目筛不出来**；而**真正全**的那份是 `SupportedModelInfo.families`（**每一枚都有**，47 枚去重词元：`qwen3`／`llama`／`whisper`／`gguf`／`silero`…，其文档注释逐字写着「Architecture / weight-format family tags」）⇒ ⇒ **筛选词元取并集（声明架构 ∪ 家族标签）**才是有用的那个 ⇒ ⇒ 真机读数里 `?architecture=bert` 筛出 **5** 条而不是 4 条（多出来那条 `mxbai-rerank-base-v2` 的严格声明是空、只有家族标签 `bert`／`mxbai`）⇒ ⇒ **若只照 `architecture` 那一列筛，会漏掉它**。

⚠️ **本刀的诚实边界**：❶ **老面 `/v1/models` 没有架构筛选** —— 它的处理器住在 `src/models/handlers.rs`（那一格是主检出的**在飞面**）⇒ ⇒ 本刀**不碰**它 ⇒ ⇒ 架构筛选只落在**支持面／可得面**（客户端现在真读的两张面）；老面留作遗留项。❷ **架构轴是第三根轴，不是替代** —— 两端客户端**分档**（tab）仍然走类型面；这一刀只给客户端多了一个**筛选**维度与一份**筛选项清单**。❸ **架构词表是静态声明** —— 目录面不加载权重 ⇒ ⇒ 报的是**声明值**（`architecture` ＋ `families`）；运行时那一面从 GGUF 头读回真值，**对不上时以运行时读回为准**。❹ **声明架构本身仍然很薄**（60 枚里 6 枚）—— 本刀用 `families` 补齐的是**筛选**用途；要把**声明架构**变厚，得改 `supported.rs` 的静态表（另起一刀）。❺ **云端那三条按家族标签筛是看得见的**（`qwen3.8`）—— 它们的**权重架构**是 null（这一点被 HTTP 级判据钉住），但家族标签在 ⇒ ⇒ 客户端要用 `category`／`local_count` 那一格把它们挡在本地模型页之外。❻ **两端客户端迁移仍未落代码** —— 本刀只把契约写到两端能直接照着实现（文件级方案清单见 `docs/zh/reference/model-type-categories.md`）。❼ **arm64 Android 档仍一条读数没有**（本机只接着 ARMv7 设备，按约定不动）。❽ **一处预存在的缺陷顺手修了** —— 中文交付文档（`docs/zh/reference/model-type-categories.md`）的**读数表那 10 行**里，代码引用被写成了**字面 `**（基线就有：`backticks=0`，共 **46** 处）⇒ ⇒ 本刀把它逐处改回**反引号**（改后 `section_sign=0`）⇒ ⇒ **零新增**（是**减**一处既存缺陷，不是加一处）。❾ **未合 main、未推远端**（按本刀的约定，产出可合提交即可）。

⚠️ **台账**：本条占 **U+3D64（㵤）**；⚠️ **改号经过**：本条**原占 U+3CE0（㳠）**（落笔那刻 8 枚候选窗 U+3CD9…U+3CE0 逐枚双查、3 枚已被占用、取最高的一枚双零，落笔前 `--verify` 当时确实是字形 0 ／ 码位串 0）；⚠️ **2026-12-22 收口前复核**（官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify`，家族根 `C:\Projects\iBLOC`、Depth 7）发现**那一枚已被别的刀占用**（字形 **23** ／ 码位串 **67**）＝ 占用即占号（预留也算）⇒ ⇒ **改占 U+3D64（㵤）**（候选窗 U+3D58…U+3D65 里最高的双零之一；同遍 **U+3D5D** 被占 50 处 ⇒ ⇒ 跳过；**U+3D57** 已被本仓上一条占用 ⇒ ⇒ 跳过）｜⚠️ **同一遍的负控**＝U+3D4F（㵏）⇒ 字形 **28** ／ 码位串 **46** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）。

Updated 2026-12-19 (**「neuron 提供正式的「模型类型/分类」这一面：取代客户端各自派生档位；「只有云端 API、没有开放权重」那一族被正确归类，不与本地可下载的模型混在同一档」** —— 而这一刀真正的收获：**「『Cloud』那一档根本不是模型类型，它是 `engine_impl` 被客户端当成了档位词」**与**「结构上的修法比判据上的修法更硬：类型轴只由 `EngineType` 推 ⇒ ⇒ 那一档再也长不出来」** —— 用户逐字（「本地模型页面 cloud tab是什么模型类型 这个页面的所有数据都应该使用neuron的接口包括模型类型和可用的模型 移动端和桌面端都应该是这样」）＋承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（隔离工作树 `.worktrees/feat-auto-20261219-d661981e`，分支 **`feat/model-type-categories-20261219`**（从 `feat/auto-20261219-d661981e` 改名而来 ⇒ 与仓里 `feat/model-catalog-20261217`／`feat/model-delete-20261218` 的口径一致），基线 `main@63a2553`，**未合 main、未推远端**）**：**新增** `src/models/category.rs`（分类内核 ＋ 类型/分类面处理器）、`docs/reference|zh/reference/model-type-categories.md`（交付文档两版）；**改** `src/models/mod.rs`（加 `pub mod category;`）、`src/capabilities/catalog.rs`（新增 `UnsupportedCategory` 枚举 ＋ `UnsupportedModel.category` 字段 ＋ 四条目的 `category:` 声明）、`src/server/mod.rs`（注册 `GET /v1/models/categories`）、`tests/model_catalog_contract.rs`（＋6 条 HTTP 级判据）、`scripts/check-model-catalog-contract.mjs`（新面 ＋ 规则 ❽ ＋ 10 条变异探针）、`docs/reference|zh/reference/model-catalog-contract.md`（面五 ＋ 字段表 ＋ 五面表）、`docs/.vitepress/config.ts`（侧栏两条）、`AGENTS.md`（本条）。**未新增第三方依赖**｜**只加面、不改面**（`GET /v1/models/supported` 与 `GET /v1/models/available` 的形状**一字未动** ⇒ ⇒ 既有客户端照旧可用）｜**权重不在仓内**。

**面五（类型/分类面）**：新路由 `GET /v1/models/categories` ⇒ **契约描述面**（`contract=neuron.models.categories/1`）⇒ 两根轴 ＋ 两张查找表（`model_types`／`model_categories`）。

**两根轴**：❶ **类型轴**（`types[]`）—— 「这是哪一类模型」（`llm`／`asr`／`ocr`／… ＝ `EngineType` 的线上名，顺序照抄枚举顺序）⇒ ⇒ **只装本地类型** ⇒ ⇒ **结构上**不可能再长出一档「Cloud」。❷ **分类轴**（`categories[]`）—— 「它在本地处于什么状态」，**闭集六族**：`local_ready`（`local=true`）／`local_downloadable`（`local=true`）／`local_runtime_only`（`local=true`）／`cloud_only`（`local=false`）／`hardware_insufficient`（`local=false`）／`architecture_unsupported`（`local=false`）。

**三条承重不变量**：❶ **云端 API 那一族被正确归类**（`engine_impl="cloud"` 的三条 ⇒ `cloud_only` ＋ `local: false` ＋ neuron's 原话逐字）｜❷ **分类与理由同源**（分类声明在 `UnsupportedModel::category` ⇒ 就**在**理由旁边 ⇒ 原话与分类不会各说各的；类别级 `reason` ＝ 成员的 `reason`）｜❸ **类型面读失败不许拖垮可得面**（两面是**各自独立**的路由与契约）。

**读数（判据级 ＋ 承载级）**：契约测试 **26 passed / 0 failed**（上一刀 20 条 ＋ 本刀 6 条 HTTP 级：类型面带契约版本｜**云端族归 `cloud_only` ＋ `local:false` ＋ 带原话「no open weights」＋ 三条都在那一档**｜**云端族不许出现在任何本地类型里**｜「下不了的那族」每一族都带原话｜**分类面覆盖支持面每一条**｜**类型面 404 时可得面照旧 200**）｜整库 `cargo test --offline --locked --lib` ⇒ **1372 passed / 0 failed / 17 ignored**（基线 1368 ＋ 本刀 4 条单测）｜契约闸**绿**｜`--selftest` **35/35**（原 25 条仍全绿 ＋ 新 10 条变异探针：类型面路由被删／云端族被改名／**云端族被标成本地**／类型面版本被改／文档缺类型面／**中文文档缺类型面**／**云端族原话被改写**／**engine_impl 当类型**／分类查找表被删／类型面没有实现）｜既有闸 `node scripts/perf-lint.mjs perf/neuron-perf.txt` ⇒ **ok**｜`cargo check --offline --locked --lib` ⇒ EXIT=**0**、lib 档 warning **32**（＝基线同数 ⇒ **零新增**）｜**真起服务读数**（neuron 真起进程 ＋ 真 HTTP：`cargo run --example neuron_server`，`GET /v1/models/categories` ⇒ 200、`contract=neuron.models.categories/1`、`counts={types:9, categories:6, models:60}`）⇒ ⇒ **类型轴 9 档**（llm 19／tts 7／asr 9／rerank 3／embedding 6／vision 7／ocr 3／imagegen 1／vad 1）⇒ ⇒ **类型轴里零「cloud」**（`TYPE_AXIS_HAS_CLOUD=0`）＋ **云端族出现在本地类型里的条目数 ＝ 0** ⇒ ⇒ **「Cloud」那一档在这一面上长不出来**；分类轴六族 ⇒ `cloud_only`（**local=false**、count=**3**、带原话）／`hardware_insufficient`（local=false、count=**1**）／`architecture_unsupported`（local=false、count=**0**）⇒ ⇒ 三条云端条目在面上是 `type=null`、`engine=null`、`engine_impl=cloud`。

**★ 本刀自己踩的一个坑（值得单记 —— 「判据」与「结构」要分开想）**：闸的第一版把「类型面里不许出现字面量 `"cloud"`」这一条**扫全文** ⇒ ⇒ **文档注释里**「`engine_impl: "cloud"`」这句**说明**被判成违规 ⇒ ⇒ 修法两条：① 判据只扫**代码**（去注释）＋ 只扫 `#[cfg(test)]` **之前**（测试里断言 `engine_impl == "cloud"` 是**该**断言的）；② `kind` 那一格的值从 `"cloud"` 改成 `"cloud_api"` ⇒ ⇒ **同一个词不再既是「类型」又是「性质」**。

**⚠️ 本刀的诚实边界**：❶ **「架构不支持」这一族当前是空的** —— 能力目录里只有「仅云端」与「硬件不够」两族 ⇒ ⇒ 取值表里**先立着**这一档（客户端要认它），但此刻 `count == 0`；❷ **客户端迁移未落代码** —— 本刀只把契约写到两端能直接照着实现（文件级方案清单见 `docs/zh/reference/model-type-categories.md`）；❸ **支持面里「明确不支持」那几行的 `capabilities` 写的是 `engine_impl`** —— 那是**旧形状**，本刀**不改**（改面要另起一刀）⇒ ⇒ 客户端不许拿它当档位词（这一刀正是用类型面取代了那条派生）；❹ **与「桌面端下载进度」那一刀的重叠面（这一格是实测出来的，不是推的）** —— 那一刀已并入 local main（`4b5af28`，触及 `docs/reference|zh/reference/model-catalog-contract.md`、`scripts/check-model-catalog-contract.mjs`、`src/models/{plan,puller}.rs`、`tests/model_catalog_contract.rs`）⇒ ⇒ **实现文件零重叠**（`src/models/{contract,handlers,puller,job,jobs_store,plan,source}.rs` **一件未碰**）⇒ ⇒ 但**两版契约文档 ＋ 闸脚本 ＋ 契约测试这四个文件重叠** ⇒ ⇒ 试合（`git merge-tree`）实测**两处机械冲突**（闸脚本与契约测试：两刀都在文件末尾各加了一段）⇒ ⇒ 本刀**已把 local main 合进本分支**（合并提交 **`6feecd6`**＝双亲 `051f6ea`＋`4b5af28`，`--no-ff`）并**手工解掉那两处**（两段都留：类型面那一条规则 ＋ 进度面那一条规则；两刀各自那几条测试都在）⇒ ⇒ 现在本分支合进 main **零冲突**；❺ **neuron 侧的真起服务读数已取**（见上：类型轴 9 档、零「cloud」、云端族在本地类型里的条目数 ＝ 0）⇒ ⇒ 但**客户端那一端还没切**（本刀只做接口与契约）⇒ ⇒ **界面上那一档「Cloud」真的消失，仍欠一次客户端侧的真读数**；❻ **一处预存在的替换字符顺手修了** —— 中文契约文档里那格「架构、向⟨U+FFFD⟩⟨U+FFFD⟩维数」（**基线就有**，本刀**零新增**）⇒ ⇒ 改成「架构、向量维数」；❼ **未合 main、未推远端**（按本刀的约定，产出可合提交即可）。

⚠️ **台账**：本条占 **U+3CD8（㳘）**；⚠️ **取号纪律**：家族水位（父仓 U+3CD0）之上的候选窗 **8 枚逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ **8 枚全双零** ⇒ ⇒ 取**最高**的一枚双零；⚠️ 落笔前 `--verify`（官方 `shadow/scripts/check-ledger-codepoint-take.mjs`，家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ 字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN（真空闲）**；同一遍的**负控**＝家族水位那一枚 ⇒ 字形 **18** ／ 码位串 **18** ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）。
Updated 2026-12-19 (**「桌面端下载模型没有进度」：根因一半在 neuron（摘要占着运行时的工作线程 ⇒ 进度消费者被饿死 ⇒ 「校验中」那一档永远报不出去）一半在 shadow（把 `verifying` 从「在跑」「该显示的行」「该轮询的状态」三处过滤掉 ＋ 切页后连任务表都不拉）** —— 而这一刀真正的收获：**「服务端字段本来就齐（修复前 285/286 个样本都带 percent/total_bytes）⇒ ⇒ 『没进度』不是缺字段，是那一档没报出去」**与**「『采在哪棵树上』还要再问一句 ——『采到的那个构件，是这棵树的代码吗』」** —— 用户逐字（「桌面端下载模型没有进度…测 neuron 的 pull job 字段（total_bytes/percent）…两种源（huggingface 与 modelscope）…分片与单文件两种下载形态…真请求真响应…根因是服务端缺字段还是客户端轮询缺口…neuron 侧能修的修掉、合进默认分支并推远端…shadow 侧给改哪个文件哪一行怎么改的方案、不落代码…」）＋承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（隔离工作树 `.worktrees/feat-auto-20261219-5b93dcd5`，分支 `feat/auto-20261219-5b93dcd5`，基线 `main@63a2553`，分支提交 `79567c6`，**已合 main** —— 合并提交 `4b5af28`＝真合并 `--no-ff`、双亲 `63a2553`＋`79567c6`、**合并树与分支树逐字一致**（tree `223a8f0`））**：**改** `src/models/plan.rs`（新增 `sha256_file_off_runtime` ⇒ `tokio::task::spawn_blocking`；`verify_sha256` 与 `execute_plan` 的落盘后摘要都走它）、`src/models/puller.rs`（进度消费者的 `JoinHandle` 留住 ⇒ 下载函数返回后**先等进度事件落表、再写终态**）、`tests/model_catalog_contract.rs`（新增 HTTP 级判据「真拉一次 ⇒ 两面都带 percent/total_bytes」＋ 本地 HF 协议夹具）、`scripts/check-model-catalog-contract.mjs`（新增判据 ＋ 3 条变异探针）、`docs/reference|zh/reference/model-catalog-contract.md`（两版各加一节「客户端欠任务的那几条」）。**未新增第三方依赖**｜**只修服务端那一半**（shadow 侧**一行代码未落**，只出施工单）｜**摘要算法一个字节没动**（挪的是跑它的地方，不是怎么算）｜**权重不在仓内**（受管根 ＝ registry 的 `model_dirs`）。

**根因（一句话）**：**服务端算 sha256 时把运行时的工作线程占死了（同步阻塞 204.8942304 s）⇒ ⇒ 进度消费者被饿死 ⇒ ⇒ 「校验中（verifying）」那一档永远到不了客户端 ⇒ ⇒ 客户端只看见一根冻在 99.06% 的条；而客户端又把 `verifying` 从「在跑」「该显示的行」「该轮询的状态」三处过滤掉 ⇒ ⇒ ⇒ 两头一夹，桌面端就是「没有进度」。**

⚠️ **重要辨析（本刀第一直觉被真机读数否掉的那一条）**：服务端字段**本来就齐** —— 修复前 **285/286** 个样本都带 `percent`/`total_bytes`（缺的那一格只是首个 `pending`）⇒ ⇒ 「没进度」**不是缺字段**，是**那一档没报出去** ⇒ ⇒ ⇒ 照第一直觉去「加字段」会加一个客户端**根本不消费**的新字段（契约里早就写着 percent/total_bytes）⇒ ⇒ ⇒ **真缺口在「那一档报不报出去」＋「客户端认不认这一档」** ⇒ ⇒ ⇒ 本刀因此加的是**判据**（进度字段名不许改／状态机六格不许少／两版文档都要写「校验中不是终态」「绝不编百分比」），**不是**新字段。

**读数（真机级 ＋ 判据级）**：

| 口径 | 修复前 | 修复后 |
|---|---|---|
| 魔搭真源样本数／时长 | 286 ／ 401.3 s | 138 ／ 470.17 s |
| `percent`+`total_bytes` 在场 | **285/286** | **138/138** |
| 状态直方图 | pending 1／in_progress 284／completed 1 ⇒ **零 verifying** | in_progress 88／**verifying 49**／completed 1 |
| 「校验中」那一档 | **never 到达** | **t=245.29 → 454.70 s**（覆盖整个摘要窗口） |
| 冻结的百分比 | **99.06469677083253**（bytes 1,505,000,654）冻 **196 s** | 同一格、同一份文件、同一段窗口，但**状态是 verifying** ⇒ 客户端能分辨 |
| 相邻采样最大间隔 | **204.9 s**（消费者被饿死 ⇒ HTTP 面排它后面） | **7.98 s**（>10 s 的空洞 **0** 个）⇒ 运行时没被占死 |
| 终态 | completed／bytes=total=1,519,209,873／percent=100 | 同上 |

**决定性的一条（修复前插桩）**：`hash start file=model.safetensors` → **204.8942304 s** → `hash end` → **然后才** `consumer recv phase=Verifying bytes=1505000654` ⇒ ⇒ 「校验中」在摘要算完才到客户端。**第二重佐证（独立进程、独立时钟的存活探针）**：校验窗口（pull 起 +240 s…+460 s）内 `GET /health` **成功 189 次／失败 0 次**，延迟 min 3.8 ms／max 807.4 ms，相邻成功采样最大间隔 **1.823 s** ⇒ ⇒ 运行时在 205 s 摘要期间**照常答**。**桌面端真轮询的那一面（`GET /v1/models/pull` 列表面）**：28 帧里 **verifying 9 帧**（t=269.39 → 438.14 s），percent/total_bytes **28/28** 在场。**HF 腿**（本地 HF 协议夹具 ＋ 真 sha256，32 MiB）：`POST /v1/models/pull` ⇒ **202**；15 样本 total_bytes/percent **15/15**；in_progress → **verifying ×13**（percent 冻在 99.9999493361153）→ completed。

**判据级读数**：契约测试 **21 passed / 0 failed**（上一刀 20 ＋ 本刀 1 条 HTTP 级）｜puller 单测 **15 passed**（含新增「校验中那一档必须落到任务上」）｜契约闸**绿**｜`--selftest` **28/28**（原 25 条仍全绿 ＋ 新 3 条变异探针：进度字段被改名／英文文档丢「校验中不是终态」／中文文档丢「校验中不是终态」）｜perf 闸 **ok**｜**U+FFFD 替换字符闸**：基线 `63a2553` 与合线后 `4b5af28` 是**同一批 5 处既有替换字符**（zh 契约文档那一处只被本刀新增一节推后了行号）⇒ ⇒ **本刀零新增**｜**警告清单零新增**：本刀分支 **lib 32 raw/32 uniq、lib+tests 91 raw/61 uniq** ＝ 上一刀在 `63a2553` 干净态记的基线（lib 32/32、lib+tests 91 raw）⇒ ⇒ 同数。

**⚠️ 本刀的诚实边界**：❶ **客户端那一半本刀一行代码没落**（按约定）⇒ ⇒ **桌面端今天仍然画不出那根条** ⇒ ⇒ 真机级那一格仍欠（施工单已交：`shadow-desktop/src/components/models/NeuronCatalogCard.tsx:51`（progress 条那一格）、`src/pages/LocalModelsPage.tsx:286-288`（任务行那一格）、`src/stores/modelDownloadStore.ts:146-148`（轮询那一格）与 `:164-171`（进页拉任务表那一格））｜❷ **HF 上游本机不可达**（huggingface.co curl 000）⇒ ⇒ HF 腿真机读数取自**本地 HF 协议夹具**（真 sha256）⇒ ⇒ 真 huggingface.co 那一条仍欠｜❸ **204.9 s／196 s 是调试档量级**（本仓自实现 sha256 ≈ 6.9 MB/s）⇒ ⇒ **机制与档位无关**（同步阻塞占住运行时 ⇒ 消费者饿死），但**秒数**在 release 档会小一个量级｜❹ **真 sharded（分片权重）那一种形状没单独跑过** ⇒ ⇒ 真机读数覆盖的是「单个大件（safetensors 1.5 GB）＋ 一堆小文件」这一族｜❺ **arm64 Android 档仍一条读数没有**（本机只接着 ARMv7 设备，按约定不动）｜❻ **整库 lib 复跑抓到一条红**：`models::resumable::tests::cancel_mid_stream_stops_and_keeps_only_the_part_file`（`src/models/resumable.rs:512` 读 `.part` 文件）⇒ ⇒ **本刀没碰那个文件**（`git diff --stat` 只有 plan.rs／puller.rs）⇒ ⇒ 它用「固定睡 300 ms ⇒ 立刻断言」等后台任务 ⇒ ⇒ **既有的时序脆弱**那一族（与上一刀修掉的 puller 赛跑同一族）⇒ ⇒ 对照读数：**同一命令在安静状态下两棵树都全绿**（基线与分支各 **1369 passed / 0 failed / 17 ignored**）＋ **10 路并发各 20 次全绿** ⇒ ⇒ ⇒ 那一格红只在「同机同时跑 1.5 GB 真下载 ＋ 整库编译」那种重负载下才现形。

**★ 本刀自己踩的坑（这一格值得单记 ——「采在哪棵树上」的升级版）**：❶ **「基线与分支共用同一个 target 目录」⇒ ⇒ 两棵树的构件元数据 hash 相同 ⇒ ⇒ 测试二进制同名（`neuron_lib-35a05bb06b1cf4e2.exe`）⇒ ⇒ 后编译的那棵把前一棵的构件顶掉 ⇒ ⇒ 「基线整库 lib」那一跑**实际执行的是分支的二进制**（清单 1386 条、含本刀新判据）⇒ ⇒ ⇒ 基线读数作废（报 1369，而基线真值应是 1368）⇒ ⇒ ⇒ **而且 cargo 不会报错**（它认为自己是最新的）⇒ ⇒ ⇒ **沉默地给出别人的读数**。❷ 判据是**「构件身份」本身** —— 每相跑完立刻核「测试清单里有没有本刀新判据」（base 不该有、branch 该有）⇒ ⇒ 这一格当场把它逮住。❸ 改法：**同一工作树切提交**（`git checkout --detach 63a2553` ⇒ 文件 mtime 变 ⇒ cargo 必重编 ⇒ 构件与树一一对应）＋ **两相各留一份清单文件**逐条 diff ⇒ ⇒ ⇒ **纪律升级**：「采在哪棵树上」要再问一句 ——「**采到的那个构件，是这棵树的代码吗**」⇒ ⇒ ⇒ 两棵树共用构建目录时**后编译的会顶掉前一棵的构件**。❹ 另一条老坑的同族：**「缺字段」的直觉**（见上）—— 真机一测就知道字段本来就齐，缺的是**那一档报不出去** ⇒ ⇒ ⇒ **加字段不会让客户端画出条**。

**★ 合线与贴回（2026-12-19 补记）**：❶ **主检出那 12 个在飞文件**（别的会话的「按腿定价 ＋ 预算 ＋ MemAvailable 活读」那一组）**三备份保全**（`git diff --binary` 补丁 ＋ 12 件**原始字节**备份 ＋ SHA-256 清单 15 行，落 `.local/merge-20261219/`）⇒ ⇒ 合线（`--no-ff`）⇒ ⇒ **贴回验收：12/12 逐字节 SHA-256 一致（差异 0）＋ `diff --stat` 与合线前逐字相同（12 文件 ＋656／−39）＋ 未跟踪件（`.scratch/`、tensa 对比文档）俱在**。❷ **合并树与分支树逐字一致**（tree `223a8f0`）⇒ ⇒ ⇒ 合线没带进任何别的东西。
⚠️ **台账**：本条占 **U+3CD7（㳗）**；⚠️ **取号纪律**：家族水位已上移到 **U+3CD0**（宠物窗口那一刀占的）⇒ ⇒ 候选窗 **U+3CD1…U+3CD8**（8 枚）⇒ ⇒ **逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ 其中 **U+3CD8 已被占用**（兄弟工作树 `feat-auto-20261219-d661981e` 的 AGENTS.md）⇒ ⇒ 其余 **7 枚全双零** ⇒ ⇒ 取**最高**的一枚双零 ＝ **U+3CD7（㳗）**；⚠️ 落笔前 `--verify U+3CD7`（官方 `shadow/scripts/check-ledger-codepoint-take.mjs`，家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ 字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN（真空闲）**；同一遍的**负控**＝家族水位那一枚 U+3CD0 ⇒ 字形 15 ／ 码位串 16 ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）。
Updated 2026-12-18 (**「neuron 增加「删除本地已安装模型」这一面：删除由 neuron 执行、越界必拒、删掉什么报什么」** —— 而这一刀真正的收获：**「『零新增警告』这句话本身要问一句『采在哪棵树上』」**与**「本来就没装 ＝ 幂等成功，客户端可以安全重试」** —— 用户逐字（「neuron 提供删除已安装模型的接口…只删本地已下载的那一份…删了多少字节、删了哪些文件…越界或落位不在管理范围内时拒绝并报明确原因…删除后可用空间变化要可查，复用已有卷空间查询接口…契约闸新增判据覆盖删除必须由 neuron 执行／越界路径必须拒绝／未安装目标语义明确／删除后能报出字节数…按家族口径加变异探针…」）＋承「neuron 模型目录与下载」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（隔离工作树 `.worktrees/feat-model-delete-20261218`，分支 **`feat/model-delete-20261218`**（**新名** —— 上一刀那两条分支已被删、**不复用旧名**），基线 `main@fbd0edb`，**已合 main** —— 合并提交 `9dbab2f`（＝真合并 `--no-ff`，双亲 `fbd0edb`＋`706757a`）＋ `66c01f3`（＝双亲 `9dbab2f`＋`a3908ec`，带上既有时序假红的修复）＋**已推 origin/main**）**：**新增** `src/models/removal.rs`（删除面内核）、**改** `src/models/{mod,contract,handlers}.rs`、`src/server/mod.rs`、`scripts/check-model-catalog-contract.mjs`、`docs/reference|zh/reference/model-catalog-contract.md`（两版各加一整节「面四：删除契约面」）、`tests/model_catalog_contract.rs`。**未新增第三方依赖**｜**只加面、不改面**（既有 `DELETE /v1/models/{engine}/{id}` 一字未动）｜**权重不在仓内**（受管根 ＝ registry 的 `model_dirs`）。

**面四（删除面）两条路由**：`GET /v1/models/removal` ⇒ **契约描述面**（`contract=neuron.models.removal/1`、`performs_deletion="neuron"`、`not_installed_semantics="idempotent_success"`、受管根、安全规则、报告字段、空间面）；`POST /v1/models/delete` ⇒ **动作面**（请求 `{id, engine, target_dir}` 三选一）。

**三条承重不变量**：❶ **只删模型目录里的那一份**（权重 ＋ tokenizer／投影器等配套）⇒ ⇒ **注册面不动**（支持面照旧报这一枚，只是盘上事实那一列翻过去）｜❷ **删除前必须确认目标落在受管落位目录内** ⇒ ⇒ 越界／太浅／路径穿越／判不了 ⇒ ⇒ 一律**拒绝并带机器可读的 `param`**（`target_outside_managed_root`／`target_too_shallow`／`invalid_model_id`／`missing_target`／`target_not_a_directory`／`target_not_verifiable`）｜❸ **删完报出实际删掉了什么**（`bytes_deleted`／`file_count`／`files_deleted`／`free_bytes_before`／`free_bytes_after`／`reclaimed_bytes`）⇒ ⇒ 客户端不自己算、不自己列。

**语义（三种，没有第四种）**：`deleted`（HTTP 200）｜`not_installed`（**本来就没装 ⇒ ⇒ 幂等成功**：HTTP 200、`bytes_deleted=0`、`deleted=false` ⇒ ⇒ **客户端重试安全**）｜`partial`（**删到一半失败** ⇒ ⇒ HTTP 500 ＋ 如实报已删的那部分，**不许说成「删掉了」**）。

**空间面**：复用既有 `space::free_bytes_at`／`space::existing_bytes` ⇒ ⇒ **不许另写一套**（闸用「禁止出现 `GetDiskFreeSpaceExW`／`statvfs`／`f_bavail`」钉住）。

**读数（判据级 ＋ 承载级）**：契约测试 **20 passed / 0 failed**（上一刀 14 条 ＋ 本刀 6 条 HTTP 级：删除由 neuron 执行且报出字节 **13**／文件 **2**／目录消失｜未装＝幂等成功｜越界 400 且**目录外的文件一个字节都不动**｜id 里 `..` ⇒ `invalid_model_id`｜删除面自述 `performs_deletion`／`not_installed_semantics`｜**删掉盘上那一份后支持面照旧报这一枚**）｜整库 `cargo test --offline --locked --lib` ⇒ **1368 passed / 0 failed / 17 ignored**（基线 1362 ＋ 本刀 6 条单测）｜契约闸**绿**｜`--selftest` **25/25**（原 15 条仍全绿 ＋ 新 10 条变异探针：删除路由被删／删除动作被掏空／越界守卫被改名／未安装语义被删／字节数那一格被删／文档缺删除字段／**中文文档**缺删除字段／空间面另写一套／越界理由被改名／删除面版本被改）｜既有闸 `node scripts/perf-lint.mjs perf/neuron-perf.txt` ⇒ **ok**｜`cargo check --offline --locked --all-targets` ⇒ EXIT=**0**。

**★ 本刀自己踩的坑（这一格值得单记 ——「零新增」差点成了一句假话）**：第一版「删除面 warning 清单」**采在了错的树上** —— 采集脚本 `warn-inventory.ps1` 只把 `-Repo` 当**输出目录**、**从不切换 CWD** ⇒ ⇒ ⇒ 我在**主检出**上跑它 ⇒ ⇒ ⇒ 采到的根本不是删除面代码，而是**主检出的在飞面**（那 12 个在飞文件）⇒ ⇒ ⇒ 那 6 处「行号位移」（`src/accel.rs` +1 行、`src/llm/registry.rs` +49 行）**正是主检出在飞面的位移**，而「本刀零新增警告」这个结论是**假读数**。纠正办法：① 另起一棵**干净基线工作树**（`.worktrees/base-fbd0edb`，detached 于 `fbd0edb`）采真基线；② 在**删除面工作树**里采本刀；③ 逐行比对。**真读数是 1 条真新增**：`unused_variables | src\models\removal.rs:200 | unused variable: root` —— 那是我自己代码里的死绑定（`chosen` 里那个 `root` 随即被 `locate_in_roots` 的解构**遮蔽**、从未被读）⇒ ⇒ ⇒ 改成 `chosen` 只存路径、`root` 一律由 `locate_in_roots` 重新解析 ⇒ ⇒ ⇒ **修后两份清单逐行相同（lib 32/32、lib+tests 91 raw/68 uniq，diff=0）**。⚠️ **纪律**：**每一条「零新增」都要问一句「采在哪棵树上」** —— 读数本身也是会骗人的。

**⚠️ 本刀的诚实边界**：❶ **本刀的删除读数是「承载级」不是「真机级」** —— 判据走的是真路由 ＋ 真处理器 ＋ **真删盘**（临时目录里的假权重），但**没有对真机上真装着的模型跑过一次端到端删除** ⇒ ⇒ 真机那一格仍欠。❷ **arm64 Android 档仍一条读数没有**（本机只接着 ARMv7 设备，按约定不动）。❸ **源回退成功路径仍没跑成**（hf-mirror 持续 HTTP 429 ＋ huggingface.co 本机不可达）⇒ ⇒ 验到的仍是**拒绝理由**，不是「退到第二个源并下完」。❹ **CLI 兜底腿的摘要校验仍只到代码级**（本机没装 modelscope CLI）。❺ **下载中把卷写满**仍未实跑（`failure_kind=insufficient_disk_space` 的代码路径在、读数没有）。❻ **旧件在盘按两份算**仍未实跑（`copies_for` 在代码与单测里）。❼ **本刀新增的一条边界**：删除面**只认受管根**（registry 的 `model_dirs`）⇒ ⇒ 若下载面允许自选落位根，落在**非受管根**的那一份**删不了**（会被 `target_outside_managed_root` 拒绝）—— 这是「管理范围」的定义带来的**真实边界**，不是缺陷，但必须写明（客户端会撞上）。❽ **客户端切换（Flutter／React 改用这两面）仍未派** —— 本刀只把契约写到两端能直接照着实现。❾ **已合 main**（合并提交 `9dbab2f` ＋ `66c01f3`）＋ **已推 origin/main**（推后独立读回远端 sha／tree 与本地逐字一致）。

**★ 合线与贴回（2026-12-18 补记）**：

❶ **主检出那 12 个在飞文件**（别的会话的「按腿定价 ＋ 预算 ＋ MemAvailable 活读」那一组）先落 **wip 分支 `keep/wip-neuron-main-20261218-del` @ `028c28f`** 保全（另存补丁 49,585 B ＋ 12 件**原始字节**备份 ＋ `.scratch` 118 件 SHA-256 指纹 ⇒ ⇒ **三备份**），合线后用 `git apply --3way` **原样贴回**（12/12 cleanly、冲突标记 0）⇒ ⇒ **11 个非重叠文件逐字节一致**（5 个直接一致 ＋ 6 个只差行尾 ⇒ 已还原成备份的原始字节）｜重叠那一处（`src/models/handlers.rs`）按**双向 patch-id** 验收：方向 A（在飞增量逐字存活）与方向 B（删除面那一侧也没被覆盖掉）**都 MATCH=True** ＋ 内容抽查两侧标记都在 ⇒ ⇒ 贴回后的 `git diff --stat` 与合线前**逐字相同**（12 文件 ＋656／−39）。

❷ **合线复跑抓到 7 条红 ⇒ ⇒ 是既有的时序假红**（`src/models/puller.rs` 的测试用「固定睡 200/300 ms ⇒ ⇒ 立刻断言终态」来等后台任务 ⇒ ⇒ **机器一忙就不够** ⇒ ⇒ ⇒ 断言没错，是等待方式在赌运气）⇒ ⇒ ⇒ 本刀**没碰那个文件** ⇒ ⇒ ⇒ 已在隔离工作树上把那 **10 处赛跑点**改成**轮询到终态**（新增 `wait_terminal` 助手，10 ms 一步、上限 10 s ⇒ ⇒ **断言的强度一点没降**）⇒ ⇒ ⇒ 提交 `a3908ec` ＋ 合并提交 `66c01f3` ⇒ ⇒ ⇒ **puller 连压 10 轮全绿 ／ 整库 lib 连跑 3 轮全绿**。

❸ **同口径读数三态**（同一台机、同一命令、同一 target 目录）：**合并前** `main@fbd0edb` 干净态（warning lib **32/32**、lib+tests **91 raw/68 uniq**；契约 **14**；lib **1362**；闸绿／**15-15**／perf ok）→ **合并后** 干净态（warning **32/32**、**91 raw/68 uniq**；契约 **20**；lib **1368**；闸绿／**25-25**／perf ok）→ **贴回在飞面后的最终工作树**（warning **32/32**、**91 raw/68 uniq**；契约 **20**；lib **1376** ×3 轮；闸绿／**25-25**／perf ok）⇒ ⇒ ⇒ **三态 warning 同数 ⇒ 合并零新增警告；新增红 0 条**。

❹ ⚠️ **合线时的圈号不需要改**：合线后家族水位仍是 **U+3C9B** ⇒ ⇒ 本刀占的那一枚 **U+3CA3** 在水位**之上**（候选窗里最高的一枚）⇒ ⇒ ⇒ 且 `--verify` 的命中面**只有本条自己**（主检出 ＋ 隔离工作树两份）⇒ ⇒ ⇒ 唯一性成立 ⇒ ⇒ ⇒ **不改号**。
⚠️ **台账**：本条占 **U+3CA3（㲣）**；⚠️ **取号纪律**：家族水位之上的候选窗 **8 枚逐枚双查**（字形 ＋ 码位串，禁正则、字面 split 计数）⇒ ⇒ 其中 **最低的那一枚已被占用**（码位串命中 60 处）⇒ ⇒ 其余 **7 枚全双零** ⇒ ⇒ 取**最高**的一枚双零；⚠️ 落笔前 `--verify`（官方 `shadow/scripts/check-ledger-codepoint-take.mjs`，家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ 字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN（真空闲）**；同一遍的**负控**＝家族水位那一枚 ⇒ 字形 20 ／ 码位串 10 ⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）｜⚠️ **正文不写别的裸号当候选**（写出来＝占号）。

Updated 2026-12-17 (**「neuron 成为模型目录与下载的唯一来源：两张面（支持面／可得面）＋下载落到 neuron ＋进度／源选择／空间判据三件补齐」** —— 而这一刀真正的收获：**「推荐开销这三个数只有同类真机实测算数」与「一个字节都还没写、就先问目标卷还剩多少」** —— 用户逐字（「让 neuron 成为模型目录与下载的唯一来源…下载前必须查目标落位路径所在卷的可用空间…空间不够就拒绝并报需要多少／现在多少／缺多少…Windows 与 Android 可用空间 API 语义分别写清并各自实测读数…」）＋承「neuron 模型支持面」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（隔离工作树 `feat/model-catalog-20261217`，基线 `b368e55`＝main；**已合 main** —— 合并提交 `e414d82`（双亲 `b368e55`＋`2504ba0`，`--no-ff` 真合并、零冲突；合并树与分支 tip 的树逐字一致）**：**新增** `src/models/space.rs`（空间判据）、`src/models/resources.rs`（实测资源档 ＋ 档位清单）、`src/models/contract.rs`（三张面的机器可读契约）、`scripts/check-model-catalog-contract.mjs`（契约闸 ＋ 自检）、`scripts/build-resource-profiles.mjs`（实测表生成器）、`scripts/measure-model-resources.ps1`（实测脚本）、`scripts/probe-model-download.ps1`（下载链实跑探针）、`models/resources/`（表 ＋ 规格 ＋ **原始读数留档**）、`tests/model_catalog_contract.rs`（14 条判据）、`docs/reference|zh/reference/{model-catalog-contract,resource-measurements}.md`（两版）；**改** `src/models/{mod,handlers,job,jobs_store,puller,plan,source,modelscope,huggingface,catalog,supported,resumable}.rs`、`src/server/mod.rs`、`Cargo.toml`（windows-sys 的 FileSystem feature ＋ libc 目标扩到 android）、`docs/.vitepress/config.ts`。**未新增第三方依赖**（只用既有依赖 ＋ std）｜**权重不在仓内**（`%USERPROFILE%\.neuron\models\`）｜**只加面、不改面**（`/v1/models` 的处理器与字段一字未动）。

**两张面（真起服务读数）**：`GET /v1/models/supported` ⇒ **61 条**；`GET /v1/models/available` ⇒ **54 条**（**50 条可下载 ＋ 11 条不可下载**）；**老面 `GET /v1/models` 仍是 58 条、字段一字未改** ⇒ ⇒ ⇒ 兼容策略成立（只加面不改面）。支持面里 **OCR 显式出现**：`ocr/ppocrv5-mobile` 带 `downloadable=false` ＋ `runtime_only_reason`（det ＋ rec ＋ dict 住在 **3 个上游仓**，要 `cargo run --release --example prep_onnx_refactor -- --tool ppocr` 改写图）⇒ ⇒ ⇒ 不可下载**写明了原因**，不是缺席。可得面每条目带 `download.space_check`（余量 512 MiB 常量、`needed×copies+margin` 公式、查哪个卷、两端 API、拒发规则）、`resources[]`（实测档）、`measured_tiers`／`unmeasured_tiers`（**没测的那一档显式列出来**）。源面 `GET /v1/models/sources?model_id=qwen3-0.6b&engine=llm` ⇒ **3 个候选源**按优先级排（modelscope 1／hf-mirror 2／huggingface 3）＋ 每个源**各自**的 `reachable` ＋ `reason` ＋ **逐文件 sha256**（modelscope 那条 11 份文件逐份带摘要）。

**实测资源档（只认同类真机实测）**：表里 **14 条**（CPU 10 ＋ GPU 4），机器＝AMD Ryzen 5 5600X／16 GiB／RTX 3090 24,576 MiB／Win11 10.0.26300／CUDA 13.4。**CPU**：qwen3-0.6b bf16 常驻 2,405,478,400 B；qwen2.5-0.5b f32 2,991,943,680／bf16 1,645,531,136；minicpm5-1b f32 4,951,683,072／bf16 4,332,613,632；minicpm5-2b bf16 5,674,246,144；bge-base-en-v1.5 887,115,776；e5-base-v2 887,009,280；gte-base 674,852,864；all-minilm-l6-v2 196,169,728。**GPU（f16）**：qwen3-0.6b 显存 1,641,590,784／qwen2.5-0.5b 1,406,709,760／minicpm5-1b 2,748,895,232／minicpm5-2b 5,735,264,256。**GPU 档的 embedding 四条被纪律剔掉**（candle 的 embedding 腿恒落 CPU ⇒ 显存读数只有 236,470,272 B 的 CUDA 上下文 ⇒ **那不是 GPU 读数**）⇒ ⇒ ⇒ 宁缺勿假。**每条都带出处**（机器／OS／内存／显卡／后端／量化／加速档／日期／墙钟秒 ＋ 文档锚点）⇒ ⇒ ⇒ 客户端拿到的每一个数都能追到原始读数；**原始读数本身也留档在仓里**（`models/resources/readings/`）⇒ ⇒ ⇒ 表可复算（`node scripts/build-resource-profiles.mjs … --inject`）。

**★ 本刀修掉的一个「假读数」源头（这一格值得单记）**：测量脚本在 **warmup 一返回就把采样器杀掉** ⇒ ⇒ ⇒ 加载慢的模型（LLM 十几秒）能蹭到加载之后那一拍，加载快的（embedding 0.4–2.5 s）**峰值整个漏掉** ⇒ ⇒ ⇒ 量出来的是「加载之前」的基线 ⇒ ⇒ ⇒ 实测同一份权重：**批量量成 36 MB，而直连 POST 是 837 MB（差 23 倍）** ⇒ ⇒ ⇒ 全是假的。**修法**：① 内存峰值**直接问进程**的 `PeakWorkingSet64`（它本来就是进程一生的高水位，漏不掉）；② warmup 之后**再等采样器落两拍**才收（显存那一格靠它）。修后 e5-base-v2 量成 **887,009,280 B**，与手验的 887,115,776 B 逐字吻合 ⇒ ⇒ ⇒ 另加一条纪律：「常驻峰值不到权重体积一半 ⇒ 剔掉」。**这一刀之前的读数全部作废、全部重测**。

**下载链（最终二进制实跑）**：① **空间不足 ⇒ HTTP 400**（正文逐字：`insufficient disk space: need 2056080155 B (1519209243 B for the download + 536870912 B safety margin), free 117407744 B on Volume{83fafa3d-ae17-4ec9-9d1c-92d8b769f606}, short by 1938672411 B`，`param="disk_space"`）⇒ ⇒ ⇒ **需要多少／现在多少／缺多少三个数都在**。② **空间充足 ⇒ 202**（`space_precheck.verdict=sufficient`，need 2,056,080,155 ／ free 789,801,426,944 on C:／`target_path` 一并回报）。③ **真下载**（魔搭 `Qwen/Qwen3-0.6B`）⇒ **1,519,209,873 B ／ 146.7 s ／ `source_used=modelscope`** ⇒ ⇒ ⇒ 落位 **11 份文件**、**逐份 sha256 与本地实算逐字一致（11/11）**、每份 `verified=true` ⇒ ⇒ ⇒ 下完 `POST /v1/chat/completions` **出中文答案**（下载→落位→注册→服务整条链通）。④ **指定源不可达 ⇒ 任务失败且 `failure_kind=source_unavailable`**（**不偷换**）。⑤ **auto 回退**：本机 **拿不到成功样本**（hf-mirror 持续 **HTTP 429**、huggingface.co **本机不可达**）⇒ ⇒ ⇒ 验到的是**回退的拒绝理由逐字回报**（`modelscope: model not found: …; hf-mirror: … (HTTP 429 …); huggingface: failed to fetch tree: …`）。

**本刀顺手补上的两个真洞（都是实跑暴露的）**：❶ **「一个源都探不通」那条失败路径没打 `failure_kind`** ⇒ ⇒ ⇒ 客户端分不出「没源」与「网络失败」⇒ ⇒ ⇒ 已补 ＋ 闸钉住。❷ **逐文件摘要从头到尾没人报**（校验**本来就在跑**，`execute_plan` 里对不上就**删文件 ＋ 响亮失败**，但进度事件不带摘要 ⇒ ⇒ ⇒ 落盘清单是空的）⇒ ⇒ ⇒ 已让「**验过之后**」才报摘要（对不上时不报 ⇒ ⇒ ⇒ 那一行永远是「没校验」）⇒ ⇒ ⇒ **CLI 兜底那条腿也补上校验**（CLI 自己不验 ⇒ ⇒ 不验＝坏字节照样落盘）。

**闸与测试**：`node scripts/check-model-catalog-contract.mjs` ⇒ **绿**；`--selftest` ⇒ **15/15 全按预期判色**（含「文档缺字段」「**中文文档缺字段**」「路由被删」「空间余量常量被改名」「空间不足不再拒绝」「**进度事件不报摘要**」「**源不可达不分类**」）；`cargo check --offline --locked --all-targets` ⇒ EXIT=**0**，**lib 32 条 warning ＝台账基线同档同数 ⇒ 无新增**（manifest 1 条 `package.homepage` 是既有基线）；`cargo test --offline --locked --test model_catalog_contract` ⇒ **14 passed / 0 failed**；整库 `cargo test --offline --locked --lib` ⇒ **1362 passed / 0 failed / 17 ignored**，**连跑 3 遍全绿**；既有闸 `node scripts/perf-lint.mjs perf/neuron-perf.txt` ⇒ **ok（无回归）**。⚠ **整库测试这一轮抓到三件事**：① 本刀新加的空间判据单测**期望值没跟上余量**（「空闲 10 KB 就算够」在 512 MiB 余量下不再成立）⇒ ⇒ 已改，并补上「余量本身要占位」这一格；② 「点名一个**没注册**的源」应当**同步回错**，而「注册了但探不通」才是**异步失败**（归 `source_unavailable`）⇒ ⇒ 两者不许混，已修；③ 一条**既有的时序脆弱**测试（`the_progress_numbers_hold_their_invariants`：假源瞬秒发完 ⇒ 用时 0 ms ⇒ 「速度」本就无定义 ⇒ 5 遍里红 3 遍）⇒ ⇒ 已让假源花 5 ms，并补上「用时为 0 ⇒ 速度为空而不是 0」那一格。⚠ **闸的这一刀自己也变强了**：判据从「只看 json! 的键」扩到 **① 可得面的实测档字段（来自 resources.rs 的结构体）② 两版文档都要齐**（照中文版实现的那一端客户端也会踩空）③ 路由要**带引号**地找（原来 `"/v1/models/available_typo"` 里仍**含有**那个子串 ⇒ 路由改坏了闸不红）④ 摘要那一格三件事各有判据 ⇒ ⇒ ⇒ 自检里原先 4 个用例一直在**借基线违规凑数**，表填上后露馅 ⇒ ⇒ ⇒ 逐个改到**真能判红**。⚠ **收尾复跑时又抓到一条本刀新引入的警告**：`src/models/contract.rs` 测试模块里的 `use crate::config::NeuronConfig;` 未用 ⇒ ⇒ ⇒ 它**只在 `--lib --tests` 档显形**，而前面只数了 lib 档的 32 条 ⇒ ⇒ ⇒ 这一档漏数了。已删，并按 `cargo check --lib --tests --message-format json` **逐条对齐主检出基线**：worktree **68 条** ／ main **68 条**、**两边逐条相同、零差异**（主检出的在途改动只造成行号位移，不是新警告）⇒ ⇒ ⇒ 现在 **lib 档 32 条、lib-test 档 68 条，两档都与基线同数 ⇒ 零新增**。

**合线那一刀（2026-12-18）的读数**：合并提交 **`e414d82`**（双亲 `b368e55`＋`2504ba0`，`--no-ff` 真合并、零冲突；合并树＝分支 tip 的树 ⇒ ⇒ 38 文件 ＋7,663／−84）｜⚠️ **主检出的在飞面先保全再贴回** —— 合线前主检出有 **12 个**在飞文件（`src/accel.rs`／`accel_tests.rs`／`llm/{mod,registry}.rs`／`models/{catalog,handlers,resumable}.rs`／`scheduler/{mem_probe,mod,profile}.rs`／`server/{dispatch,state}.rs`）⇒ ⇒ **归属结论：与本刀是两件事**（那一组是「按腿的物化规则定价 ＋ 预算＝min(总量×0.8, 现在可用)」；本刀是「目录与下载落到 neuron」）⇒ ⇒ 落 wip 分支 **`keep/wip-neuron-main-20261218`（`8dfe1f8`）** 原样留存、合线后原样贴回 ⇒ ⇒ **验收：9 个非重叠文件 raw SHA-256 逐字节一致（9/9）＋ 3 个重叠文件双向 patch-id 一致**（`catalog.rs`／`handlers.rs`／`resumable.rs` 三处**两侧的补丁都逐字存活**）｜**合并前后同口径闸读数**（同一台机、同一命令）：合并前（`main@b368e55` 干净态）lib **32** ／ lib-test **68** 条 warning、`cargo test --offline --locked --lib` **1341 passed / 0 failed / 17 ignored**；合并后（合并提交干净态）lib **32** ／ lib-test **68**（**零新增**）、lib 档 **1362 passed / 0 failed / 17 ignored**、`cargo test --offline --locked --test model_catalog_contract` **14 passed**、契约闸**绿**、`--selftest` **15/15**、既有闸 `node scripts/perf-lint.mjs perf/neuron-perf.txt` **ok**；贴回在飞面后的最终工作树：lib 档 **1370 passed / 0 failed / 17 ignored**（＋8 ＝ 在飞那一组的新增判据）、契约闸**绿**、`--selftest` **15/15**、契约测试 **14 passed**、perf-lint **ok** ⇒ ⇒ ⇒ **三个口径全绿，新增红 0 条**。

⚠ **本刀的诚实边界**：❶ **arm64 Android 档一条读数都没有** —— 本机只接着 `LX04`（ARMv7）且按约定**不动** ⇒ ⇒ ⇒ 那一档全部显式标「未实测」＋ 文档里列出补测机型；`statvfs` 的 `f_bavail × f_frsize` 语义是**照代码写的，不是照真机写的**。❷ **「回退成功」那一格没跑成**（hf-mirror 429 ＋ huggingface.co 本机不可达）⇒ ⇒ ⇒ 验到的是**拒绝理由**与**指定源不偷换**，不是「退到第二个源并下完」。❸ **CLI 兜底腿的摘要校验是代码级、本机未实跑**（这台机器没装 modelscope CLI ⇒ 走的是 HTTP 腿；HTTP 腿的校验是实跑过的）。❹ **「下载中把卷写满 ⇒ 中途失败」那一格未实跑**（要制造那个场景得先把卷塞满）⇒ ⇒ ⇒ 代码路径在（`failure_kind=insufficient_disk_space`），读数没有。❺ **「旧件在盘上 ⇒ 按两份算」那一格未实跑**（要在同一目录连下两次同一枚模型）⇒ ⇒ ⇒ 代码与单测在（`copies_for`）。❻ **客户端切换（Flutter／React 改用这两面）是下一刀** —— 本刀只把契约写到两端能直接照着实现。❼ **已合 main**（合并提交 `e414d82`；双亲 `b368e55`＋`2504ba0`；`--no-ff` 真合并、零冲突；合并树＝分支 tip 的树）｜**推远端**：随本笔一并推 `origin/main`（推后独立读回远端 sha 与 tree，见本刀报告）。❽ **台账**：本条占 **U+3C94（㲔）**；⚠️ **这一枚是合线时改过的号** —— 分支上落笔时取的是**当时**水位之上的另一枚 ⇒ ⇒ **合进 main 时 main 的水位已经上移** ⇒ ⇒ 那一枚落到了水位之下 ⇒ ⇒ 按台账纪律**改成水位之上的合法码位** ⇒ ⇒ 候选窗＝main 水位（**U+3C8C（㲌）**）**之上那 8 枚**（官方 `--next` 清单，`LEDGER_FAMILY_ROOT=C:\Projects\iBLOC`）⇒ ⇒ **逐枚双查（字形 ＋ 码位串）** ⇒ ⇒ 其中 **1 枚已被占**（码位串命中 **23**）⇒ ⇒ 其余 **7 枚全双零** ⇒ ⇒ 取**最高**的一枚双零 ＝ **U+3C94（㲔）** ⇒ ⇒ 落笔前 `--verify U+3C94`（官方 `shadow/scripts/check-ledger-codepoint-take.mjs`，家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ 字形 **0** ／ 码位串 **0** ⇒ ⇒ **CLEAN（真空闲）**；同一遍的负控＝main 上已占的那一枚（**U+3C8C（㲌）字形 24 ／ 串 12**）⇒ ⇒ ⇒ 扫描器**不是恒零的假读数** ✔ ｜⚠️ 取号纪律：候选窗口内**逐枚双查**，取**最高**的一枚双零（占用即占号，预留也算）｜⚠️ **本条不写别的裸号当候选**（写出来＝占号）｜⚠️ **字形由码位算出**（`String.fromCodePoint`），不凭手打 ⇒ ⇒ ⇒ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）。

Updated 2026-12-14 (**「MiniCPM5-15B-A2.5B（用户说的『15B A2B』）在 neuron 的判定：llamacpp 腿加载即失败、candle 腿显式拒 MoE、mistral.rs/MNN/LiteRT 三腿都没有这个架构；而 llama.cpp 原生三层（mmap 冷层＋n_gpu_layers＋moe_cache）在 GGUF 布局上**成立**——专家是每层每投影**一个** 3 维融合张量，但每个专家在本层内是一段**连续 1.945 MiB**」** —— 而这一刀真正的收获：**「『neuron 不支持』和『llama.cpp 不支持』是两件事；这一格差的是**钉版**，而第三档（热专家进显存）差的是**绑定层没开字段**」** —— 用户逐字（「neuron 模型支持面…主线必须按 llama.cpp 这条腿做实做深…llama.cpp 自带能力能否直接充当 SSD＋内存＋显存三层驻留…neuron 的 llamacpp 后端今天怎么取权重」）＋ 承「neuron 模型支持面」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（本刀**只取证与判定**：产品代码一行未改，全部在隔离工作树 `feat/minicpm5-15b-audit-20261214`，**基线 `26e7138`（已 rebase 到 main@26e7138）**）**：① 上游型号事实一手取证（config.json 逐字段／模型卡／HF+ModelScope 仓清单）；② neuron 五腿支持度判定（文件:行）；③ llama.cpp 腿做深（上游 arch 注册／转换器／专家布局／三层机制）；④ **GGUF 头一手解析**（自写解析器）；⑤ **钉版引擎实跑**复现加载失败；⑥ **上游 b12847 实跑**（CLI ＋ HTTP server）；⑦ 本文件这一条台账。**未新增第三方依赖**｜**未下载 4B/8B 等其它量化件**（只取官方 Q4_K_M 9,115,883,936 B）｜**权重不在仓内**（`%USERPROFILE%\.neuron\models\llamacpp\minicpm5-15b-a2.5b-q4km\model.gguf`）｜**未合并 main、未推远端**。

**上游型号事实**：**MiniCPM5-15B-A2.5B**（openbmb，2026-12-03/04 发布）＝ MoE，**15.0B 总参／2.5B 激活**，28 层（layer0 稠密 MLP、1–27 MoE），**160 路由专家＋1 共享专家／每 token 选 16**，hidden 2048／32 heads／2 KV heads／head_dim 128，524,288 上下文，rope_theta 5e6，**Apache-2.0**；上游部署文档：`minicpm5_moe` 自 llama.cpp **PR #32644（2026-11-29 合并）**起支持，需 **build b12847 或更新**（v1.1.0 等早期 release **不含**）；官方 GGUF 仓无 **mmproj** ⇒ 纯文本、**mtmd 不适用**。

**neuron 侧判定（全部代码级＋一条实测）**：**llamacpp＝不支持（架构缺失）**｜**candle＝不支持（显式拒 MoE，`src/llm/candle_arch.rs:283-296`）**｜**mistral.rs 0.9.5＝不支持**（`normal_loaders.rs:401` 无 minicpm5_moe）｜**MNN 3.6.2＝不支持**（`llmconfig.hpp` 零 minicpm）｜**LiteRT＝不支持**（注册表只有 gemma3-1b／phi-4-mini／qwen2.5-1.5b）｜ORT 不承担 LLM｜**登记面缺 15B 变体**（`src/models/supported.rs:147/149` 只有 1B/2B）。⇒ **今天 neuron 没有一条腿能跑它**，差的是**引擎层没有这个架构**，不是登记问题。

**实跑读数（真权重）**：
① **钉版引擎（neuron 内嵌的那一份：llama-cpp-sys-2 rev 70cd1fd／llama.cpp commit b1b770d90）**——本机用该源码编出 llama-cli ⇒ 加载同一份 GGUF ⇒ `llama_model_load: error loading model: unknown model architecture: 'minicpm5_moe'`，**EXIT=1**。
② **neuron server 腿（llamacpp，真实起服务＋真实发请求）**——`GET /health` → **200**；`GET /v1/models` → **200**（目录里**没有**这个模型条目，只有 1B/2B）；`POST /v1/chat/completions`（model＝GGUF 全路径）→ **HTTP 500**，正文 `{"error":{"type":"engine_execution_error","message":"... LlamaCppLlmRuntime load failed: not_initialized: llama.cpp model load failed for ...: null result from llama cpp"}}`，服务端 stderr 逐条打印 GGUF 的 KV（`expert_count=160`、`expert_used_count=16`、`expert_shared_count=1`、`expert_feed_forward_length=512`、`leading_dense_block_count=1`、`expert_weights_scale=3.66`）后落在 **`unknown model architecture: 'minicpm5_moe'`**。
③ **上游 b12847（源码 tarball 自编）实跑** —— **GPU 档（CUDA 13.4，sm_86，RTX 3090）**：`-ngl 99` ⇒ nvidia-smi **显存 10,422 MiB**、装载 **~15 s**、`POST /v1/chat/completions` **HTTP 200**、答案原文与 CPU 档**逐字一致**、timings **prompt 65.23 t/s｜generation 147.57 t/s**（total 731 ms / 90 tokens）；**CPU 档**——CLI：`ftype Q4_K - Medium`、modalities text、**能出中文答案**（思考链＋回答）；**Prompt 3.1 t/s｜Generation 2.9 t/s**（CPU，暖页缓存）；server：加载完成 **53.48 s**（8.49 GiB 从 SSD 走 mmap，n_threads=6，n_slots=4，n_ctx_slot=2048，kv_unified）＋ `POST /v1/chat/completions` → **HTTP 200**，答案原文 **「我是 MiniCPM 系列模型，由面壁智能（ModelBest）和 OpenBMB 开源社区开发。」**，另有 `reasoning_content`（hybrid thinking），usage prompt 15／completion 75；该次 timings **prompt 1.82 t/s｜generation 0.28 t/s**（**并发构建把内存压到 1–2 GiB 空闲** ⇒ 这是悲观值）。
④ **GGUF 头一手解析（本机自写解析器）**——GGUF v3／418 张量／46 KV；张量字节 **9,110,733,696 B（8.485 GiB）**，文件 9,115,883,936 B；**专家张量 81 个**（27 个 MoE 层 × 3 投影，`blk.N.ffn_{gate,up,down}_exps.weight`，dims `[512,2048,160]`／`[2048,512,160]`，**第 3 维＝160**）＝ **8,206,417,920 B（7.643 GiB，占 90.1%）**；每层专家 **311.25 MiB**（down 走 Q6_K 的 12 层）／**270.00 MiB**（down 走 Q4_K 的 15 层）；**每个专家在本层内是一段连续 2,039,808 B ≈ 1.945 MiB**（gate 589,824＋up 589,824＋down 860,160）⇒ **专家级分页在文件布局上成立**；**冷读上限 840.4 MiB/token**（16 专家 × 27 层 × 1.945 MiB）；KV **28 KiB/token**（f16）／**14 KiB/token**（q8_0）。
⑤ **上游落点（b12847 源码 tarball 实读）**——`src/llama-arch.h:133`（枚举）、`src/llama-arch.cpp:129`（名映射）、`src/llama-model.cpp:304-305`（`case LLM_ARCH_MINICPM5_MOE: return new llama_model_minicpm5_moe(params);`）、`src/models/models.h:2314-2315`（类）、`src/models/minicpm5-moe.cpp`（实现）、`include/llama.h:338/409/410`（`n_gpu_layers`／`moe_cache_size`／`moe_cache_cpu_share`）、**`conversion/minicpm.py:64/66/107`（转换器注册 ＋ `torch.stack` 把 160 个专家融成 3 维张量 ⇒ 与本机解析逐字互证）**。
⑥ **钉版落点（本地 checkout 实读）**——**`src/llama-arch.h:63-64` 只有 MINICPM／MINICPM3，无 MINICPM5_MOE**；`include/llama.h:399-400` **有** `moe_cache_size`／`moe_cache_cpu_share`；`src/llama-moe-cache.cpp:290`（取融合的 `ffn_*_exps`）、`:412/415/418`（硬前提：要有 GPU／不支持 TP／必须 MoE）、`:421`（**只缓存专家整层留在 host 内存的层**）、`:554-555`（bank 按专家槽位建 ＋ `nb[2]` 断言）—— ⇒ **机制本身吃的就是这个融合布局**；但 `llama-cpp-2/src` 全目录 grep `moe_cache` **零命中** ⇒ **安全绑定层不暴露这两个字段**（neuron 自己的注释 `src/llm/llamacpp_runtime.rs:174-181` 写明「safe binding 侧不可写」）。
⑦ **neuron 的 llamacpp 今天怎么取权重**——**不自行控制 mmap**（全仓不设 `use_mmap`/`use_mlock` ⇒ 走 llama.cpp 默认 `load_mode=AUTO→MMAP`）；`LlamaModel::load_from_file`（`llamacpp_runtime.rs:236-242`）；层按 `n_gpu_layers`（`:162`、`:1318-1330`），专家用 `add_cpu_moe_override()` 钉 CPU（**等价上游 `--cpu-moe`**，`:209-213`）；GGUF 定位 `:1470-1515`（`:1500` 遍历 `$NEURON_MODEL_DIRS/{llamacpp,candle}/<id>/`）。

**判定（三层驻留适配）**：**「llama.cpp 原生三层」与 neuron 仓内 `src/placement/` 是两条不同的腿**——后者是 neuron 自研、**只覆盖 Qwen2 家族稠密**、按 safetensors 头派生字节区间、**不经过 llama.cpp**；前者由 llama.cpp 自己的 mmap/lazy-load/`n_gpu_layers`/`moe_cache` 提供，**与 placement 模块零代码耦合**。**桌面（估算，基于 ④ 的实测字节账）**：权重 8.485 GiB（专家占 90.1%）⇒ **24／16／12 GiB 显存档都能全量下放**（24 GiB 档余 ≈13 GiB，KV 8k ctx f16 ＝224 MiB）；8 GiB 档要部分下放（`-ngl 20`）或 `--cpu-moe`；≤6 GiB 只能 CPU＋mmap。**手机**：llama.cpp **不进产品链**（手机走 bench 侧独立 neuron 实例）；**expert 级 SSD 预取不照抄**（前提是 NVMe；且本次实测冷读上限 **840.4 MiB/token** ⇒ 按 1 GB/s 的 UFS 也要 ≈0.84 s/token 的纯读）⇒ 手机端本模型**不成立**。**稠密与稀疏分开**：稠密路（`src/placement/`）已落地、可继续做手机腿分层（8–12 人日）；稀疏路优先用 llama.cpp 的 `moe_cache`（RAM↔VRAM 两档），**不**自造 SSD 预取（12–18 人日，且只桌面）。

⚠ **本刀的诚实边界**：❶ **CUDA 档已实跑，但只有四个采样点** —— 上游 b12847 ＋ CUDA 13.4（sm_86）自编 ⇒ 实测四档：`-ngl 99` ⇒ **显存 10,422 MiB ／ 装载 ~15 s ／ 生成 147.57 t/s**；`-ngl 99 --cpu-moe`（**＝neuron 今天的机制**）⇒ **2,636 MiB ／ 6.3 s ／ 6.06 t/s**；`-ngl 20` ⇒ **7,930 MiB ／ 12.2 s ／ 18.03 t/s**；`-ngl 0` ⇒ **6.95 t/s**（四档答案逐字一致）⇒ **16/12/8/6 GiB 档的结论是从这四个点推的，不是逐档实跑**；❷ **tok/s 受宿主资源影响** —— 本机并发会话在跑多个 cargo 构建，**空闲内存一度只剩 0.46–0.78 GiB** ⇒ 同一份权重同一句 prompt，**CPU 档**在「内存被压到 1–2 GiB 空闲」时 **0.28 t/s**、内存充裕时 **6.95 t/s**，**差 25 倍**；暖页缓存 CLI 档 2.9 t/s ⇒ **CPU 读数只在「内存充裕」条件下可比**；❸ **社区量化件档位（AtomicChat／bitlamas）是搜索层证据**，未逐个核对文件清单与 sha256；❹ **`moe_cache` 的行为（CRF/LRU/零槽/专家槽位）读自钉版源码，未在真机上实跑**（钉版无该模型 ⇒ 跑不了）；❺ **一处判断被本刀自己推翻并更正** —— 「上游转换器不认 MiniCPM」是**误判**（根文件 `convert_hf_to_gguf.py` 字面 grep 零命中，但转换实现已搬到 `conversion/` 包，`conversion/minicpm.py:64` 注册了 `MiniCPM5MoEForCausalLM`）⇒ **上游自转是可行的**（官方那份 GGUF 仍是 OpenBMB 内部流水线产出）；❻ **上游行号全部按源码 tarball 实读** —— 先前用 `web_fetch` 的偏移推断**实测差 2 行**（135/131/306 vs 真值 133/129/304），已全部弃用；❼ **构建面（本机环境，非 neuron 产品缺陷）** —— VS 自带 cmake 4.2 的 `Modules/CMakeDetermineCompilerId.cmake` **缺失** ⇒ 须用 winget cmake 4.4.4＋Ninja＋显式 `CMAKE=` 才能绕开；且 `target/` 里 11-28 那轮残留的 **VS 生成器 CMakeCache**（`CMAKE_ROOT` 指向残缺 cmake-4.2）会让后续 configure 直接失败 ⇒ 换 `CARGO_TARGET_DIR` 才过；❽ **未合 main、未推远端**（合并由主对话核对后执行）；❾ **台账**：本条占 **U+3B83（㮃）**；⚠ **换号过一次（撞号复核拦下的）** —— 起初取的 **U+3B7C（㭼）**，落笔前用官方闸复跑时**发现它已被 Ming3 那笔占用**（实测 **字形命中 4 ／ 码位串命中 20**，命中面里就含 `C:\Projects\iBLOC\neuron\AGENTS.md`）⇒ ⇒ **双占不落笔** ⇒ ⇒ 改到 **U+3B83**；取号按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3B83`（家族根 `C:\Projects\iBLOC`、Depth 7）**复跑输出原样**：「扫描面：家族根 C:\Projects\iBLOC（Depth 7）｜ 132 本 AGENTS.md ＋ 本仓三面（3 本 × 3 面）」／「负控：U+3B78（㭸）⇒ 字形命中 33 ／ 码位串命中 42 ⇒ ⇒ 扫描器**不是恒零的假读数** ✔」／「**U+3B83（㮃）⇒ 字形命中 0 ／ 码位串命中 0 ⇒ ⇒ CLEAN（真空闲）**」／「结论：1 枚候选，其中 0 枚**不可取** ⇒ ⇒ **落笔安全**（双零）」⇒ ⇒ **本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）。

Updated 2026-12-14 (**「Ming3「合成不终止」那一格收口：停止头本来就不触发（上游同款），而这一族真正的第二缺陷是 AudioVAE 从未加载权重 ⇒ 出白噪；本刀补上裁尾、墙钟闸与那一次权重加载」** —— 而这一刀真正的收获：**「登记面齐」与「运行时能出声」隔着一个没人接的权重加载** —— 用户逐字（「开始实现」→「合并主分支」）＋ 承「neuron 模型支持面」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（源在隔离工作树 `feat/diffusion-sampler-perf-20261213`；**已 rebase 到 main@39a33e7**（MiniCPM5 那一刀之后）⇒ ⇒ rebase **零冲突**（main 侧只动 AGENTS.md ＋20 行）⇒ ⇒ 本条是同一分支上的**第二个提交**（父＝采样器刀那一刀）｜**未合主线、未推远端**）**：① `src/tts/ming3/model.rs`（逐步 trace ＋ 潜变量导出 ＋ **墙钟闸** ＋ `generate` 返回三元组 `(latents, stopped, budget_hit)`）② `src/tts/ming3/runtime.rs`（`NEURON_MING3_MAX_STEPS`／`NEURON_MING3_TIME_BUDGET_SECS` 两个旋钮 ＋ **上游 `trim_trailing_silence` 的逐字移植** ＋ **AudioVAE 权重加载**）③ `src/tts/ming3/weights.rs`（新增 `load_ming3_audio_vae_into` ＋ 判据 `remap_loads_every_audio_vae_tensor`）④ `examples/ming3_smoke.rs`（一句不准确的注释订正）⑤ 本文件这一条。**未新增第三方依赖**｜**权重不在仓内**（`.local\ming3-ckpt\`：model.safetensors 2,959,055,504 B ＋ campplus.onnx 28,303,423 B ＋ config.json 4,754 B ＋ tokenizer.json 11,431,389 B）｜**未改客户端**。

**机理判定（这一格不是端口的 bug）**：外层 AR 循环 `for step in 0..budget`，`budget = max_decode_steps.min((MAX_CACHE_LEN − prompt_len)/patch_size)`（512 的静态 KV 缓存 ⇒ prompt_len=154 ⇒ **358 步**），停止头判据 `stop_prob > 0.5 && step > 3` ⇒ ⇒ **停止头不越过 0.5 就跑满预算**。**上游同配置 2×2 复跑**（PyTorch 2.11.0+cu128／RTX 3090／同权重／同句，零参考）：**四种零参考配置（IP×零说话人 358 步／IP×无说话人 367 步／TTS×无说话人 466 步／TTS×零说话人 457 步）`stop_prob` 一律 ≤ 0.0019、停止头一次都不触发** ⇒ ⇒ **这一族是上游同款**。上游自己的注释逐字写着「**the model keeps emitting near-silent frames after the utterance ends**」⇒ ⇒ **上游靠裁尾（`trim_trailing_silence`，默认开）把「话」交出去** ⇒ ⇒ 端口原来**不裁** ⇒ ⇒ 交出去的是「话 ＋ 一大截近乎静音的帧」。⇒ ⇒ **该补的是裁尾 ＋ 墙钟闸，不是改配置**（2×2 实测里 **IP＋零说话人本就是最短的**：28.60 s vs 36.50 s）⇒ ⇒ 端口现有配置不动。

**★ 第二缺陷（与「不终止」不是同一件事）：AudioVAE 从未被加载权重 ⇒ 解码出白噪**。读数（zcr／帧能量动态范围／自相关浊音峰）：端口 25 步 **0.5029／1.15×／0.212** ＝ 白噪；上游自己 **0.0514／99.42×／0.7445** ＝ 人话；端口潜变量喂**上游**解码器 **0.0910／101.41×／0.6331** ＝ 人话 ⇒ ⇒ **缺陷在解码侧，不在采样侧**（DiT／CFM／EPSS／RoPE／KV cache／噪声分布逐条已排除）。**代码级根因**：上游只发**一个** `model.safetensors`（1180 张量：model.model 290 ＋ flowloss 124 ＋ linear_proj_audio 119 ＋ **audio 643**），而 `Ming3Model` **没有** encoder/decoder 字段 ⇒ ⇒ 那一次加载之后 **643 个 `audio.*` 全落在 `unused`**（`ensure_complete` 容忍 unused）⇒ ⇒ **`MingAudioVae` 一直停在随机初值上** ⇒ ⇒ **解码器拿随机权重跑**。**修法**：新增 `load_ming3_audio_vae_into`（**只喂 `audio.` 前缀那一批** —— 喂全量会让 AR 张量变 missing ⇒ 直接判失败）＋ `runtime.rs` 调用它；加载面 fail-closed ⇒ ⇒ 「load OK」＝**每个 AudioVAE 张量都找到了来源**。**顺带**：当年（2026-11-19/20）那份「出声」读数（38–115 s）**本身就不是人话**（归档件 zcr 0.4938／动态范围 1.09×／自相关 0.136）⇒ ⇒ 那份读数不是「过时」，是**错的** ⇒ ⇒ 这一族的「已支持」从来就没有过读数支撑。

**读数（本刀）**：`cargo test --offline --locked --lib --features ming3 ming3::` ⇒ **48 passed / 0 failed**（含新判据 `remap_loads_every_audio_vae_tensor`）｜`cargo check --offline --locked --lib`（默认档）EXIT=**0**、lib **32** 条 warning（＝台账基线**同档同数** ⇒ **无新增**；manifest 1 条 `package.homepage` 是既有基线）｜`cargo test --offline --locked --test sampler_layer` ⇒ **6 passed / 0 failed**｜`node scripts/perf-lint.mjs perf/neuron-perf.txt` exit **0**｜**真权重跑（进程内腿）**：release `ming3_smoke` ＋ `NEURON_TTS_MODEL_PATH=.local\ming3-ckpt` ⇒ `load OK in 21.8 s`（**含 AudioVAE 那一次加载**）⇒ `done steps=100 stopped=false budget=100 prompt_len=154 elapsed_ms=964958` ⇒ `synthesize OK in 991.5 s`（**EXIT=0**）⇒ WAV **8.00 s／RMS 0.13613** ⇒ **PASS**；**音频判读**（zcr／动态范围／自相关浊音）：**0.1122／22.75×／0.7383**（修复前 **0.5029／1.15×／0.212** ＝ 白噪；上游自己 **0.0514／99.42×／0.7445**）⇒ ⇒ **这一族第一次真的出声**，且基频 **386.8 Hz** 与上游 **373.7 Hz** 同量级（同一个内置音色）｜**HTTP 腿（独立复跑）**：`neuron_server` ＋ `NEURON_TTS_RUNTIME=ming3` ＋ `POST /v1/audio/speech {"model":"ming3",…}` ⇒ `GET /health` **200** ⇒ 回包 **200**／**705,644 B**／`time_total` **846.01 s** ⇒ 与进程内那条腿 **SHA256 完全相同**（`97c39632c8f8c727398ef026cd3b8990579041f90c08c6dec8734a79de960374`）⇒ ⇒ **真起服务、真发请求的独立复跑通过**｜端口一步 **8–10.5 s**（≈1.2 GFLOPS 有效吞吐，ndarray 后端无 BLAS）vs 上游 GPU **0.31 s/step** ⇒ ⇒ 端口每步慢约 **35×** ⇒ ⇒ 358 步要 **60–100 分钟** ⇒ ⇒ 墙钟闸默认 **600 s** 是必须的。
⚠️ **本刀的诚实边界**：❶ **端口这一步 ~10 s**（ndarray 后端无 BLAS，≈1.2 GFLOPS 有效吞吐）
vs 上游 GPU **0.31 s/step** ⇒ ⇒ 端口每步慢约 **35×** ⇒ ⇒ 一次完整合成（358 步）要
**60–100 分钟** ⇒ ⇒ **CPU 档这一族仍然不可用**，真要用得给 Ming3 接后端档（VoxCPM2 已有
先例：`NEURON_DEVICE` 枚举 ndarray／CUDA f16／wgpu Vulkan）—— 本刀**不做**这次重构。
❷ **克隆腿（`--features ming3-clone`）本刀未实跑**（CAM++ 那条腿没跑真权重）。
❸ **4B／tiny 未纳入**（上游 0.5B dense 与 tiny MoE 是两个模型，本仓 dense-only ⇒ tiny 显式拒）。
❹ **语种只放行中英**（`src/tts/language.rs` 这一族只列中英；上游支持 7 语种 ＋ 2 方言 ⇒ ⇒
未在本仓验证的语种不登记）。❺ **上游那 2×2 复跑是在上游自己的 Python 环境里跑的**
（PyTorch 2.11.0+cu128／RTX 3090／同权重／同句）⇒ ⇒ 那是**上游侧读数**（用来证明「停止头
不触发」是这一族的形状），端口侧的对应读数是逐步 trace ⇒ ⇒ 两边不是同一进程的同一台机器，
但结论一致。❻ **未合主线、未推远端** ⇒ ⇒ 全部读数是**主机级**。❼ **台账**：本条占
**U+3B82（㮂）CLEAN**（取号按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify
U+3B81 U+3B82 U+3B86 U+3B87`（家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ **U+3B82：字形命中 0 ／
码位串命中 0 ⇒ CLEAN（真空闲）**；同批 U+3B81／U+3B86 已被占用 ⇒ ⇒ **换号**；脚本自带负控
U+3B78（㭸）字形 34 ／ 串 45 ⇒ ⇒ 扫描器**不是恒零的假读数**；**本刀只占这一枚号**。）
Updated 2026-12-14 (**「neuron 低显存推理模式 v1 立项取证与架构设计：把 MiniMax-H3 定成第一个落地模型，而这一刀真正的收获是——「H3 在 neuron 里不是『加一个模型』，是『加一个引擎族』」** —— 用户逐字（「neuron也需要支持H3 推理模式参考tela 的低显存模式」）＋ 承 2026-12-13「H3 不立项、只留候选位」的口径被推翻，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（本刀是取证与设计，全部在隔离工作树 `feat/lowvram-h3-design-20261214`，基线 `9b5016c`＝含运行时契约三件 `7263f17` 与放置面 `68a7471`）**：新文档 `docs/architecture/low-vram-inference-mode-v1.md`（522 行：低显存模式 v1 分层定义、接口契约、与放置面／运行时契约／采样器层的复用边界、H3 缺口清单、许可与地域门产品契约、分期人日表、13 个待拍板点）＋ L1 计算层骨架 `src/lowvram/{mod,budget}.rs`（**纯函数**：预算／驻留计划／阶段峰值，9 条单测）＋ 接线 `src/lib.rs:20`（`pub mod lowvram;`）＋ 本文件这一条台账。**未引入第三方依赖**（只用 std）｜**未下载 H3 权重**（只读上游文件清单）｜**未合并 main、未推远端**。

**读数**：① **单测 9/9 passed**（`cargo test --offline --lib lowvram`，独立 target 目录 `.target-lowvram/`）｜全库同一条命令 **1317 passed / 0 failed / 17 ignored**（1334 条；主检出同命令 1325 条 ⇒ ⇒ 差 **+9** ＝ 本刀新增）｜debug lib **warning 60 条，与主检出逐条同数 ⇒ 零新增**｜构建产物 **2,996,743,368 B（≈2.79 GiB）** 定向到独立 target 目录，未碰主仓 `target/`｜② **H3 权重（上游一手，逐文件求和）**：全仓 **498.47 GB**｜单 transformer **66.28 GB**｜text encoder 66.71 GB｜video VAE 10.42 GB｜audio VAE 0.61 GB｜**最小必需集 ≈144.02 GB（134.2 GiB）**｜③ **本机 C 盘空余（起测）108.4 GiB ⇒ ⇒ 最小必需集放不下 ⇒ ⇒ 本机不可端到端实跑**（另有 24 GB 显存装不下 66.28 GB 热组件这一条独立理由）｜④ **许可一手**：H3 LICENSE L8／L10（Applicable Territory ＝ worldwide excluding **EU／UK／韩国／美国**）、**L42（§V(4)：连 Output 都不许在排除域使用或展示）**、L32–33（NOTICE 原文逐字）、L37（§IV.2 UI 显著标注「MiniMax H3」）、L43（§V.5 持续护栏义务）；tela BUSL-1.1 **L50–53（其许可只管软件、不授予第三方权重权利）** ⇒ ⇒ **借模式不借代码在许可上成立**｜⑤ **地域门数据源家族里已有**：`encephalon/crates/geo-country`（零依赖、边界表 `include_bytes!` 内嵌、`detect()` 返回 determined／iso2／confidence）＋ `POST /shadow/v1/geo/country` ⇒ ⇒ **不自研**；但它是**坐标→国家** ⇒ ⇒ 桌面端只有弱信号 ⇒ ⇒ 默认必须「判不了⇒拒绝」｜⑥ **采样器不用重写**：H3 的 `MiniMaxH3Scheduler`（shift=12.0／3.0）已有对应构造器 `shifted_flow_grid`（`src/sampler/grid.rs:118`）；采样器分支 tip `8116b96`（未合主线，`merge-base --is-ancestor` exit 1）｜⑦ **放置面对 H3 的三处硬缺口**：`src/placement/index.rs:233-239` **拒绝多分片 checkpoint**（H3 transformer 14 片）｜`src/placement/blocks.rs:144` **只认 Qwen2 命名**｜放置面**尚未接进产品路径**｜⑧ 台账：本条占 **U+3B80（㮀）**，取号按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3B7E U+3B80 U+3B81`（家族根 `C:\Projects\iBLOC`、Depth 7、132 本 AGENTS.md ＋ 本仓三面）⇒ ⇒ **U+3B80 字形命中 0 ／ 码位串命中 0 ⇒ CLEAN（真空闲）**（U+3B7E 此刻**已被占用** —— 已合入 main 的 llamacpp 那笔取走了它，命中面含 `C:\Projects\iBLOC\neuron\AGENTS.md` 与该隔离工作树 ⇒ ⇒ 按「占用即占号，预留也算」不得取；U+3B79／U+3B7A／U+3B7B／U+3B7C／U+3B7D 同样**已被占用**，U+3B7A／U+3B7B 是被既往条目里的校验命令串「说过话」）｜**负控** U+3B78（㭸）字形命中 28 ／ 码位串命中 37 ⇒ ⇒ 扫描器**不是恒零的假读数**；**本刀只占这一枚号**。

⚠ **本刀的诚实边界**：❶ **H3 一行未跑** —— 权重未下载（最小集 144.02 GB ＞ 空余 108.4 GiB）＋ 无 VideoVAE／muxer 移植 ＋ 24 GB 显存装不下 66.28 GB 热组件 ⇒ ⇒ **「H3 已支持」这句话本刀不成立**；❷ **低显存模式只落 L1 纯函数**，L2 承载层（staging 池／预取／换页／KV 分档）**是设计、未实现**；❸ **tela 的性能数字全是厂商自测口径**（README L63／L276／L316／L909、cli L804），本机**一次都没复跑**；❹ **采样器分支未合未编**（本刀只读其源码与台账格式，未改其一行）；❺ **地域门未实跑**（跨仓依赖待拍板、本机无坐标输入）；❻ **13 个待拍板点**（D1–D13）**未自行决定**：判不了⇒拒绝的默认策略、是否允许部署时自证地区、输出侧是否拦跨境分发、权重档（自研量化 vs 第三方 INT4 11.8 GB）、封装自写 vs ffmpeg、是否只做 NVIDIA 单线等；❼ **分期人日是估算**（约 **59.5–102 人日**，不含可选刀），第一刀建议**不碰 H3 权重**（在既有小模型上实跑读数）。
Updated 2026-12-14 (**「Ming-3.0-tts-0.5B 补进三张登记表 ＋ 模型库下载链：这一族从「手放权重」变成「产品能力」」** —— 而这一刀真正的收获：**「登记面补齐」与「运行时能出声」是两件事** —— 用户逐字（「开始实现」→「合并主分支」）＋ 承「neuron 模型支持面」那一件（Ming TTS 接法判定与第一刀建议），本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（源在隔离工作树 `feat/ming3-registries-20261213`，tip `c57dfe5`，基线 `main@1728e10`；合并后 main ＝ `9b5016c`）**：14 文件 ＋402／−26 —— ① 变体与来源（`src/models/supported.rs:249` 变体 `Ming3_0B`／`:448` 来源 `SRC_MING3_0B`／`:560` 族登记／`:816` 信息面：id=`"ming3"`、engine=Tts、engine_impl=`burn`、families=`["ming3","bailingmm"]`）＋ ② 能力行（`src/capabilities/catalog.rs:566`：burn／text→audio／openai-audio）＋ ③ `/v1/models` 对照表三地址（`src/models/catalog.rs:893`）＋ ④ 下载白名单四件（`src/models/source.rs:272`）＋ ⑤ **清单优先**次序（`src/models/plan.rs:159` ＋ `src/models/huggingface.rs:385` ＋ `src/models/modelscope.rs:130`）＋ ⑥ 加载面常量外装 ＋ 语种回落（`src/tts/ming3/runtime.rs:37/40` 导出 `REQUIRED_FILES`／`WEIGHT_SETS`／`:370/448` `normalize_language_code`）＋ ⑦ 必需文件规格（`src/tts/required.rs:84`）＋ ⑧ 注释漂移订正 ＋ **「半份下载 ⇒ 不注册且点名缺件」判据**（`src/tts/registry.rs:173/845`）＋ ⑨ HEAD 上编不过的示例修两参调用（`examples/ming3_smoke.rs:144`）＋ ⑩ 判据 5 条（`tests/ming3_model_family.rs:52/73/96/131/154`）＋ ⑪ 两版文档各补一行（`docs/reference/models.md:205` ＋ `docs/zh/reference/models.md:184`）＋ 本文件这一条。

**为什么这一族只能落 burn（实读出处）**：上游 `inclusionAI/Ming-3.0-tts` 只发 **safetensors ＋ Python 参考实现**（仓里**无** onnx／**无** gguf）⇒ ⇒ 本仓 `src/tts/ming3/` 的自研 Rust 端口（Qwen2.5-0.5B 背骨 ＋ DiT flow head ＋ AudioVAE ＋ CAM++）是**唯一**可落后端 ⇒ ⇒ `engine_impl` 记 `burn`（与 VoxCPM 族同一写法）；加载面 `infer_tts_impl_from_dir`（`src/tts/mod.rs:291`）按 `config.json` ＋ `*.safetensors` 判到 burn 族 ⇒ ⇒ 登记面与加载面**同一个 id**（`"ming3"`）⇒ ⇒ 不可能分叉；启动面 `NEURON_TTS_RUNTIME=ming3` 注册 Burn 实现（`src/server/state.rs:579`）＋ 族预算 7 GB（`src/tts/registry.rs:106-123`）。

**下载面（这一刀真正的产品价值）**：白名单只拉四件 —— `config.json` ＋ `tokenizer.json` ＋ `model.safetensors`（**2,959,055,504 B**）＋ `campplus.onnx`（**28,303,423 B**，克隆腿的说话人嵌入提取器）⇒ ⇒ **≈ 3.0 GB**；⚠ **两个仓名的尾巴大小写不同**（ModelScope `…-0.5b`／HF `…-0.5B`）⇒ ⇒ 白名单两个键都列 ⇒ ⇒ 否则其中一条地址退化成「全留」，那个 390 KB 的 PDF ＋ figures ＋ README 全跟着下来；⚠ **`.json` 在扩展名粗口径里活不下来**（TTS 族粗口径是 `["safetensors"]`）⇒ ⇒ 这一族**必须**有清单 ⇒ ⇒ 且清单必须**优先**（`apply_engine_filters`：先按清单筛，再按扩展名粗口径剔同权重替代格式）。

**读数（合并后 main `9b5016c` 上跑的）**：`cargo check`（默认档）EXIT=**0**（1 m 02 s；lib **33** 条 warning ＝ 台账基线同档，**未新增**）｜`cargo check --features ming3 --lib --examples` EXIT=**0**（51.28 s）｜`cargo test --features ming3 --lib` ⇒ **1355 passed / 0 failed / 17 ignored**，EXIT=**0**（96.66 s）｜`cargo test --features ming3 --test ming3_model_family` ⇒ **5 passed / 0 failed**，EXIT=**0**｜`cargo test`（默认档 --lib）⇒ **1308 passed / 0 failed / 17 ignored**，EXIT=**0**（75.42 s）｜`cargo build --release --features ming3 --example neuron_server` EXIT=**0**（**5 m 00 s**）｜合并走 `git merge --no-ff`：**14 文件 ＋402／−26**、零冲突、主检出工作区干净 ⇒ ⇒ 本刀工作树 `.worktrees/feat-ming3-registries-20261213` ＋ 分支 `feat/ming3-registries-20261213` **已清理**（`git worktree remove` ＋ `git branch -d`，删前判过祖先）。

**独立复跑（另起一路：合并后 main 的 release 二进制 ＋ 真权重目录）**：起 `target\release\examples\neuron_server.exe`（`NEURON_MODELS_DIR=.local\ming3-root`／`NEURON_TTS_RUNTIME=ming3`／`NEURON_PORT=18098`）⇒ ⇒ `GET /v1/models` → **200**，目录面共 **58** 行，其中 `id="tts/ming3"` 一行逐字为：`engine="tts"`、`engine_impl="burn"`、`supported=true`、`available=true`、`capabilities=["tts"]`、`input_modalities=["text"]`、`memory{required_bytes=7000000000, budget_bytes=10086083072, fits=true}`、`size_bytes=2999783033`、`sources=[modelscope:inclusionAI/Ming-3.0-tts-0.5b（同时是 default_repo）／hf-mirror:inclusionAI/Ming-3.0-tts-0.5B／huggingface:inclusionAI/Ming-3.0-tts-0.5B]` ⇒ ⇒ **产品面（目录／下载／登记／就绪判定）在合并后 main 上真起服务复跑通过**。

⚠ **本刀的诚实边界**：❶ **运行时那一格未取得** —— `POST /v1/audio/speech {model:"ming3"}` 在**当前 HEAD** 上**合成不终止**（空闲机 release 烟测 >25 分钟未完成、服务进程 CPU 持续在涨）⇒ ⇒ **「这一族能出声」在当前 HEAD 上没有读数**；⚠ 上一轮 **38–115 s** 的出声读数来自 **2026-11-19/20 的代码**（噪声分布还是 U(0,1)，12/07 才改 N(0,1)）⇒ ⇒ **不适用于当前 HEAD**，不许拿它当「已支持」的证据；❷ **根因面与并行采样器刀重叠** —— 解码循环在 `src/tts/ming3/model.rs:253`（`for step in 0..budget`，每步一次 `cfm::sample`），而采样器刀那一刀正在改 `src/tts/ming3/cfm.rs` ⇒ ⇒ 本刀**不碰采样器** ⇒ ⇒ 那一格留给那一刀；❸ **4B／tiny 未纳入** —— 上游 `Ming-3.0-tts-0.5B`（dense）与 `Ming-3.0-tts-tiny`（MoE/Ling V3，7.9B 总／1.3B 激活，prompt protocol `thinking_v1`）是两个模型，本仓 `src/tts/ming3/` **dense-only** ⇒ ⇒ tiny **显式拒**；❹ **语种只放行中英** —— `src/tts/language.rs:90` 这一族只列中英（上游支持 7 语种 ＋ 川渝/粤语 2 方言）⇒ ⇒ 路由层**不放行**（未在本仓验证的语种不登记）；❺ **克隆腿要 `--features ming3-clone`**；❻ **权重不在仓内**（`.local\ming3-ckpt\`：model.safetensors 2,959,055,504 B ＋ campplus.onnx 28,303,423 B ＋ config.json 4,754 B ＋ tokenizer.json 11,431,389 B）｜❼ **未推远端**（origin 推送需单独授权）｜❽ **台账**：本条占 **U+3B7C（㭼）**，取号按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3B7A U+3B7B U+3B7C`（家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ U+3B7A／U+3B7B **码位串命中 6**（已被并行刀占）⇒ ⇒ **换号**；U+3B7C **字形命中 0 ／ 码位串命中 0 ⇒ CLEAN（真空闲）**；脚本自带负控 U+3B78（㭸）字形 **22** ／ 串 **30** ⇒ ⇒ 扫描器**不是恒零的假读数**；**本刀只占这一枚号**。

Updated 2026-12-13 (**「llama.cpp 对 WeVisOne-VL 的支持现状与速度对比：架构级支持已实跑通，坐标级 grounding 这一格补上了」** —— 而这一刀真正的收获：**「上游支持的是『架构』，不是『模型名』」** —— 用户逐字（「llama是否支持WeVisOne-VL 与我们自己实现的推理速度对比如何」）＋ 承「neuron 模型支持面」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（本刀只取证 ＋ 只补读数：产品代码一行未改，全部在隔离工作树 `feat/llamacpp-wevisone-compare-20261213`，开树基线 `7263f17`＝当时的本机 main HEAD；工作期间 main 又前进到 `9b5016c`（Ming-3 那笔），本分支已 rebase 上去 ⇒ ⇒ rebase **零冲突**，落点 `9b5016c`）**：① 本地权重清点（目录逐文件 ＋ safetensors header 实读）；② 上游一手取证（HF 模型卡／config.json ＋ llama.cpp 上游 master 与本机钉住的 v1.0.0 快照）；③ 本机编 llama.cpp v1.0.0（MSVC＋Ninja，CPU AVX2/FMA）并把这份权重转成 GGUF ＋ 导出 mmproj，**实跑多模态腿（CLI ＋ HTTP 两条）**；④ 交回件正文 `docs/benchmarks/wevisone-vl-llamacpp-vs-mistralrs.md`；⑤ 本文件这一条台账。**未改任何 `src/**`、`examples/**`、`Cargo.toml`**｜**未下载 4B 权重**｜**未给上游提 PR、未改上游代码**｜**未合并 main、未推远端**。

**地基（权重事实）**：`~/.neuron/models/llm/tencent/WeVisOne-VL-2B` 共 8 项（`model.safetensors` **4,883,565,184 B** ＋ `config.json` 1,656 ＋ `processor_config.json` 1,220 ＋ `tokenizer.json` 11,607,393 ＋ `tokenizer_config.json` 574 ＋ `chat_template.jinja` 5,292 ＋ `generation_config.json` 227 ＋ `.neuron-mistralrs\` 摊平副本）⇒ ⇒ **不是 GGUF**；**没有 `mask_decoder.pt`**（上游有，2B 仓 38,141,525 B）⇒ ⇒ 本机这份只到「物体级」那一半。safetensors header 实读 **626** 个张量＝`model.language_model.*` **310** ＋ `model.visual.*` **315** ＋ `lm_head.weight` **1** ⇒ ⇒ **就是一份标准 Qwen3-VL checkpoint 布局** ⇒ ⇒ **可直接喂 llama.cpp 的转换器，不需要权重手术**。

**上游支持取证（一手）**：模型卡写明「Built upon Qwen3-VL」，`config.json` 的 `architectures = ["Qwen3VLForConditionalGeneration"]`／`model_type = qwen3_vl`／`vision_config.deepstack_visual_indexes = [5,11,17]` ⇒ ⇒ **WeVisOne-VL 本体就是 Qwen3-VL 架构**；llama.cpp 侧三件套齐全 —— 文本 arch `src/llama-arch.cpp:43` `{ LLM_ARCH_QWEN3VL, "qwen3vl" }`｜转换类 `conversion/qwen3vl.py:290`（`Qwen3VLTextModel`）＋ `:16`（`Qwen3VLVisionModel(MmprojModel)`，`:47` 写 `VisionProjectorType.QWEN3VL`）｜注册表 `conversion/__init__.py:282`（TEXT map）／`:413`（MMPROJ map）｜mtmd 投影器 `tools/mtmd/models/qwen3vl.cpp:3`（deepstack 分支 `:143-179`）＋ 图注册 `tools/mtmd/models/models.h:64`。⚠ **但上游全仓没有 "WeVisOne" 字样**（grep.app 搜 `ggml-org/llama.cpp` ⇒ **total 0**），上游 `tools/mtmd/README.md` 的 mmproj 清单与 `docs/multimodal.md` 的预量化清单**都没有 Qwen3-VL 条目**（只到 Qwen2.5-VL）⇒ ⇒ **判定：架构级完全支持 ＋ 模型名级未登记**（不是「不支持」，也不是「按模型名完全支持」）。

**llama.cpp 实跑读数（本刀同会话）**：llama.cpp **v1.0.0-dev**（ggml 1.0.0，commit `b1b770d90`）｜MSVC 19.52.37032.0 ＋ CMake 4.4.4 ＋ Ninja｜CPU 后端 `/arch:AVX2 GGML_AVX2;GGML_FMA;GGML_F16C`（**无 AVX512**）｜`-t 12`｜文本腿 **Q4_K_M**（`quant size = 1219.36 MiB (5.03 BPW)`，1,284,558,400 B）＋ mmproj **F16**（819,394,880 B）。转换器打印 **`Model architecture: Qwen3VLForConditionalGeneration`** ⇒ ⇒ **按 `architectures` 字段认得这份权重**；文本 GGUF `n_tensors = 311`，mmproj `n_tensors = 316`；产物元数据 `general.architecture = qwen3vl`／`general.name = WeVisOne VL 2B`／`clip.projector_type = qwen3vl_merger`／`clip.vision.is_deepstack_layers` 的 True 位正是 **5/11/17**（与 config 逐条对齐）。**CLI 腿**（`llama-mtmd-cli`，同一张 640×480 合成图 ＋ 同一句 prompt ＋ 同一句 system prompt）：EXIT=**0**｜装载段 **≈6.7 s**（stderr 时间线 `0.06.704`「loading model:」→ `0.13.429`「encoding mtmd batch」）｜视觉塔编码 **7,876 ms**｜整段墙钟 **55.233 s**｜峰值工作集 **2,707.5 MiB**｜文本腿速率（`llama-bench`，同一 Q4_K_M 权重／12 线程）**pp338 = 71.66 ± 0.52 tok/s**、**tg64 = 2.01 ± 1.10 tok/s**。**HTTP 腿**（`llama-server` ＋ 同一张图走 data URI）：HTTP **200**｜`prompt eval time = 102,428.19 ms / 338 tokens (3.30 tok/s)`｜`eval time = 461,161.00 ms / 23 tokens (0.05 tok/s)`｜`total time = 563,589.20 ms / 361 tokens`｜TTFB **102.967 s**、客户端总时长 **564.162 s**｜峰值工作集 **1,844 MiB**。

**这一刀最值钱的一条（把上一刀缺的那格补上了）**：llama.cpp 侧**两条腿都回出了坐标级 grounding**：`<ref>red square</ref><box><312><458><565><707></box>, <ref>green circle</ref><box><642><106><860><396></box>` ⇒ ⇒ 与合成图真值（红方块 `<312><458><562><708>`、绿圆盘 `<640><104><859><396>`）**偏差 ≤3/1000** ⇒ ⇒ 上一刀在 mistral.rs 侧记的「❸ 坐标级定位未验（只回标签 `red square, green circle`）」这一格，**在 llama.cpp 这条腿上取到了读数**。

**token 账逐条对齐（同输入的硬证据）**：llama.cpp HTTP 腿的 `prompt eval = 338 tokens`／`eval = 23 tokens`／`total = 361 tokens` 与 neuron 那次的 `prompt=338／completion=23／total=361` **逐条相同** ⇒ ⇒ 两边的输入与生成长度确实是同一份，不是「差不多的输入」。

**速度对比（口径写清：哪几行同条件、哪几行不可比）**：装载段 llama.cpp **≈6.7 s** vs mistral.rs **37.5977443 s**（≈ **5.6×**）—— 这一格差在**量化发生的时机**（mistral.rs 是 F32 装载 ＋ ISQ 事后量化 `Quantizing model weights to q4k, with sensitive tensors using q6k`；llama.cpp 是 GGUF 载入即量化权重，mmap 即可用），不是算法优劣；把视觉塔也算进去则 **≈14.6 s vs 37.5977443 s**（≈ **2.6×**）。整段（装载＋编码＋prefill＋decode）llama.cpp 好窗口 **55.233 s** vs neuron 跨刀 **37.5977443 ＋ 23.2871055 ＝ 60.885 s** ⇒ ⇒ **同一量级，llama.cpp 略快**。⚠ **prefill/decode 与峰值内存那几格不可比**：mistral.rs 侧本次**没有同条件读数** —— 同会话复跑**连续 40 次**全被 mistral.rs 的 CPU 档内存闸拒载（`Primary device cpu needs 3172 MiB … but only NNNN MiB is usable`，实测空闲区间 **701–3,060 MiB**，逐次记录在 `target/neuron-smoke-retry.log`）⇒ ⇒ 那几格**留空待补**，不拿别的口径的数来填。⇒ ⇒ 顺带得到一个架构级差异：**mistral.rs 的 CPU 档有加载前的内存闸（不够就拒载），llama.cpp 没有（照跑但被拖慢）** ⇒ ⇒ 同一台机器上，llama.cpp 能在 mistral.rs 直接拒载的空闲档里跑起来。

⚠ **本刀的诚实边界**：❶ **neuron 侧同会话复跑未取到读数**（40 次撞内存闸）⇒ ⇒ 速度表里 mistral.rs 那列是**上一刀的跨刀读数**，且 **prefill／decode／峰值内存三格是空的**；❷ **「为什么 neuron 那次只回标签」未查清** —— 两个候选解释已被代码级证据排除（`tokenizer.json` 里 `<ref>`/`<box>`/`<312>` 的 `special` 全是 false ⇒ skip_special_tokens 不会吃掉它们；`src/llm/mistralrs_runtime.rs:807` 是逐字透传，全仓也没有剥标记的代码）⇒ ⇒ 最可能是两边 prompt 构造不同，但**未实跑复核**，留给下一刀；❸ **HTTP 腿的速度被内存饥饿压垮**（decode 0.05 tok/s ＝ 每 token 21 s）⇒ ⇒ **不能代表 llama.cpp 的常态速度**，只证明「llama.cpp 不拒载、只被拖慢」；❹ **4B 未实测**（本机无 4B 权重）｜**GPU 档未实跑**（本机 build 无 CUDA/DirectML 后端，`no usable GPU found`；neuron 的 `mistralrs` feature 也未开 `cuda`）｜**上游 master 未编未跑**（上游证据是网页实读 ＋ 本机 v1.0.0 快照实读）｜**`llama-cpp-2` Rust 绑定侧的 mtmd 未实跑**（本刀走的是上游 C++ CLI）｜**像素级那一半（mask decoder）任何一腿都跑不了**（模型卡称 `mask_decoder.pt` 9,609,764 参数是 required core component，但是 PyTorch 件，且本机权重目录里没有它）｜**没给上游提 PR、没改上游代码**；❺ **本机有别的构建在跑**（空闲内存 654–3,097 MiB 波动）⇒ ⇒ 速率读数带此环境噪声；❻ **台账**：本条占 **U+3B7F（㭿）**（原取 U+3B7C，与已合入 main 的 Ming3 台账同码位双占 ⇒ 本刀改号），取号按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3B7D U+3B7E U+3B7F`（家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ **U+3B7F：字形命中 0 ／ 码位串命中 0 ⇒ CLEAN（真空闲）**（U+3B7D、U+3B7E 已被他处占用）；脚本自带负控 U+3B78（㭸）⇒ ⇒ 扫描器**不是恒零的假读数**；**本刀只占这一枚号**。



Updated 2026-12-13 (**「WeVisOne-VL-2B 真权重实跑：neuron 的 mistralrs 腿把一张合成图带进 Qwen3-VL 骨架，红方块与绿圆盘都被认出来」** —— 而这一刀真正的收获：**「接线完成」与「实跑有读数」是两件事** —— 用户逐字（「neuron 对wevisOne vl 支持都完成了对吧」）＋ 承「neuron 模型支持面」那一件，本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（本刀只补读数：产品代码一行未改，全部在隔离工作树 `feat/wevisone-vl-smoke-20261213`，基线 `1728e10`）**：① 真权重 smoke（`examples/wevisone_vl_smoke.rs`，仓内既有）实跑；② server 腿（`POST /v1/chat/completions` 带图）实跑；③ 本文件这一条台账。**未新增第三方依赖**（mistralrs v0.9.5 早在 `Cargo.lock` 里钉着）｜**未下载 4B 权重**｜**权重不在仓内**（`%USERPROFILE%\.neuron\models\llm\tencent\WeVisOne-VL-2B`）｜**未合并 main、未推远端**。

**smoke 读数（真权重）**：命令 `cargo run --release --example wevisone_vl_smoke --features mistralrs`（工作树内）｜EXIT=**0**｜装载（权重＋视觉塔）**37.5977443 s**｜出答 **23.2871055 s**｜usage prompt=**338** completion=**23** total=**361**｜模型输出原文：**`red square, green circle`** ⇒ ⇒ **红方块与绿圆盘两个目标都被认出来了**（合成图 640×480：红方块 x200..360/y220..340、绿圆盘 圆心(480,120) 半径 70）。

**smoke 的环境读数（mistral.rs 侧日志逐条）**：`DType selected is F32`｜`Quantizing model weights to q4k, with sensitive tensors using q6k`（neuron 默认 `NEURON_MISTRALRS_ISQ`＝q4 走 ISQ）｜device map：`Layers 0-27: cpu`、`The following sub-models will not be device mapped and will be loaded on cpu: vision`｜`Using f16 KV cache on CPU`｜mistral.rs **0.9.5**（git revision `465191d0b0a7e2432d327b0de06204ab3f94d3a2`）。

**server 腿读数**：起 `examples/neuron_server.exe`（`NEURON_LLM_RUNTIME=mistralrs` ＋ `NEURON_LLM_DEFAULT_MODEL=C:/Users/87462/.neuron/models/llm/tencent/WeVisOne-VL-2B` ＋ `NEURON_DEVICE=cpu` ＋ `NEURON_PORT=18085`）｜`GET /health` → **200** `{"status":"healthy","service":"neuron"}`｜`GET /v1/models` → **200**，目录面含 `llm/tencent/WeVisOne-VL-2B` 与 `llm/tencent/WeVisOne-VL-4B`（后者**只是目录行**，本机没有这份权重）｜`POST /v1/chat/completions`（`image_url`＝PNG 的 data URI）→ HTTP **200**、curl `time_total` **78.617738 s**（含懒加载权重）｜回包：`{"id":"chatcmpl-504ce677-…","object":"chat.completion","model":"C:/Users/87462/.neuron/models/llm/tencent/WeVisOne-VL-2B","choices":[{"index":0,"message":{"role":"assistant","content":"red square, green circle"},"finish_reason":"stop"}],"usage":{"prompt_tokens":338,"completion_tokens":23,"total_tokens":361}}` ⇒ ⇒ **HTTP 面与进程内面给出同一个答案**（这也说明 OpenAI 适配器 → canonical Image → bridge 补 `<__media__>` 标记 → mistral.rs `MultimodalMessages` 这一整条链在真图上是通的）。

**这一刀踩到的真东西（比「跑通」更值钱的一条）**：**CPU 档的加载受 mistral.rs 的内存闸管** —— 闸按**当时的空闲内存**定标（`mistralrs-core/src/memory_plan.rs` 的 `resolve_device_budget`：Auto 目标＝可用内存减保留段，再被 `auto_device_map.rs` 拿来比「主设备所需」）。本机 15.9 GB 内存 ⇒ ⇒ 空闲不足时**直接拒载**并把数字写出来：`Primary device cpu needs 3172 MiB (2148 MiB of fixed model components, 1024 MiB of activations, 0 MiB of post-load reservations), but only NNNN MiB is usable under the memory goal`。本刀实测到的那道墙：空闲 2.79／1.81／2.47／2.42／1.83／1.19／0.88／1.06／1.43／3.27 GB 时**连拒 10 次**（每次 EXIT=1），空闲 3.83 GB 时仍差 107 MiB（可用 3065 MiB < 所需 3172 MiB），空闲 **3.51 GB** 的那次 **smoke 才过**（EXIT=0），server 腿在空闲 **5.09 GB** 时拿到 **200**；更早几次都被同一条闸回掉 —— 一次是 HTTP **500**（可用 2873 MiB，同一句报错），一次是连接被重置（服务端进程仍在）。⇒ ⇒ **这一格不是「neuron 不支持」，而是「这台机器在别的构建占着内存时这一档会红」** ⇒ ⇒ 结论必须带上这句：**读数是抢到空闲窗口那一档拿到的**。

**其余读数（都在这棵工作树里）**：`cargo build --release --example wevisone_vl_smoke --features mistralrs` EXIT=**0**（**15m17s** —— 这是本机第一次把 mistralrs v0.9.5＋candle 编进来；lib **34** 条 warning ＝ 基线同档，**未新增**）｜`cargo build --release --example neuron_server --features mistralrs` EXIT=**0**｜`cargo test --offline --release --features mistralrs --lib` → **1271 passed / 0 failed / 17 ignored**，EXIT=**0**（36.79 s；⚠ 台账基线那条是 `cargo test --offline --lib`（debug、无 mistralrs）＝ 1251／0／17，本刀这条是 `--release --features mistralrs`＝1271／0／17 ⇒ 差 **+20** 但**不是同一组**，只作量级参考）｜**未合 main、未推远端**（合并由端脑在核对后执行）。

⚠ **本刀的诚实边界**：❶ **4B 未实测** —— 镜像上可得（`tencent/WeVisOne-VL-4B`，`model.safetensors` **9,661,250,408 B**，repo 合计 **9,711,431,016 B**，含 `mask_decoder.pt` **38,534,741 B**，`gated=false`，apache-2.0，sha `6b44a45873b4bbc7dca383922504430dc60eca23`），本刀**只报可得性与体积、不下载**；❷ **GPU 档未实跑** —— 本仓 `mistralrs` feature 只开 `dep:mistralrs`＋`candle`，**没有**开 mistralrs 的 `cuda` feature ⇒ ⇒ 本次实跑全程 CPU（F32 装载／ISQ q4k／CPU f16 KV cache）⇒ ⇒ **本机那张 RTX 3090 在这一档没被用上**；❸ **坐标级定位未验** —— 模型这次只回标签（`red square, green circle`），没有回上游那种 `<ref>label</ref><box><x1><y1><x2><y2></box>` 坐标串 ⇒ ⇒ **「出框」这一格本刀未取到读数**（本刀用的是仓内既有的那一句 prompt；换上游别的模板或换精度都可能不同，本刀没试）；❹ **像素级那一半仍不支持** —— `mask_decoder.pt`（2B 仓 **38,141,525 B**）是 PyTorch 件，neuron 跑不了（既有登记口径如此，本刀未改）；❺ **本机快照与上游逐条对齐**（只对尺寸，不校验和）：本机 2B 的 7 个文件（`model.safetensors` **4,883,565,184 B**、`tokenizer.json` **11,607,393 B**、`chat_template.jinja` **5,292 B**、`config.json` **1,656 B**、`processor_config.json` **1,220 B**、`tokenizer_config.json` **574 B**、`generation_config.json` **227 B**）与 hf-mirror 上 `tencent/WeVisOne-VL-2B` 的元数据**逐条同尺寸** ⇒ ⇒ 「盘上那份就是上游那份」这一格有据；❻ **config 摊平副本是 neuron's prep 写的** —— 同目录 `.neuron-mistralrs\` 里那份 config.json（**1,778 B**）含摊平的 `text_config.rope_theta` 与 `text_config.rope_scaling.mrope_section`，mistral.rs 读的就是它（`src/llm/config_shape.rs:155` 的 `prepare_mistralrs_model_dir`）⇒ ⇒ 权重仓自己的 config.json 一个字节没动；❼ **台账**：本条占 **U+3B79（㭹）**，取号按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3B79 U+3B7A U+3B7B`（家族根 `C:\Projects\iBLOC`、Depth 7）⇒ ⇒ **U+3B79：字形命中 0 ／ 码位串命中 0 ⇒ CLEAN（真空闲）**；脚本自带负控 U+3B78（㭸）字形 10 ／ 串 15 ⇒ ⇒ 扫描器**不是恒零的假读数**；**本刀只占这一枚号**。

Updated 2026-12-13 (**「自适应加速的运行物模块落主线：一个包带全档、运行时探测选档，CUDA 全栈检测到就自动下载缓存，界面不出现「请手动下载」」** —— 而这一刀真正的收获：**「档位层」缺的不是代码，是**运行物** —— 用户逐字（「及时清理不再使用的worktree 合并 评估之前给出的需求还有哪些没有完全实现」）＋ 承需求盘点结论第 4 位（#4 自适应加速），本条记**这一刀落了什么**、**读数**，以及**仍然欠着的**.)

**落点（本刀落主线，源在隔离工作树 `feat/accel-runtime-artifacts-20261213`，原 tip `6dadf92`／真实基线 `6692ac4`）**：新模块 `src/runtime_artifacts/` 11 个文件（`archive.rs`／`cache.rs`／`device.rs`／`ep.rs`／`fetch.rs`／`hash.rs`／`inflate.rs`／`manifest.rs`／`mod.rs`／`ort_ep.rs`／`plan.rs`）＋ 清单 `scripts/neuron-runtime-artifacts.json`（**5 个 EP 集合／23 件运行物**）＋ 接线（`src/lib.rs:29` `pub mod runtime_artifacts;`／`src/ocr/ort_session.rs` 按 EP 计划 append 集合、EP 初始化失败降 CPU 并把失败原因原文写出来／`Cargo.toml` 给 `ort` 打开 `cuda`／`directml`／`openvino` 三个 feature）＋ 判据（`tests/runtime_artifacts.rs` **19 条** ＋ 两个夹具 `tests/fixtures/sample-ort.zip`／`sample-sherpa.tar.gz`）＋ 本文件这一条。

**落线过程（rebase → merge → 修一条 warning → 推远端 → 清工作树）**：这条分支的真实基线是 `6692ac4`（音乐线并入 main 的那个 merge，**本来就在 main 历史里**），不是 `d101c2f` ⇒ ⇒ 先 `git rebase main`（`1829b7f`）**零冲突**，新 tip `0ffc84e` ⇒ ⇒ 核自家改动没被冲掉（`git diff 6dadf92 HEAD -- <那 18 个文件>` **空 diff**）⇒ ⇒ 主检出 `git merge --no-ff` ⇒ **合并提交 `9c83bb1`** ⇒ ⇒ 合并后 lib warning 由基线 33 涨到 **34**（`plan.rs` 的 `considered` 提前初值从未被读）⇒ ⇒ **本刀不许给 warning 那格新增欠账** ⇒ ⇒ 改 `plan.rs`（3 行，语义不变）⇒ ⇒ **`8113b66`** ⇒ ⇒ 工作树与本地分支**已清理**（`git worktree remove` ＋ `git branch -d`，安全删）。

**读数**：合前基线（`main@1829b7f`）`cargo check --offline --locked` EXIT=**0**、`neuron`(manifest) **1** ＋ `neuron`(lib) **33** ＝ **34** 条 ⇒ ⇒ 合后同一命令 EXIT=**0**、仍 **manifest 1 + lib 33 = 34**，且 **warning 集合逐条 diff 零增零减**（`Compare-Object` 双向皆空）⇒ ⇒ 不新增；`cargo test --offline --lib` **1251 passed / 0 failed / 17 ignored**（基线 1219／0／17 ⇒ **+32** 条 ＝ 新模块 9 个文件里的 **32** 个 `#[test]` 单元测试）｜`cargo test --offline --test runtime_artifacts` **19 passed / 0 failed / 0 ignored**（EXIT=0，0.03 s）｜祖先判定 `git merge-base --is-ancestor feat/accel-runtime-artifacts-20261213 main` **exit=0**｜清单实读：`schema_version=1`、**5** 个 EP 集合（cpu／directml／openvino／cuda／sherpa-cuda，优先级 0／10／20／30／30）、**23** 件运行物（kind 分布 **bundled 6／on-demand 16／user-installed 1**；ep_set 分布 cpu 3／cuda 10／directml 2／openvino 1／sherpa-cuda 1／未挂 6）｜推远端（一次性覆盖直连 edge IP `140.82.114.3`，**不改用户 git 配置**）**两次推送都 exit=0**（第一次 `1829b7f..8113b66` ＝ 合并＋warning 修正；第二次带上本条台账提交）；**每次推送后都用同一形式 `ls-remote` 回读 `refs/heads/main`，与当时的本地 HEAD 逐字一致** ⇒ ⇒ 远端 main ＝ 本地 HEAD ＝ 承载本条台账的那个提交（**不写死哈希** —— 回读值会随本条自身的提交而漂移，写死就会变成假读数）。

⚠ **本刀的诚实边界**：❶ **真机 CUDA 档实跑未取得** —— 本机**没有 NVIDIA 设备** ⇒ ⇒ 「CUDA 全栈检测到就自动下载缓存」这件事**只有代码／清单／判据层的证据**，**真机生效读数没有** ⇒ ⇒ 这一格**如实记为未取得**，不许用判据级绿灯冒充实跑；❷ **「界面不得出现「请手动下载」」只有代码层证据**（`src/runtime_artifacts/ep.rs:328` `spawn_background_install` 写明「静默后台装某一档」）⇒ ⇒ **没有起服务、没有点过界面** ⇒ ⇒ 用户可见那一格**未测到**；❸ **`ort` 的 `cuda`／`directml`／`openvino` 在 `ort-sys` 里是空 feature**（实读 `ort-sys-2.0.0-rc.13/Cargo.toml`：`cuda = []`／`directml = []`／`openvino = []`）⇒ ⇒ 不拉新包、不需要 CUDA toolkit（包集合不变）⇒ ⇒ 但**这只在编译面成立**：EP 真注册要靠清单里那份 `onnxruntime.dll`，而**换 dll 必须重启进程**（下次启动生效，不是热切换）；❹ **清单里两件没有校验值**（`ort-android`／`openvino-runtime` 的 `sha256`／`sha512` 皆空、`bytes` 空）⇒ ⇒ 它们**不参与自动下载**（fail-closed）⇒ ⇒ 随包那份 `ort-android` **本刀没有校验读数**；❺ **下载面没走过真实网络** —— `fetch.rs` 的下载／边下边算校验值／解包由 zip 与 tar.gz 两个夹具覆盖，**清单里的 url 没有逐条探活**；❻ **sherpa 的 provider 接线（`src/asr/sherpa.rs`）仍归另一笔** ⇒ ⇒ `sherpa-cuda` 那一档**只到清单／校验／缓存层**；❼ **推远端走的是直连 edge IP 的一次性覆盖** ⇒ ⇒ **GitHub Actions 有没有绿不知道**（CI 没跑）⇒ ⇒ 全部读数仍是**主机级**；❽ **台账**：本条占 **U+3B54（㭔）**，取号按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3B54`（家族根 `C:\Projects\iBLOC`、深度 7、**363 本** AGENTS.md ＋ 本仓三面）⇒ ⇒ **字形命中 0 ／ 码位串命中 0 ⇒ CLEAN（真空闲）**；**负控** U+3B58（㭘）字形命中 4 ／ 码位串命中 8 ⇒ ⇒ 扫描器**不是恒零的假读数**；**本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）。

Updated 2026-12-13 (**「家族版本位归一：neuron 与 synapse 的版本号从 0.1.0 归一为 0.0.1（家族第一个发布版本），文档口径同步」** —— 而这一刀真正的收获：**「降版本」从来不只是改一行 `version =`** —— 它同时决定**谁装得上你**（文档里 `synapse = { version = "0.1" }` 那种约束在 0.0.1 之后**解析不到**）与**谁记得你是谁**（README／文档站的版本口径）** —— 用户逐字（「更新所有项目的版本和文档都从release0.01开始包括neuron 和 synapse」）＋ 承家族「版本口径统一」那一件，本条记**这一刀落了什么**、**crates.io 那一问**、**读数**，以及**仍然欠着的**.)

**落点（本刀新增，全部在隔离工作树 `feat/version-0.0.1-20261213`，基线 `d101c2f`）**：`Cargo.toml`〔`version = "0.1.0"` → `version = "0.0.1"`〕＋ `tools/acestep-candle-runner/Cargo.toml` ＋ `tools/acestep-candle-probe/Cargo.toml`〔两个独立工作区，同上〕＋ 两处子工作区 `Cargo.lock` ＋ 主 `Cargo.lock`〔`neuron` 与 `synapse-languages`／`synapse-modalities`／`synapse-privacy` 四行版本随 cargo 重写〕＋ `docs/package.json` ＋ `docs/package-lock.json`〔文档站自身版本〕＋ `docs/.vitepress/config.ts`〔nav 中英两面 `text: 'v0.1.0'` → `'v0.0.1'`〕＋ 本文件这一条。

**crates.io 那一问（降版本前的必答题）**：五个名字逐个查 crates.io API —— `neuron` 在 crates.io 上**是别的项目**（owner `secbear`、repository `github.com/secbear/neuron`、描述 "Composable async agentic AI framework for Rust"），`synapse` **也是别的项目**（owner `ciresnave`、repository `github.com/ThinkersJournal/synapse`）⇒ ⇒ 本仓这两个包**从未在 crates.io 发布过**（名字被占，连发都发不上去）；`synapse-privacy`／`synapse-modalities`／`synapse-languages` 在 crates.io 上**根本不存在**（API 逐字回 `crate ... does not exist`）⇒ ⇒ 五个包**全都没有「已发布过的版本号」要保** ⇒ ⇒ 「crates.io 不许重发已发过的号」**不拦这一刀**。⚠️ 反面也要记：**正因为这两个名字被别人占着**，本仓真要发上 crates.io 得先改名（那一格不在本刀）。

**其余读数**：`cargo check --offline` EXIT=**0**（3m08s）｜`cargo test --offline --lib` **1219 passed / 0 failed / 17 ignored**（EXIT=0，78.34 s）｜文档站 `npm ci` ＋ `npm run build` 双 EXIT=**0**（构建产物逐页命中 `v0.0.1`、`v0.1.0` **零命中**）｜**未推远端、未合 master** ⇒ ⇒ CI 没跑 ⇒ ⇒ 全部读数是**主机级**。

⚠ **本刀的诚实边界**：❶ **crates.io 那一格只判了「有没有发过」**，没判「能不能发」（名字被占 ⇒ 发不上去）⇒ ⇒ 真要发布得先改名 ＋ 走一次 `cargo publish --dry-run`；❷ **本仓 `tools/acestep-candle-*` 两个独立工作区只做到了 lock 落盘**（`cargo metadata --offline` 因缓存里缺 `enum-as-inner v0.6.1` 而**退出 101** —— **既有条件**、不是本刀引入的）⇒ ⇒ 那两个工作区**本轮没编过**；❸ **neuron 这条分支的 `Cargo.lock` 记的是 synapse 三个成员 crate 的版本号** ⇒ ⇒ 它**只能对着「synapse 已改到 0.0.1」的树生成**（本刀是把 `neuron/.worktrees/synapse` 那个 junction 临时指向 synapse 的隔离工作树跑出来的）⇒ ⇒ **合并顺序：synapse 先合、neuron 后合**（否则 neuron 仓的 `--locked` 构建会红）；❹ **跨仓 path 依赖全部不带 version 约束**（`neuron = { path = "../neuron" }`／`synapse = { path = "../synapse" }`，逐条核过十几处）⇒ ⇒ 编译面不破，但**那些仓的 Cargo.lock 也会跟着变**；❺ **Android versionCode 与版本名一一对应（0.0.1 ↔ 1）**归「移动端正式签名与 versionCode 抬升」那一刀，**本刀不碰 Gradle**；❻ **运行时自报版本自动跟随 manifest**（`neuron::VERSION` ＋ `src/server/handlers.rs:96` 都是 `env!("CARGO_PKG_VERSION")`）⇒ ⇒ 不必另改代码。

❼ **台账**：本条占 **U+3B51（㭑）**，取号按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3B51`（家族根 `C:\Projects\iBLOC`、深度 7、**356 本** AGENTS.md ＋ 本仓三面）⇒ ⇒ **字形命中 0 ／ 码位串命中 0 ⇒ CLEAN（真空闲）**；**负控** U+3B50（㭐）字形命中 21 ／ 码位串命中 49 ⇒ ⇒ 扫描器**不是恒零的假读数**；下一枚候选 **U+3B53 已被占用**（码位串命中 25）⇒ ⇒ 号落在 U+3B51。**本刀只占这一枚号**（家族口径：一刀一号、跨仓同号）。

**Updated**: 2026-12-20 (㳚 **「兄弟仓「端脑」残留清理 ＋ 跨仓闸扩面 —— 而这一刀真正的收获:**「**顶层目录没人交代 ⇒ ⇒ 闸就恒红** —— 红上加红不是「更严」，是**信号失效**」**」** —— 本条记**落了什么**、**真撞**、**读数**，以及**仍然欠着的**.)

> 信封：epoch=2026-12-20 | authority=measured | scope=project | source=用户 2026-12-16 逐字（「端脑的概念已经没有了及时清理ui和文档中的过时内容」）＋ 父仓 U+3C07 条（shadow 侧那一刀） | 改动=neuron〔**改** `AGENTS.md`（本条）；本仓那一刀的落点见 ①〕 —— **本刀只动本仓这一棵隔离工作树**：未改本仓 master 的任何文件（主检出的在飞改动是别的会话的）、未推远端、未改任何版本号、未改 API 契约 | 读数=见 ③ | status=active | supersedes=none

① **✅ 这一刀落了什么** —— 本仓清掉 **5 个文件** —— `scripts/probe-device-asr.ps1`（4 处）＋ `src/asr/registry.rs`／`src/capabilities/payloads.rs`／`src/tts/registry.rs`（各 1 处）｜`models/README.md` 那一处按**史证词形**处理（「端脑」→「端脑仓」）—— 它记的是**当时那个已废除的仓**，不是今天的事实｜**本仓同时是 G2 的落点**：`fixtures/`（golden 测试数据）／`perf/`（性能读数账本）／`tools/`（两个真 Rust 探针 crate）三个顶层目录原先**两头不靠**（既没被扫也没被排除）⇒ ⇒ 跨仓闸恒 EXIT=1 ⇒ ⇒ 登记为「被扫（tools）／刻意不扫（fixtures、perf）」⇒ ⇒ 缺口 3 处 → **0 处**｜**同刀的另一半**：父仓 shadow 的闸侧 ＋ 脑仓那份引擎副本 —— 详见父仓 U+3C07 条

② **⚠ 真撞** —— ❶ **「不合 master／不推远端」这条约束，磁盘上没被守住** —— 本刀的十仓改动在 2026-12-16 23:28 前后**已各自合进 main／master**（逐仓 `merge-base --is-ancestor` 实测全部为真）⇒ ⇒ 其中三条分支还在 2026-12-18 被推到 origin ⇒ ⇒ 本条**如实记**：这是上一阶段的状态，不追认成「未合」｜❷ **兄弟仓那几本账本此前没有本刀的条目** —— 九个清理 commit **一个都没带 AGENTS.md** ⇒ ⇒ 落点只有父仓那一本（U+3C07）⇒ ⇒ **本条补上**（本刀在兄弟仓这一侧的取号与落笔）｜❸ **取号：家族最高水位已被并发刀抬到 U+3CD8**（neuron 那一本）⇒ ⇒ 官方 `--next` 的八枚候选窗（U+3CD1–U+3CD8）里 U+3CD7／U+3CD8 已被占、U+3CD9 已被别处「说过话」（码位串命中 22）⇒ ⇒ 按「取家族最高水位之上」的纪律改取窗**之上**的第一枚 **U+3CDA**（字形 0 ／ 码位串 0 ⇒ CLEAN）｜❹ **父仓那本里的本刀条目是 U+3C07**（2026-12-16 已提交）⇒ ⇒ 按「只追加不改写」**不许改** ⇒ ⇒ 于是本刀在**兄弟仓这一侧**是**第二次取号**（U+3CDA）—— 如实记：这不是同一枚号｜❺ **lance-graph／encephalon／mcp-wasm 三仓没有台账载体**（lance-graph 的 AGENTS.md 是 GitHub 社区指南「Repository Guidelines」；encephalon／mcp-wasm 无 AGENTS.md）⇒ ⇒ 按家族先例（synapse U+3B5F 条记 ziti-rust：「该仓那一侧**无处可写** ⇒ ⇒ 本条**记在配对那一侧**」）⇒ ⇒ 它们的落点记在本条与交回报告里（各仓分支与提交 sha 逐条在报告里）

③ **⚠ 读数与权威等级** —— ❶ **闸级（主机级，2026-12-20 在当前 master 上复跑）✔** —— 跨仓 legacy 闸普通跑 ⇒ ⇒ **EXIT=0**（「✓ 全绿（扫了 18 个仓 / 2308 个文件）」／「未登记的仓数为 0」）｜跨仓闸 `--self-test` ⇒ ⇒ **EXIT=0**（「✓ 自检：18/18 仓全绿」＋「清单负控：3/3 通过」）｜端脑残留闸普通跑 ⇒ ⇒ **EXIT=0**（「✅ 绿：判据 6/6 通过 ｜ 扫了 2341 个文件」，**干净检出**上跑）｜脑仓自有 legacy 闸 ⇒ ⇒ **EXIT=0**（「✓ 残留 0 处（扫了 399 个文件 / 5 个目标」）＋ `--self-test` **10/10**｜❷ **变异级（判据有没有牙）✔ —— 三条全部 EXIT=1**（在**暂存副本**上做，跑完还原并核对 sha256 一致）｜**M-A** 掏空跨仓闸的「端脑」这一族（`hasEndbrain` 恒假）⇒ ⇒ 「✗ **判据探针失明**（这一族咬不住自己的坏样本 ⇒ ⇒ 判据被掏空／恒真）」｜**M-B** 掏空端脑残留闸的 R1 判据（`findCnTerm` 恒空）⇒ ⇒ 「✗ 红：判据 3/6 通过 ｜ 违规 3 条」＋「[R1] shadow:(探针)」｜**M-C** 注入一句真「端脑」（synapse 替身 `src/tenant.rs`）⇒ ⇒ 「✗ 残留 1 处 —— 「cortex」／「端脑」出现在活代码里: src/tenant.rs:188」｜❸ **台账级 ✔** —— 落笔前 `scripts/check-ledger-codepoint-take.mjs --verify U+3CD9 U+3CDA U+3CDB`（家族根 `C:\Projects\iBLOC`、Depth 7、303 本 AGENTS.md ＋ 本仓三面）⇒ ⇒ **U+3CDA 字形命中 0 ／ 码位串命中 0 ⇒ CLEAN（真空闲）**；同一遍的**负控** U+3CD0（㳐）字形命中 **55** ／ 码位串命中 **63** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔｜❹ **构建级** —— 见交回报告（本仓那一行读数在报告里；未跑到的项写「未测到＋缺什么数据」）｜❺ **真机级／CI 级 —— 未测到**（本刀只动文案／台账／闸脚本，不涉及设备面；**未推远端** ⇒ CI 无从跑起）

④ **⚠ 仍然欠着的** —— ❶ **拉丁族散文仍是看得见的缺口**（`telencephalon` 散文形态）⇒ ⇒ 归端脑残留闸 R2 族按仓按文件形态级白名单逐项判 ⇒ ⇒ 下一刀｜❷ **prefrontal 的 7 处 `:60080` 硬编码**（`src/bin/shadow-bench.rs:11`／`src/cluster/task_client.rs:135,250,274`／`src/engine.rs:54`／`src/memory.rs:201`／`src/server/openai_api.rs:105`）⇒ ⇒ R3 端口族的清法是 B2 批次（端口默认值的产品裁决）⇒ ⇒ 本刀只扩 R1／R2 两族 ⇒ ⇒ **留债**｜❸ **`register_as_lobe_to_telencephalon`**（prefrontal `src/lib.rs`）是**公开 API 旧名** ⇒ ⇒ 改名＝改公开契约 ⇒ ⇒ 登记豁免并挂 B4｜❹ **端脑残留闸在主检出上仍会判红**（8634 条 R6）—— 根因是主检出里**未跟踪的 `artifacts/` e2e 产物**（gitignore 内）被文档面扫到 ⇒ ⇒ 不是代码残留；干净检出上 EXIT=0 ⇒ ⇒ 要在主检出上也绿，需要给文档面加一条 EXCLUDE（**属判据族文件** ⇒ ⇒ 本刀不动）｜❺ **三本账本没有载体**（amygdala／lance-graph／mcp-wasm／encephalon）⇒ ⇒ 下一刀若要「每仓一本账」，得先立载体

⑤ **⚠️ 圈码** —— 本条占 **U+3CDA（㳚）** —— 官方口径（`shadow/scripts/check-ledger-codepoint-take.mjs --verify`，家族根 `LEDGER_FAMILY_ROOT=C:\Projects\iBLOC`、Depth 7，**落笔前**那一遍才作数，2026-12-20）⇒ ⇒ 家族最高水位 **U+3CD8**（neuron 那一本）⇒ ⇒ 官方八枚候选窗（U+3CD1–U+3CD8）顶枚已被占 ⇒ ⇒ 取**家族水位之上**的第一枚 **U+3CDA** ⇒ ⇒ 字形命中 **0** ／ 码位串命中 **0** ⇒ ⇒ **CLEAN（真空闲）**；同一遍的**负控** U+3CD0（㳐）字形命中 **55** ／ 码位串命中 **63** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔｜⚠️ 取号纪律：占用即占号，预留也算；**每刀都要重新逐枚双查**，不能复用上一刀的结论（上一刀那枚 U+3C07 已低于此刻的家族水位 ⇒ ⇒ 按「只追加不改写」不改它，另取新号）｜⚠️ **本条不写别的裸号当候选**（写出来＝占号）｜⚠️ **字形由码位算出**（`String.fromCodePoint`），不凭手打

**补节（承 U+3CDA）—— 把这一刀送进默认分支（合线 ＋ 推送 ＋ 三处 sha 读回）** —— 本节**只追加**，不改写上面任何一字。

> 信封：epoch=2026-12-20 | authority=measured | scope=repo | source=用户逐字（「已交卷完成的任务分支即刻合并进默认分支并提交（含推远端），不再攒着等批量清理」） | 读数=见下 | status=active | supersedes=none

❶ **合线（在隔离工作树里做，主检出一个字节不许碰）** —— 工作树 `C:\Projects\iBLOC\neuron\.worktrees\merge-endbrain-ledger-20261220`（分支 `merge/endbrain-ledger-20261220`，基点＝**合线前的远端 `origin/main`＝`f4743d1`**）｜`git merge-tree --write-tree` 预演 **EXIT=0**（零冲突，结果树 `7bb2637`）｜`git merge --no-ff` ⇒ ⇒ **合并提交 `cfd70fc4a8a4626009ae540c1ca4509b1b08d735`**（双亲 **`f4743d1`** ＋ **`9adbb3e`**）｜净内容＝**`AGENTS.md` +14 行**（＝本条那 14 行正文）｜结果树 `7bb2637` 与预演树**逐字相同**｜冲突标记 `<<<<<<<`／`=======`／`>>>>>>>` 各 **0**｜**未改任何版本号｜未增删任何端点｜未碰任何产品代码**。

❷ **主检出的在飞面：逐件一件未碰** —— 合线**前**取 neuron 主检出 **131 个在飞文件**的逐件 SHA-256 并汇总成摘要 **`CE629EF718E55E6DD17247E4746C1C5E6FB78FAD0D2487DE48D2723C101BED78`** ⇒ ⇒ 合线**后**再取 ⇒ ⇒ **摘要逐字一致**；`git status --porcelain` 仍 **14 项**（12 已修改 ＋ 2 未跟踪）⇒ ⇒ 合线与推送**都在隔离工作树里做**，主检出**一字节未改**。

❸ **闸读数（相对基线零新增红）** —— ❶ **neuron 自有闸**：`scripts/check-engine-recommendation-contract.mjs` ⇒ ⇒ **EXIT=0**；`--selftest` ⇒ ⇒ **13/13 全绿，EXIT=0**（本刀只改台账 ⇒ ⇒ 推荐面零影响）｜❷ **shadow 台账三闸（在 `origin/master`＝`2bdfabaa` 的干净检出 `.worktrees/gate-check-2bdfabaa` 上跑）** —— 撞号 `check-ledger-codepoints.mjs` ⇒ ⇒ **EXIT=0**（工作树／索引／提交树三面各 **1216** 条条目零违规；既存撞号 48 条豁免＋234 处歧义引用＝基线豁免的那笔债 ⇒ ⇒ 本条不重复红）｜可读性 `check-ledger-readability.mjs` ⇒ ⇒ **EXIT=0**（三面各 **6/6**）｜替换字符 `check-replacement-chars.mjs` ⇒ ⇒ **EXIT=1** ＝ 检出 **37** 处／共 **89** 个／基线登记 **34** 处／**未登记 3 处**（`AGENTS.md|a2878c8e9c1ffc10`／`AGENTS.md|3f0316c10ad5cd18`／`shadow-desktop/src-tauri/src/lan_shared/client.rs|c184b9dab78ec4b8`）⇒ ⇒ **与基线同一批 3 处**（基线就红 ⇒ ⇒ 本条**零新增红**；那 3 处是**既存欠账**，本条不认领、也不替它洗白）｜❸ **内容级就位门禁**：`node C:/Projects/iBLOC/build-20261219/iso/n1/master-readiness.mjs --ref 2bdfabaa` ⇒ ⇒ **EXIT=0**（G1–G5 五组全绿）｜❹ **取号闸（落笔后那一遍）**：`shadow/scripts/check-ledger-codepoint-take.mjs --verify U+3CDA U+3D08` ⇒ ⇒ U+3CDA 字形命中 **14** ／ 码位串命中 **44**（命中点里**包含本条自己**的隔离工作树副本 ⇒ ⇒ 属「**自己占自己**」；合线前那一遍＝字形 **12** ／ 串 **38**）｜**负控** U+3D08 字形 **31** ／ 串 **83** ⇒ ⇒ 扫描器**不是恒零的假读数** ✔。

❹ **推送与三处 sha 读回** —— 走一次性 `-c http.https://github.com.proxy=` 直连（**两个 gitconfig 一个字未改**）｜**只推默认分支那一条远端引用**（`HEAD:refs/heads/main`；不建 PR／不发 Pages／不删分支／不动别的远端引用）｜远端回执 **`f4743d1..cfd70fc  HEAD -> main`**（快进，非 force）｜**三处 sha 逐字一致**：`git ls-remote origin refs/heads/main` ＝ `refs/remotes/origin/main` ＝ **隔离工作树 HEAD** ＝ **`cfd70fc4a8a4626009ae540c1ca4509b1b08d735`** ✔｜**祖先判定**：`merge-base --is-ancestor cfd70fc4 refs/remotes/origin/main` ⇒ ⇒ **EXIT=0**；同法对分支尖端 `9adbb3e` ⇒ ⇒ **EXIT=0**｜⚠️ **本地 `main` 指针刻意留在 `f4743d1`** —— neuron 主检出的在飞面（14 项）绑在它上面 ⇒ ⇒ 移动指针会让 `git status` 的语义翻转（`M` 变反向差异）⇒ ⇒ **在飞面读数会被污染** ⇒ ⇒ 故只读回 `ls-remote` ＋ `refs/remotes/origin/main` 两处，并加**祖先判定**兜底。

❺ **本刀的口径与边界（与在跑那把的分界）** —— 这一刀**只做搬运与合线**：判定以**「内容在不在默认分支」**为准，而不是「分支尖端在不在」⇒ ⇒ shadow 侧四条候选（`merge/desktop-chat-routing-20261220`／`merge/pet-window-20261220`／`feat/remove-weight-shift-20261220`／`tmp/land-companion-video-20261218`）经**逐文件净新增行**核对**净新增全部为 0** ⇒ ⇒ **已在 master，无需合**（差异只在两本台账与一份报告文档的措辞，且 master 侧是**订正后的新版**）⇒ ⇒ **shadow 本轮零提交、零推送**｜`feat/auto-20261220-1a90536c` 实测**仍带 devices 一族净新增**（master 尚无）⇒ ⇒ **只报告、保留，不合**（它对应的代码那把还在跑）｜mirage `feat/auto-20261220-146b8a61` 是**在跑那把**，本刀不碰｜**本刀不删任何分支或工作树**（清理归另一把）。

❻ **「哪些内容要等下一个包才带得上」** —— 本次合线进默认分支的内容**只有 `AGENTS.md` 那 14 行台账** ⇒ ⇒ 它**不是任何编译输入** ⇒ ⇒ **不进任何二进制包**（既不进当前在编的包，也不构成下一包的门槛）｜**要等下一个 Windows 整包才带得上的是 master 上别的刀的内容**（相机取像搬进 Rust 原生层 `87def0d3`、崩溃修复、ACP 派活等）—— 当前在编的整包基点是 **`996ddcb6`** ⇒ ⇒ 它**不含** `996ddcb6` 之后的任何 master 内容 ⇒ ⇒ 出货那一格须在**含本轮 master 的下一次整包**上取。

**Status:** READ-ONLY contributor reference. Updated 2026-12-12 (**「ACE-Step v1 3.5B 的 candle 链整条跑通：中文歌词在 candle 上真的生成了非静音音频，并与官方 PyTorch 参照逐点对齐」** —— 而这一刀真正的收获：**「跑通」与「对得上」是两件事** —— 用户逐字（「继续」×N；承接「candle 路线一次排完、不设中途止损点」的定）＋ 承上一刀（可行性探针 ＋ 规范 v1）。

**实现落点（本刀新增，全部在隔离工作树 `feat/music-impl-20261211`，基线 `8a9696b`）**：`src/music/acestep/`（`ops.rs` 手写原语／`weights.rs` mmap ＋ F32 装载／`config.rs`／`scheduler.rs` FlowMatchEuler ＋ APG／`dit.rs` DiT 主干／`text.rs` UMT5 文本塔／`lyrics.rs` 拼音＋BPE＋Conformer 歌词塔／`dcae.rs` DCAE 解码器／`vocoder.rs` 声码器／`wav.rs` WAV 封装／`data/` 歌词分词表）＋ `src/music/{mod,registry,handler,ace_step_runtime,mock}.rs` ＋ 接线（`src/lib.rs`／`src/capabilities/api_style.rs` 新增 `openai_music()`／`src/server/{state,handlers,mod}.rs` 的 `POST /v1/audio/music`）＋ 判据（`tests/acestep_music_lyrics.rs` 4 条 ＋ `fixtures/acestep-music-lyrics-golden.json`）＋ 常驻闸（`scripts/check-acestep-music-parity.py`）＋ runner（`tools/acestep-candle-runner/`，**独立 workspace**，因为 neuron 本体的 `cuda` feature 编不过 ⇒ ⇒ 见诚实边界）。

**参照与移植分开记账（硬约定）**：**参照＝官方 PyTorch**（`C:\t\acestep-probe\ref_lyrics_f32\`：load 53.79 s／generate 5.799 s／峰值 RSS 7917 MB／CUDA peak allocated 15.344 GB／`ref.wav` 9.938141 s／44.1 kHz／双声道／438,272 帧／RMS 0.132407／peak 0.669317）｜**移植＝candle 产物**（下面那行）。

**candle 产物读数（RTX 3090，**不是** PyTorch 参照）**：WAV `C:\t\acestep-run\final_parity\candle.wav`（1,753,132 B）｜时长 **9.93814058956916 s**｜采样率 **44,100 Hz**｜**双声道**｜**438,272 帧**｜**RMS 0.13240259783377692**｜**峰值 0.6692800521850586**｜非零占比 0.99968｜**步数 8**（guidance 区间 [2,6) 做 APG）｜**每步耗时**：cond 60–75 ms／uncond 71–88 ms／采样器 step 0.11–0.21 ms｜**整段 generate 1.93 s**（装载 5.08 s）｜**显存峰值 18,367 MiB**（基线 1,243 MiB ⇒ 净 17,124 MiB／卡上共 24,576 MiB）｜**进程峰值工作集 8,207 MiB**（mmap 的权重页）｜产品路径（自播种 xoshiro256＋Box-Muller，seed 42）：RMS 0.10852／peak 0.89358。

**对账读数与容差（闸 `scripts/check-acestep-music-parity.py`）**：两边喂**同一份初始噪声**（参照那份，逐位相同 max_abs 0.000e+00）⇒ ⇒ 差异只可能来自算子实现。**逐步张量 35 项全 OK**：最差 rel_l2 **5.445e-05**（容差 2.000e-02）／最差 max_abs **1.628e-03**（容差 1.000e-02）；**音频 2 项全 OK**：ch0 max_abs 1.862e-03／rel_l2 8.511e-04／**corr 0.99999965**；ch1 max_abs 1.099e-03／rel_l2 5.489e-04／**corr 0.99999986** ⇒ ⇒ **退出码 0（对账通过）**。**变异级✔**：把 `vocoder.rs` 的 replicate padding 改回「只补右边」⇒ ⇒ **退出码 1（红，红在「音频 FAIL：帧数/声道 (436736, 2) vs 参照 (438272, 2)」）** ⇒ ⇒ 复原后**退出码 0** ⇒ ⇒ 尺子有牙；⚠ 变异**只红在音频那一段**（逐步张量那一段照绿）⇒ ⇒ **把音频对账并进闸是必要的**（否则声码器那一层是盲区）。

**这一刀抓到的三个真错（全部对着上游源码／官方卡逐条核实，不是猜）**：❶ **`proj_in` 的 GroupNorm 两处口径都错**：上游 `torch.nn.GroupNorm(32, 2048, eps=1e-6)` 的统计量轴是「组内通道 × 全部空间」且用的是**方差**；本仓原先手写的那一版归一化轴只覆盖通道、用的是**二阶矩** ⇒ ⇒ 改走 `ops::group_norm`（语义与 torch 逐字一致）⇒ ⇒ **step0 的 DiT 输出 rel_l2 从 9.161e-02 掉到 7.991e-07**（这一处就是「9% 偏差」的根因）。❷ **UMT5 文本塔的激活是 `gelu_new`（tanh 近似），不是精确 erf**：`umt5-base.config.json` 的 `dense_act_fn = "gelu_new"` ⇒ ⇒ 文本塔输出 rel_l2 从 8.555e-04 掉到 **2.089e-06**（两者在 |x|≈2 附近差 ~1e-3 绝对 ⇒ 12 层堆起来就是这个量级）。❸ **声码器 stem 的 replicate padding 只补了右边**（`cat([x, &right])`）⇒ ⇒ k=7 卷积的输出**整体右移 3 个采样点** ⇒ ⇒ **幅度谱／包络照样对得上（log-spectral corr 0.9995、包络 corr 0.9927）但波形逐点对不上（corr 0.004）** ⇒ ⇒ 这就是「幅度对、相位错」的成因；改成左右各补 3 之后：骨干 rel_l2 **7.569e-05**／lag 0 corr **0.9999999971**，波形 corr **0.99999965**。❹ 另有一处**性能**实错：candle 的 `Conv1d` 对 `groups > 1` 会把输入**切成 groups 份逐份卷**（GLUMBConv 的 depth_conv groups ＝ 2×hidden ＝ **20480**）⇒ ⇒ 单步 decode **18.6 s**；改走手写 depthwise（零填充 ＋ 逐 tap 广播乘 ＋ 累加，语义与 torch 一致）⇒ ⇒ **单步 decode 70 ms**（整段 228 s → 2.1 s，**107×**）⇒ ⇒ 这一处不改，「能跑」也是跑不动。

**顺带修掉的两处产品面缺陷**：❶ **立体声 WAV 落盘布局错了**（此前写的是 planar ⇒ ⇒ 标准播放器放是错的）⇒ ⇒ 改成交错 ⇒ ⇒ 与官方参照（soundfile）逐字节同形；❷ **对账闸的语义**：「音频帧数／声道不符」此前判「判不了」⇒ ⇒ 改判**红**（长度不符本身就是缺陷）。

**其余读数**：`cargo check --offline --features candle --lib` EXIT=**0**｜`cargo test --offline --features candle --test acestep_music_lyrics` **4 passed / 0 failed**｜`cargo test --offline --features candle --lib` **1189 passed / 0 failed / 16 ignored**（EXIT=0，50.60 s）｜**未推远端、未合 master** ⇒ ⇒ CI 没跑 ⇒ ⇒ 全部读数是**主机级**。

⚠ **本刀的诚实边界**：❶ **neuron 本体的 `cuda` feature 编不过**（既有缺陷 `src/bench/model_matrix.rs:236`，master `68a7471` 同样存在，那个文件归另一笔、不可碰）⇒ ⇒ GPU 实跑走的是**独立 crate** `tools/acestep-candle-runner/`（实现本体仍在 `src/music/acestep/`，runner 只是 `#[path]` 引它）⇒ ⇒ 这是**绕开既有缺陷**，**不是修好它**；❷ **产品路径的 HTTP 面没起过服务**（`POST /v1/audio/music` 只做到编译面 ＋ 契约面 ⇒ ⇒ 真 HTTP 读数**未测到**，原因＝真机权重 8.26 GB 且启动路径未接）；❸ **手机档仍 no-go**（8.26 GB 权重 vs 仓里「手机 ≈ 4–5 GB 常驻」的实测口径）；❹ **词级时间戳未实现**（上游要 CTC 头 ＋ 词边界头，`aux_ctc.*` 未实现）⇒ ⇒ 规范 v1 的 `lyrics_timestamps` 那一格**恒为 null**；❺ **MP3／FLAC 响应格式未实现**（回包 `format` 只有 wav）；❻ **两步走（先写词再作曲）的接线改动只交回、不代改**：请求 ＋ 最小改法见 `docs/superpowers/architecture/2026-12-12-music-two-step-wiring-handoff.md`（**该目录被 `.gitignore` 排除** ⇒ ⇒ 只落在工作树里）⇒ ⇒ **telencephalon／temporal 两仓本刀一字未改**；❼ **取件来源**：权重从**魔搭镜像**取（hf-mirror 的 `/resolve` 被共享 IP 限流 429）⇒ ⇒ 四件 safetensors 的 sha256 与 HF 仓的 lfs oid **逐字节一致**；❽ **台账**：本条占 **U+3AFC（㫼）**，取号按 `LEDGER_FAMILY_ROOT=C:\Projects\iBLOC` 双查 CLEAN（码位串与字形各查一遍）。

Updated 2026-12-11 (**「ACE-Step v1 3.5B 在 neuron 的 candle 可行性探针跑完了：落位按现有约定、candle 只跑通到文本塔、完整路径 27–41 人日、手机那格 no-go」** —— 而这一刀真正的收获：**「candle 能不能跑出 ACE-Step 音频」这句话今天还没有证据；能证明的是「官方 PyTorch 参照在本机 CPU 上跑出了音频」⇒ ⇒ 墙不在算力（10 秒音频 8 步 3.55 s），在移植量** —— 用户逐字（「先做一笔可行性探针：neuron 现有 candle 后端到底能不能把首选模型 ACE-Step v1 3.5B 端到端跑起来、产出一段短音频」）＋ 承上一刀（规范 v1 ＋《颞叶音乐能力接线设计》）。
**候选与许可（9 个候选逐个有官方来源与商用结论）**：ACE-Step v1-3.5B（**Apache-2.0**，能商用；官方模型卡 `language` 表含 **zh** ⇒ ⇒ 中文歌词可支持，但官方自陈**中文说唱偏弱**；官方 `ace_step_transformer/config.json` 有**独立 `lyric_encoder`**（vocab 6693）⇒ ⇒ 歌词是一等输入；`music_vocoder/config.json` 采样率 **44100**）｜YuE s1-7B ＋ **s2-1B**（**Apache-2.0**，能商用；s2 的 `language` ＝ en/zh/ko/ja；⚠️ 是**纯 Transformer LM**（`LlamaForCausalLM`）⇒ ⇒ 与 ACE-Step 的 DiT **是两条不同的移植路线**）｜DiffRhythm-full（**Apache-2.0**（**LICENSE 原文实读**；⚠️ 模型卡 frontmatter 把 `license_name` 写成 `stable-audio-community` 是**错标**）；zh/en；**4m45s**；⚠️ 官方 README 的「Support local deployment」**还没打勾**，且权重是 **`cfm_model.pt`（PyTorch .pt，不是 safetensors）** ⇒ ⇒ neuron's「只吃 safetensors」口径对它不成立）｜HeartMuLa-oss-3B（**Apache-2.0**；multilingual/zh/en/ja/ko/es；3.94 B 参数／仓 15.75 GB ⇒ ⇒ 体量比首选大一倍）｜Stable Audio Open 1.0/Small（社区许可，**年营收 < 100 万美元**可商用、须注册、须显著署名「Powered by Stability AI」、禁止用其输出训练基础模型；**唯一有官方 TFLite 移动端导出**（`tflite-arm-path/`）⇒ ⇒ 移动端那一档的候选；⚠️ **LICENSE 原文本轮 gated 未取到** ⇒ ⇒ 商用结论标「**未测到＋原因**」）｜**排除**：Meta MusicGen／AudioGen（**CC-BY-NC 4.0**，非商用）｜SongGeneration／LeVo（**MIT 外壳 ＋ 单条商用禁令**，逐字「refrain from using it for any commercial or production purposes under any circumstances」）｜Mureka（闭源，**数据出境美国** ＋ ToS 3(a)「personal, non-commercial use」摩擦 ＋ 无 indemnity）⇒ ⇒ **质量好不能豁免许可**。

**后端判定（八个既有后端逐个判，结论：无一开箱即用 ⇒ ⇒ 停在设计层）**：`ort` ⚠️**部分能跑**（图执行通用——`OrtSessionRunner` 是 trait；**但** session 抽象只回 `(Vec<f32>, Vec<i64>)` 单输出 ⇒ ⇒ 多输出 DiT 跑不了，且 `OrtVisionRuntime` 是视觉专用）｜`tract` ⚠️**能跑**（图通用 ＋ 纯 Rust ⇒ 发行包不必带 onnxruntime.dll ⇒ ⇒ 移动端更轻；**但**图优化在内存压力下过不去）｜`candle` ⚠️**最可行**（**仓里已有同形先例**：`imagegen/moss_image/` 手写了 DiT ＋ 文本塔 ＋ VAE ＋ scheduler ⇒ ⇒ 「把扩散音乐栈搬进 candle」这件事本仓做过一遍 ⇒ ⇒ 工作量可估；代价是**移植量级**）｜`litert` ❌（注册表只有 gemma3-1b/phi-4-mini/qwen2.5-1.5b）｜`mnn` ❌（只跑 `MNN::Transformer::Llm`）｜`llamacpp` ❌（只跑 llama 架构，无音乐 GGUF 上游）｜`mistralrs` ❌｜`sherpa` ❌ ⇒ ⇒ **不擅自新增依赖、不擅自装新运行时、不写半截实现**；「要跑它需要什么」已写清：**首选 candle ＋ 手写 DiT 移植**（ACE-Step 四组件）、**备选 tract/ort ＋ 上游 ONNX 导出**（⚠️ 需 Python 侧导出工具链 ⇒ ⇒ 违反「不擅自装新运行时」⇒ ⇒ 只能作请求）。

**模型类型轴的裁决**：音乐类型落在**能力轴（`EngineType`）**这一层——**不是** `SupportedModel` 那一层、**不是** `CapabilityCatalog` 那一层 ⇒ ⇒ 名字 **`music`**，与 `imagegen`/`vad`/`ocr` 平级（**跟既有平级项对齐，不新造词**；落盘 `<root>/music/<id>`）⇒ ⇒ **第二层不许动**（没有可服务的音乐模型之前加变体 ＝ 目录里明明有的能力）。**给「模型权重库目录规范与迁移」那一笔的请求 ＋ 最小改法**：类型段多 `music/`、`preferred_weight_extensions` 补 `Music` 那一臂（否则**编不过**）、sha256 manifest 的遍历入口改成按 `EngineType` 枚举逐档扫（⇒ ⇒ 新增一档自动被覆盖）⇒ ⇒ **本笔不越界改那些文件**。

**《音乐生成接口与数据结构规范 v1》落成**（`docs/superpowers/architecture/2026-12-11-music-generation-interface-spec-v1.md`）：端点 `POST /v1/audio/music`（归既有 `/v1/audio/*` 那一族）；请求 14 字段／产物 18 字段 ＋ 两份 JSON schema ＋ 歌词格式冻结（段落标签 ＋ 半角 `;` 分隔 ＋ 禁中文标点）＋ 11 种错误与失败模式（**404 点名不命中／500 OOM 带字节数／403 许可限制推理前拒绝／400 歌词不合规／200 截断带 `duration_truncated`**）＋ 版本策略（**枚举加取值也算破坏性**）＋ MIDI/LRC **只预留不实现**（首选候选未测到能出 ⇒ ⇒ v1 产物是音频）⇒ ⇒ **实现那一刀照它落即可，不必再定接口**。**读数**：**未跑 cargo test**（本刀**一行代码都没改** ⇒ ⇒ 没有测试读数，不写编造的「N passed」）｜**网络通道**：本机 `huggingface.co` **TLS 全面失败**（curl exit 35）⇒ ⇒ 所有 HF 事实读的是 **`hf-mirror.com`** 镜像（与源站同仓同元数据，**不是**逐字节同一响应体）；`raw.githubusercontent.com` 同样 exit 35、`api.github.com` 触发速率限制。
**追加候选 MiniMax Music 3.0（用户点名 ⇒ 以第一手来源逐条复核）**：`MiniMaxAI/MiniMax-Music3`（`gated=false`，sha `1b525ccb…`，仓占用 **62.6 GiB**）｜许可＝自定义 **`MiniMax-Music3 Community License`**（LICENSE **7373 B 逐字读到**）⇒ ⇒ **能商用、能再分发权重**（首段逐字授予 publish／distribute／provide copies）⇒ ⇒ **但背 4 条义务**（商业 UI **显著显示「MiniMax-Music3」**／**年营收 >2000 万美元须事前书面授权**（`api@minimax.io`）／向第三方提供生成能力须建**防侵权保障体系**且不得弱化或绕过／违反须**赔偿并免责**）＋ `Exhibit A` AUP（19 条，含军事用途禁用）；⚠️ **输出归属**与「输出可否用于训练他模型」**许可未表态** ⇒ ⇒ 商业化前要法务判；⚠️ **HF 元数据没有 `license` 字段** ⇒ ⇒ 自动采集许可的流程会取到空值 ⇒ ⇒ 必须直读 `LICENSE`；架构＝**8B Global LLM ＋ 0.6B Local LLM ＋ 2.4B Flow-Matching ＋ 123M Flow-VAE ＋ 8 层 RVQ**（四处一致）⚠️ **官方自相矛盾两处**（基座：博客写 Qwen3.5-8B vs 模型卡＋LICENSE＋仓库 config 的 Qwen3-8B；采样率：README 写 32 kHz vs `vocoder/config.json` 的 44100）⇒ ⇒ **按仓库配置那一侧设计**；规格＝**5 分钟整曲**（9,000 帧 @25 帧/秒）＋ 歌词一等输入 ＋ Structured Caption 三段式（**BPM/key 可配**，⚠️ 官方明说「生成式控制、非符号保证」）⇒ ⇒ **不许承诺「调子就是 C 大调」**；⚠️ **官方明文「Inference requires CUDA」**（CPU 跑不了）＋ **无任何官方移动端导出** ⇒ ⇒ **端侧那一格出局**；⚠️ **官方托管 API 自 2026-08-20 起付费档对新用户关闭、三个免费 id 停用**（官方文档逐字）⇒ ⇒ **在线服务对新装不可用，不许写成可选产品路径** ⇒ ⇒ **裁决：桌面 GPU 档的强备选，首选仍是 ACE-Step**。

**全局默认模型机制（新增要求 ① 的答案，逐字读源码）**：neuron 的「默认」有**三族**——**A 族**目录面**编译期常量**（`src/capabilities/catalog.rs:38` `DEFAULT_MODEL_ID = "minicpm5-1b"` → `src/models/supported.rs:504` `SupportedModel::DEFAULT`／`:1028` `is_default()` → `src/models/handlers.rs:121` 目录面按 id 后缀算 `is_default` → `src/llm/mod.rs:60` `ModelInfo.is_default`）**只覆盖 LLM 一档**，且 ⚠️ **运行时面不读它**（全仓**没有** `unwrap_or(DEFAULT_MODEL_ID)` 形态的读取 ⇒ ⇒ **LLM 那条腿不点名 model 也是报错**）；**B 族**运行时按能力 env 可覆盖（`src/chronos2/mod.rs:264-267` `default_model_id()` ＝ env `NEURON_CHRONOS2_DEFAULT_MODEL` → **硬编码回落** `"chronos-bolt-small"`）**只覆盖 chronos2 一档**；**C 族**＝**其余九档（TTS／ASR／RERANK／EMBEDDING／VISION／OCR／IMAGEGEN／VAD／DECISION）根本没有默认模型**（只有 `NEURON_<CAP>_RUNTIME` 选引擎 ＋ `NEURON_<CAP>_MODEL_PATH` 指权重，**模型 id 必须显式给**）⇒ ⇒ **结论：neuron 今天的「全局默认」是目录面的一次性提示（告诉客户端哪一枚是默认），不是运行时的解析规则**；另两个易混：`src/server/state.rs:1422` 的 `list_models()` 各档 `is_default: None`（**运行时注册面没有「默认」这个概念**）；`src/config.rs:98`／`:109`／`:147` 解的是「权重从哪个根找」，**与「用哪一枚模型」无关**。

**台账那一格（**不在本仓**）**：本刀的台账条目落在**端脑账本**（`telencephalon/AGENTS.md`），**本刀新取**（那条自记了一次换号）⇒ ⇒ ⚠️ **本仓（neuron）不落圈码条目，连那个号都不写**（理由：neuron 的 `AGENTS.md` 是 `**Status:** READ-ONLY contributor reference.` 开头的**散文式**文档，**不是台账条目体裁** —— 官方条目头形状是 `**Updated**: <日期> (<符号> **`（父仓 `scripts/lib/ledger-entries.mjs` 的 `ENTRY_HEADER_RE`，两种标题形状都认：`**Updated**:` 与 `**Updated:**`）⇒ ⇒ 本仓这份文件**切不出任何条目**（连 `**Updated` 这个前缀都没有）⇒ ⇒ 往里塞一个圈码字符只会变成「不是条目的正文」⇒ ⇒ **破坏判据的可判性** ⇒ ⇒ 「几本互不相同」这一格由**本刀只占一枚号**满足（不是每仓各占一枚）⇒ ⇒ 编号、落笔前后读数、命令与退出码**全见端脑账本那一条的 ⑤ 段**。

**ACE-Step 的 candle 可行性探针跑完了（这一刀）**：**落位**（按 `neuron/models` 现有约定，**不改约定本身**）—— `models/music/ACE-Music/ACE-Step-v1-3.5B/hf-bf16+f32/`（权重 **8,258,880,480 B**，四件 safetensors ＋ 8 个配置/分词器，文件合计 8,275,794,359 B）⇒ ⇒ 来源 `ACE-Music/ACE-Step-v1-3.5B`@`82cd0d7`、许可 apache-2.0，本机从**魔搭镜像**取（hf-mirror 的 `/resolve` 被共享 IP 限流 429）⇒ ⇒ 四件 sha256 与 HF 仓的 lfs oid **逐字节一致** ⇒ ⇒ 档位段名取 `hf-bf16+f32`（**这一件含两种 dtype**，清单生成器自算 scheme 就是 `bf16+f32` ⇒ ⇒ 目录名不许对权重说假话）⇒ ⇒ 类型轴加 `music`（`EngineType` 六处落点；`src/engine/registry.rs` 两处穷举面**如实返回 None**，不许别的引擎顶上）⇒ ⇒ 清单生成器 **EXIT=0**（19 件／权重 34,905,060,524 B／96 文件）⇒ ⇒ 三个上游同名 `diffusion_pytorch_model.safetensors` 按组件加前缀（约定：一个档位目录只装一件权重）。

**candle 侧走到哪一步**（探针在 `tools/acestep-candle-probe/`，**独立 crate** ＋ 独立 target，**零新增第三方 crate** ⇒ 它的依赖集是 neuron `Cargo.lock` 的**真子集**）：**Stage 1 清单 ＋ 算子映射**（判据是**权重自己的名字与形状**，不是读文档猜的）—— transformer 现成 815／适配 37／**手写 22**（时间步嵌入 4 ＋ Conformer 相对位置 18）；dcae 现成 180／适配 12／手写 0；vocoder 现成 357／**手写 356**（weight-norm 的 g/v 354 ＋ 梅尔 2）；umt5 现成 110／**手写 12**（相对位置分桶）⇒ ⇒ 要手写的是**四个小块**（时间步正弦嵌入／Conformer 相对位置／T5 式分桶／weight-norm ＋ 梅尔），其余全是现成 candle 算子；⚠️ 读入是 **mmap 惰性**（6.61 GB 的 transformer 读进来只占 1,451 MB RSS）⇒ ⇒ 「candle 一把 materialize 全量权重」在这一档**不成立**；**Stage 1b dtype 面**：candle CPU 在 **BF16** 上 matmul **成功**（⚠️ **只验了 matmul** ⇒ ⇒ 不许据此说整条 BF16 链跑得动）；**Stage 2 UMT5 文本塔移植**（**手写**约 200 行 —— candle-transformers 0.11 有 `t5` 但没有 umt5）⇒ ⇒ 与官方 PyTorch 参照逐点对账：前向 12 token **0.062 s**，**max 绝对差 2.012e-3**（相对 1.68e-3）、mean 6.93e-5 ⇒ ⇒ 对账抓出三处真错（相对位置偏置**每层各一张表**／分桶截断要截**含 max_exact 的总值**（上界 15）／`(L,L,heads)→(heads,L,L)` 要 `permute([2,0,1])` —— 三维里的 `transpose(0,2)` 是**整轴反转**）⇒ ⇒ 这一格只到「相对 1.7e-3」，**不是**逐位一致。

**官方 PyTorch 参照在本机 CPU 上跑出了音频（**参照那一侧，不是 candle**）**：10 秒／8 步／CFG(APG) ⇒ ⇒ 装载 10.67 s／文本嵌入 0.68 s／**生成 3.55 s**／**峰值内存 7,237 MB** ⇒ ⇒ 产物 9.938 s／48 kHz／双声道／**RMS 0.1198**／**峰值 0.7096** ⇒ ⇒ **一条极重要的读数**：DiT 序列**很短**（10 秒音频只有 ≈108 token）⇒ ⇒ **3.5B 的 DiT 在 CPU 上并不慢** ⇒ ⇒ **这一族桌面 CPU 那一格不是算力墙，是移植工作量墙**。

**结论与欠账**：**candle 侧至今没有产出过任何音频**（DiT／DCAE／声码器三腿一行未移植）⇒ ⇒ 「candle 能跑出 ACE-Step 音频」这句话**今天还没有证据**；有证据的是「**官方 PyTorch 参照在本机 CPU 上跑出了音频**」⇒ ⇒ 完整路径 **27–41 人日**（R3 DiT 8–12／R4 DCAE 4–6／R5 声码器 5–7 是最大三块；R0 落位 0.5 ＋ R1 UMT5 1.5 **本刀已完成**）⇒ ⇒ 桌面 CPU 档 **go（有条件）**、手机档 **no-go**（8.26 GB 权重 vs 仓里那条「手机 ≈ 4–5 GB 常驻」的实测口径 —— ⚠️ 那份 `docs/reference/placement.md` 在**兄弟分支** `feat/placement-20261211` 上，**不在本分支**）⇒ ⇒ **两步走不用改规范 v1**（`lyrics` 本来就是一等输入）但**要改接线设计 §2.2 的工具形状**（拆成 LLM 侧 `draft_lyrics` ＋ 现有 `create_music`；连带 §1.6 举例与 §2.4 默认绑定，且 ① **不占音乐槽位**）⇒ ⇒ 结论文档 `docs/superpowers/architecture/2026-12-11-acestep-candle-feasibility.md`，机读读数在 `docs/benchmarks/acestep/20261211-host-candle/`。

**音乐这一档的默认绑定规则（新增要求 ②，已写进规范 §2.6.2 冻结）**：❶ 请求体 `model` **非空** ⇒ 用它（显式指定最优先）｜❷ `model` 为空 ＋ 全局默认音乐模型**已配** ⇒ 取它｜❸ `model` 为空 ＋ **全局默认没配** ⇒ ❌ **显式失败**（`404` ＋ `error.code = "no_music_model_configured"` ＋ `hint`）⇒ ⇒ **不许**回落到别的类型（拿对话模型顶）、**不许**空跑（200 ＋ 空音频）、**不许**挑「第一个注册的引擎」⇒ ⇒ 也**不许**抄 chronos2 的**硬编码回落**（抄了就等于「全局没配也不失败」⇒ ⇒ 直接违反 ❸）｜❹ 命中了但那枚没注册／权重不在盘上 ⇒ `404` ＋ `music_model_not_available` ＋ `tried`。**唯一真源＝音乐档注册表里的 `default_id`**（env `NEURON_MUSIC_DEFAULT_MODEL` **只作注册时的初值**，不直读 ⇒ ⇒ 否则就是「注册面与加载面两个真相源」）；`/v1/models` 的**静态目录面本刀不动** ⇒ ⇒ 音乐档的默认**只在运行时面**露出来。**最小改动落点 14 条**（文件 ＋ 行号，逐条在规范 §2.6.4）：`src/models/registry.rs:11-26`／`:29-44`／`:46-58`／`:104-120`（`EngineType` 加 `Music` ＋ `parse` ＋ `as_str` ＋ `list()` 遍历数组）｜`src/models/source.rs:98-119`（`preferred_weight_extensions` 的**穷举 match 必须补臂，否则编不过**）｜`src/models/source.rs:208+`（`required_files_for_model` 点名大件：MiniMax 有 `.pth` 混合格式、DiffRhythm 只有 `.pt`）｜**新** `src/music/registry.rs` ＋ **新** `src/music/mod.rs`｜`src/server/state.rs:1570+`（`register_model` 加 `"music"` 臂）＋ `:1422+`（`list_models` 加 music 档、`is_default` 取注册表那一份）｜**新** `src/music/handler.rs` ＋ `src/server/mod.rs:89-126`（加 `POST /v1/audio/music`）｜`src/server/handlers.rs`（`MusicRequest`／`MusicResponse`）｜`src/capabilities/api_style.rs:14-30`（加 `openai_music()`，**不叫 `audio`** —— 已被 TTS 占了）。⚠️ **`src/models/supported.rs` 与 `src/capabilities/catalog.rs` 本刀仍不动**（没有可服务的音乐模型之前加变体 ＝ 目录里明明有的能力）。**读数**：**未跑 cargo test**（本刀一行代码都没改）⇒ ⇒ 不写「N passed」；§2.6 是**源码逐字级**（行号取自本工作树 HEAD ⇒ ⇒ 实现那一刀要**按符号名重找落点**）；§1.2c 是**一手逐字级**（LICENSE 7373 B ＋ README 11697 B 逐字读到，官方博客与 API 文档经服务端读取通道取到）⚠️ `api.github.com` 全程限流 ⇒ ⇒ 官方 GitHub 仓的文件树与 issues 未取全。 Updated 2026-12-11 (**「neuron 的音乐模型能力：候选取证、后端判定、模型类型轴与接口规范 v1 全部定死」** —— 而这一刀真正的收获：**「音乐模型」这件事在 neuron's 仓里先要答清「它是哪一层的类型」与「哪个既有后端跑得动」，答不出这两问就写代码 ＝ 失败长得像成功** —— 用户逐字（「neuron里面加个 音乐模型 的类型 颞叶可以通过加载音乐模型获得 创作音乐与歌曲的能力」）＋ 承上一刀（端脑侧的《颞叶音乐能力接线设计》）。 Updated 2026-12-09 (**跨仓文档跟随升级 —— N3／N4／N5／N6／N7 ＋ llama.cpp 日期订正** —— 《跨仓关联项目文档待升级清单》里属于 neuron 的五条文档升级全部落盘 ⇒ ⇒ **只改文档：零行代码、零行判据**（本仓的判据脚本一个都没碰）：❶ **N3** 语种表补 th→`rec-thai`／el→`rec-greek`／te→`rec-telugu`／ta→`rec-tamil` 四行（en/zh 两版），并写明归一住在家族级 `synapse-languages`（只截主标签，**不做前缀匹配** —— 前缀匹配会把 `zhongwen` 判成中文、把 `engineering` 判成英文）；❷ **N4** 本条补「归一只有一份」＋ 跨仓闸 `shadow/scripts/check-language-vocabulary-cross-repo.mjs` 逐字比对 Rust ⇄ Dart（⇄ TS）的归一用例表；❸ **N5** 架构目录树注释补 `document_input`（五个输入面）＋ 写明对外只出 canonical 那一套（`document_input`→`pdf`，词表住在 `synapse-modalities`（synapse 提交 `c2cfab8`）⇒ ⇒ neuron／synapse／端脑共用一份）；❹ **N6** 三处语种说法统一到**代码那处**（`src/ocr/lang_route.rs` 的 `pack_for_language`，`src/ocr/lang_route.rs:33-49`）⇒ ⇒ 文档与台账各自点明真相源，并写明新增四包**按文字系统命名、上游却按语言码发布**（上游那一份是 `th_…` ＋ `ppocrv5_th_dict.txt`…… ⇒ ⇒ 按包名去 HF 找仓会 404；⚠️ **包内要摆的文件名是另一回事**，见下一条）；❺ **N7** `/v1/models` 的响应字段口径补齐（`input_modalities`／`input_modalities_source`（`"upstream"` 或 `null`）＋ 列表面与单模型面各一份字段表，并写明「空 ＝ 不知道，**不许**拿「文本模型」顶」）——⚠️ **那一版还写了 `documented_input_modalities`／`documented_input_modalities_doc` ⇒ ⇒ 复核判它是假绿 ⇒ ⇒ 已由后一笔撤回**（见下一条）。⚠️ **日期订正**：llama.cpp 后端与 mtmd 多模态**同在提交 `5318d3b`（2026-10-26）落地**（`git log --diff-filter=A -- src/llm/llamacpp_runtime.rs` 只有这一笔）⇒ ⇒ 本文件四处 `2026-10-15` 订正为 `2026-10-26`（Status 行／两个章节标题／一处交叉引用），顺带把 `llama-cpp-2` 的版本说法从「v0.1.159」改成 `Cargo.toml` 实际钉的 git rev `70cd1fd5`。读数：`cd docs && npm ci && npm run build`（vitepress 1.6.4）**EXIT=0**（构建产物逐字命中新写的四行语种表与两张响应字段表）；父仓 `check-language-vocabulary-cross-repo.mjs` **EXIT=0**（三头一致：语种 5 条／归一用例表 19 条／音色 locale 6 档）。⚠️ **本轮不做 N1／N2**（明确列为待办，未擅自处理）：**N1** 是承重缺陷 —— neuron 用 path dep 引 `../synapse/crates/modalities` 并调 `catalog_input_modalities`／`catalog_input_modalities_doc`，而这两个函数在 synapse **master（23ebf87）上还不存在** ⇒ ⇒ neuron 现在只能对着未提交代码编译 ⇒ ⇒ 修它必须等 synapse 那 5 项在飞改动先提交（否则会把兄弟在飞面带进本提交）；**N2**（模型卡真相第二轴）它描述的规则表正住在那 5 项未提交改动里 ⇒ ⇒ **等 N1 解除后再做** ⇒ ⇒ 本轮只以「**明确标注未上线**」的方式出现在文档里（**不进字段表**）。未做：lychee 链接检查**本轮未跑**（本机没装；CI 侧那一步 `fail: false` 非阻塞）；主检出的在飞改动（当前 18 项已改 ＋ 4 项未跟踪）**全程未碰** —— 本轮改动全在隔离工作树 `feat/auto-20261209-5dc7b74d`（⚠️ 兄弟会话也在改 `docs/reference/api.md`／`docs/zh/reference/api.md`，但改的是 Embeddings 段 ⇒ ⇒ 与本轮的 Models 段**不同 hunk**，合并不冲突）。) Updated 2026-12-09 (**N7 复核返工 —— 撤回「文档描述了还没提交的代码」那一处假绿** —— 独立复核判 `71f2f7e` 的 N7 没过：`/v1/models` 的字段表里写了 `documented_input_modalities`／`documented_input_modalities_doc`，而**这两列只活在主检出的未提交改动里**（`git log --all -S 'documented_input_modalities' -- src/` 全仓历史**零命中**；规则表在 synapse 侧还是未跟踪文件 `crates/modalities/src/input_modalities.rs`）⇒ ⇒ 文档描述了一个**没上线**的响应形状 ⇒ ⇒ 返工四刀：❶ 两版 api.md 的字段表**只留 `c0d6f94` 真有的列**（列表面 21 列／单模型面 12 列，各一份），「模型卡真相第二轴」**明确标成未上线**（含未来字段名供客户端准备，但**不在**已支持字段表里）⇒ ⇒ 与台账「N2 不进字段表」自洽；❷ `input_modalities_source` 的措辞改弱 —— 已提交代码里它是「数组非空 ⇒ `"upstream"`，空 ⇒ `null`」的**硬编码推导**，数组来自**静态能力目录** `capabilities::catalog::default_input_modalities()`（按 model id 查目录并归一），**不是**运行时引擎逐行上报；❸ **会误导实操的一处**：`docs/howto/ocr.md` §5 与 zh 同段原写「`rec-thai/` 装 `th_PP-OCRv5_mobile_rec_onnx` ＋ `ppocrv5_th_dict.txt`」，而已提交的加载器只认 `rec.prepped.onnx`／`rec.onnx`／`rec_infer.onnx` 与 `dict.txt`／`keys.txt`（`src/ocr/paddle_runtime.rs` 的 `discover_rec_packs`／`find_file`）⇒ ⇒ 照字面摆文件会打 `lacks a rec graph or dict; ignored` 并**静默丢包** ⇒ ⇒ 两段改成把「上游那一份叫什么」与「我们包里必须摆哪几个文件名」分开写，并补上「`scripts/fetch-bench-models.sh` 只抓默认 rec，**没有**任何脚本或清单列出那四个语言码包 ⇒ ⇒ 得自己摆」；❹ 本文件里指向 `docs/superpowers/specs/2026-10-15-minicpm-v-47-via-llamacpp-mtmd.md` 的引用**在任何分支都不存在**（`docs/superpowers/` 整体被 `.gitignore` 排除，库里只有四份已跟踪 spec）⇒ ⇒ 如实标「待补」。读数：`cd docs && npm ci && npm run build`（vitepress 1.6.4）**EXIT=0**；父仓 `check-language-vocabulary-cross-repo.mjs` **EXIT=0**；两版 api.md 的字段表**逐字对着 `git show c0d6f94:src/models/handlers.rs` 核过**。⚠️ **N1／N2 仍是待办**：N1 是承重缺陷（neuron 对 synapse 未提交的 `catalog_input_modalities`／`catalog_input_modalities_doc` 的 path dep）⇒ ⇒ 修它必须等 synapse 那 5 项在飞改动先提交；N2 现在只以「**明确标注未上线**」的方式出现在文档里 ⇒ ⇒ 真字段随那一刀出仓后再补。本笔**未碰**主检出的在飞改动、未碰 shadow 仓、**未 push**（`71f2f7e` 保留在历史里 ⇒ ⇒ 能看出改了什么）。) Updated 2026-12-08 (**Android 基准快照的同步脚本接上了 schema v2 与原始证据面** —— shadow 侧把结构化数据的 schema 从 `shadow.neuron-android-data/1` 升到 `/2`（**enum：v1 与 v2 都合法**，v1＝没有证据面，v2＝run.json 多一份 `evidence` 清单 ＋ 每格多 `evidence_refs`），那一笔在 shadow 分支 `feat/auto-20261208-d4f4ab58`（commit e1970997，**尚未合进 master、也未 push**）⇒ ⇒ neuron 侧 `scripts/sync-android-benchmark-snapshot.mjs` 原来把 `EXPECTED_SCHEMA` 钉死 `/1`，v2 快照会被它判红 ⇒ ⇒ 本刀改两处：❶ `EXPECTED_SCHEMA` 改成**白名单** `{1,2}`（`KNOWN_DATA_SCHEMA_VERSIONS`，对标 shadow 侧同名常量）⇒ ⇒ **升版不许把已提交的旧快照判死**；❷ 同步时把 run 目录里的 **evidence/ 整棵树一起搬进快照**（原来只搬 run.json ＋ cells.jsonl ⇒ ⇒ run.json 记的证据相对路径在快照里**全部悬空**）⇒ ⇒ 搬完**逐件核对**（存在 ＋ 字节数 ＋ sha256，与 shadow 侧证据面同口径）⇒ ⇒ 拷坏一件当场判红，不许「搬完就算」。另：`index.json` 的顶层 `schema_version` 改成索引自己的版本 `shadow.neuron-android-index/1`（索引横跨 v1/v2 两种数据版本 ⇒ ⇒ 单一版本号表达不了；各 run 的数据版本记在 `runs[].schema_version`）。读数：同步 `20261208-evidence-mnn-tiers`（20 件原始证据：dumpsys gpu 全文／/proc/stat 两次快照／kgsl gpubusy 采样序列／proc_status）⇒ EXIT=0，证据面 20 件逐件核对通过；shadow 侧权威数据闸（v2 那份，脚本在 shadow 分支上）对**neuron 仓里的快照副本**判 EXIT=0（`20261207-rust-rerun-v6` 13 格／`20261208-mnn-rerun-v12` 4 格／`20261208-evidence-mnn-tiers` 2 格）⇒ ⇒ **旧 v1 快照没被判死**；**变异级✔**（把快照副本的 evidence/ 去掉 ⇒ ⇒ 闸当场红在「证据的文件不存在」20 条；把其中一件的字节改一个字 ⇒ ⇒ 闸红在「字节数对不上／sha256 对不上」）⇒ ⇒ 闸读的是**快照里**那份证据、不是源目录，这一格真承重；`node --check` EXIT=0；`cd docs && npm run build` EXIT=0，页面九个筛选维度（platform／channel／model／backend／accel／quantization／dtype／availability／correctness.verdict）在四个 run 上**逐维度实跑**都分得出不同行集。⚠️ 口径提醒：shadow **master** 上那份闸仍是 v1-only（schema const `/1`）⇒ ⇒ 对 v2 快照**必然**判红 ⇒ ⇒ 判 v2 要用分支上那份闸（v2 的 schema ＋ 证据面检查在 `feat/auto-20261208-d4f4ab58`）；本刀**没有**为了让 master 那份闸变绿去放宽 shadow 侧的判据（那是 shadow 仓那一笔的事）。未做：证据随分支合进 shadow master 后要不要**再同步一次**（快照自带出处与证据 ⇒ ⇒ 合分支不改变快照内容，但索引的出处字段会指向旧 commit）；evidence 目录对仓容量的影响（本 run 20 件 ≈ 100 KB 量级，随每次真机跑测线性增长 ⇒ ⇒ 长期要么定期归档要么只留摘要）。) Updated 2026-12-06 (**流式在 f16 权重下空流 —— V100 真机撞出来并修掉** —— 真机读数（2×V100-SXM2-16GB，单卡，qwen3-0.6b，`NEURON_DEVICE=nvidia` ＋ `NEURON_LLM_DTYPE=f16`，CUDA 12.8 构建）：**decode 44.21 tok/s（三轮中位，64 tokens），TTFT 0.158s**；非流式同一请求也出答案。两个模型 qwen3-0.6b 与 3090 上的 43.8 tok/s 基本一致。⚠ 这条读数是**非流式**先通的：流式在 f16 权重下**整条流是空的**，日志一句 `[candle chat_stream] read prompt logits: unexpected dtype, expected: F32, got: F16` —— 根因：`forward` 的 logits dtype **跟着权重走**，而两个流式读点直接 `to_vec1::<f32>()`；非流式那条路不经过 `to_vec1` 所以看不出来。修法：新增 `logits_row_to_f32`（`to_dtype(F32)` 再读），两个流式读点共用；判据 `test_logits_row_is_readable_when_the_weights_are_f16` 钉住「f16 行不转读不出来、转了数值不漂」两件事（CPU 上就能跑，不需要 GPU）。读数：`cargo test --lib` **1055 passed / 0 failed / 16 ignored**；`cargo build --features cuda --example neuron_server` EXIT=0；V100 真机流式三轮 44.04–44.34 tok/s。未做：bf16 路径（V100 上不可用）；多卡/张量并行（candle 腿没有）；长上下文与并发读数。注：跑之前按用户确认停掉了 `strata launch` 的 v100-q2_0（两张卡各 ~15 GiB），跑完保持停止，用户要用时 `strata launch` 重新拉起即可。) Updated 2026-12-06 (**CUDA 构建在本机走通；V100 上的实跑被 Strata 服务占满显存挡住** —— 先说结论：`cargo check --features cuda --lib` EXIT=0、`cargo build --features cuda --example neuron_server` EXIT=0，服务起得来、`device=Nvidia` 注册成功、按 `NEURON_LLM_DTYPE=f16` 走到加载；**第一条请求 OOM**，原因是那会儿两张 V100 各被一个 `strata --serve`（用户自己 01:09 起的 Q2_0 预设）占着 ~15 GiB，neuron 只拿到 310 MiB ⇒ ⇒ `build Qwen3/3.5: DriverError(CUDA_ERROR_OUT_OF_MEMORY)`。**这是环境冲突，不是代码问题**，实跑读数还欠着。构建链的两个硬坑（可复现）：① pip 的 `nvidia-cuda-nvcc-cu12` 轮子**只带 ptxas、不带 nvcc**，nvcc 要从 `conda.anaconda.org/nvidia` 装 `cuda-nvcc=12.8`（12.8.93）；② **CUDA 12.8 的 nvcc 解析不了 GCC 15 的 libstdc++**（`<type_traits>` 的 `__is_pointer` 报错），`-allow-unsupported-compiler` 不解决 ⇒ ⇒ 必须 `NVCC_CCBIN` 指到 GCC 13/14（本机装的是 conda-forge `gxx_linux-64=13` → 13.4.0）。顺带证实：`candle-kernels` 自己按检测到的计算能力在 sm<80 时定义 `NO_BF16_KERNEL`，与本刀的门禁方向一致。文档：engines.md（en/zh）在 GPU acceleration 下加了这两条构建注记。未做：V100 上的真实推理读数（等显存让开）。) Updated 2026-12-06 (**按卡判的两条硬门槛：V100／Volta 上 bf16 与 FlashAttention 都不存在** —— 仓里此前**从不读「这张卡是第几代」**（全仓 grep 不到任何计算能力判断）⇒ ⇒ 策略会放行一个「装得下、算不出来」的 bf16 档（Volta 没有 bf16 的 matmul，CUDA 的 bf16 从 sm80 起），而「FA 可用」在 sm70 上是假话（candle 的 FA 内核对 sm80 以下没有实现，FA1 也只到 sm75）。`HostCapabilities.compute_cap: Option<ComputeCapability>` ＋ `detect_compute_capability()`：走 `nvidia-smi --query-gpu=index,compute_cap`（**不编 `cuda` 也能问** —— 卡的代是机器的事实，与 build 编了什么无关；**多卡取最低** —— 物理序号 ≠ CUDA 序号，取第一张会读错卡，取最低只可能偏保守），`None` ＝ **没测到** ⇒ 两条门槛不生效（与显存同一条纪律：测不到就说测不到，不许猜）。`DtypePrereq::DeviceCapability` ＋ `dtype_prereq_for_arch` / `dtype_runnable_for_arch` 增加 `compute_cap` 形参：bf16 ＋ CUDA ＋ cc<8.0 ⇒ 跑不起来（策略层与 candle 腿 load 期读**同一个函数**；candle 腿的拒载文案改成按卡说：`dtype_prereq_why_for`）。`resolve_strategy` 的「2 字节那一档」从写死的 bf16 改成**按卡选**（`two_byte`：Ampere ⇒ bf16，Volta ⇒ f16），f32 装不下时的自动降级、建议、理由都跟着它（`half_fallback_note` 照实说 f16 不是 bf16 的逐位复制）；`flash_attn_available` 增加 `fa_cc_ok`（sm80 起），用户要 FA 时缺项里点「这张卡低于 8.0」。探针 `examples/accel_plan_probe.rs` 增印 `compute_cap`。文档：engines.md（en/zh 新增「GPU 代数」一节）、env-vars.md（en/zh 的 `NEURON_LLM_DTYPE` 各加一句 V100 用 f16）、accel.rs 模块文档第六条。真机读数（本机 2×V100-SXM2-16GB，未编 `cuda` 的默认 build）：`examples/accel_plan_probe` 打出 `machine_device = cuda` / `vram_bytes = 16.00 GiB`（nvidia-smi）/ **`compute_cap = 7.0`** —— 新那条检测腿在真机上真的读到了 Volta（探针整体 EXIT=2，因为 `~/.neuron/models/llm/qwen2.5-0.5b` 不在）。读数：`cargo check --lib` EXIT=0；`cargo test --lib` **1054 passed / 0 failed / 16 ignored**（默认 features）；`cargo test --lib -- accel::` 83 passed；新增 6 条判据（解析取最低、代数门槛 7.0/7.5/8.0/8.6/9.0、同一个 bf16 档换卡换答案、V100 上「f32 装不下」必须落 f16、V100 上 FA 永不可用且理由点名、显式要 bf16 被拒且理由点名卡）。既有判据 `test_explicit_flash_attn_request_names_the_missing_dtype_knob` 的期望从 `=bf16` 改成 `=f16`（F16 全卡通用；bf16 在 V100 上跑不了 —— 那句提示不许只给 bf16）。未做：本机编不了 `--features cuda`（无 nvcc／libcuda）⇒ ⇒ **真机 CUDA 路径没跑**（判据都是纯函数级）；`compute_cap` 的 CUDA-driver 直读没实现（只走 nvidia-smi）；混合代卡的保守性钉在解析层，没在真机上验。 Updated 2026-12-06 (**支持的模型变成一个枚举，下载地址跟着模型走** —— `src/models/supported.rs` 的 `SupportedModel`：一模型一变体、44 个变体（41 个可下载 ＋ 3 个仅运行时），从 crate 根导出（`neuron_lib::SupportedModel`），带 `id()` / `engine()` / `engine_impl()` / `sources()` / `families()` / `capabilities()` / `input_modalities()` / `parse()` / `ALL` / `DEFAULT`，`#[non_exhaustive]`（变体名跟着模型 id 走，组织前缀保留成第一段；`#[allow(non_camel_case_types)]` 是故意的）。下载地址从「同源就复制一行」（51 行 / 41 个模型）整理成「一模型一条 ＋ 有序 `ModelSource`」：`SOURCE_PRIORITY` = modelscope → hf-mirror → huggingface，`hf-mirror` **不再手写**，由 `Catalog::sources_of` 按每条 `huggingface` 地址派生（且只在该源已注册时派生）。`Catalog` 改为从枚举生成 —— `supported()` / `sources_of()` / `entries()`，`supported` 字段去掉。`/v1/models` 的地址集合**逐字节不变**：41 个条目 / 87 条地址，脚本三方核对（旧表原文按旧 `entries()` 规则推导 == 新测试里的 `EXPECTED` 对照表 == 枚举声明），并当场抓出两处手抄错误（`yolo11n.pt` 被抄成 `yolov11n.pt`）。新判据：枚举 ↔ `default_capabilities()` 双向一致（`test_capability_and_download_catalogs_agree`，两处都改才绿）、每模型地址同仓且一源一址按优先级、没地址的必须带 `runtime_only_reason`、地址里的源必须在默认 `SourceRegistry` 里注册、`/v1/models` 每条地址集合与旧表对照。文档：models.md（en/zh，新增「在 Rust 里引用模型」一节）、multi-source-registry、architecture、server-state、AGENTS.md 的事实性描述；顺手订正几处与代码矛盾的说法（Mage-VL 的模型卡写 image+video 而这条实现只吃文本＋图片、zh 页那行过期的 jina「运行时移植未完成」、`/v1/models` 的 id 前缀写法、源地址示例的字段名）。读数：`cargo check --lib` EXIT=0；`cargo test --lib` **1048 passed / 0 failed / 16 ignored**（39.48s，默认 features，Rust 1.100.1）。未做：`cargo check --all-targets` 在**改动前**就是红的（`examples/face_*_probe.rs` / `examples/_probe_raw_tokens.rs` 在默认 features 下引用 `tract_onnx` / `mistralrs`，Cargo.toml 没给它们 `required-features`——与这一刀无关，未修）；没跑其它 feature 组合（本机缺 `--features mistralrs`/`llamacpp` 需要的工具链依赖）；`/v1/models` 的逐字节对照是地址集合这一面的脚本核对，**没有起服务抓 HTTP**。). Updated 2026-11-20 (**the host-level half of the sharing invariant is now pinned** — the 2026-11-19 cut fixed imagegen's `resources` tracker, but its pin measured the *registry* level: a hand-made `registry.clone()` must share the quota. The real host does something else: `ServerState::new` clones the registry **once more** into the dynamic-registration lock (`imagegen_registry_lock`, `src/server/state.rs:943`) while the handlers read a different copy (`imagegen_registry`), and `register_model`'s imagegen arm (`:1247`) charges the lock's copy. If that line ever stops being a clone and starts being a fresh `ImageGenRuntimeRegistry::new(...)`, the two sides get independent budgets — the dynamic registration's charge lands on the lock's tracker, the handler's tracker never sees it — overselling again — while the registry-level pin stays **green**, because it only measures a hand-made clone: the failure that looks like success, one layer up. The new pin `test_server_state_imagegen_registration_charges_the_shared_budget` measures the host path itself: register 8 GB through `ServerState::register_model` (which lands on the lock's copy), then demand 9 GB from `state.imagegen_registry` — 8 + 9 > 16 must be refused with `InsufficientResources`, while two independent budgets would grant it. It uses the `mock` engine (`ImageGenImpl::parse` accepts it in test builds) ⇒ ⇒ it needs **no candle feature** ⇒ ⇒ every build that compiles pins it. Readings: `cargo test --offline --lib registry_sharing` **12/12** (default features) and **7/7** (`--no-default-features`; 515 tests in that build); mutation — turn the host's clone into a fresh registry — yields **exactly 2 reds** under default features (this pin + the pre-existing `test_dynamic_registration_reaches_the_handler_registry`, the `registered`-side twin) and **exactly 1 red** under `--no-default-features` (this pin alone), while the registry-level pin stays green in both — that is exactly the gap this cut closes; restore is sha256-identical (`416E0F03…`), re-run green **12/12**. Full `cargo test --offline --lib` **835 passed / 0 failed** (16 ignored, 48.64s). One earlier full run showed a single red that did not reproduce (the failing test's name was not captured — the command kept only the last four lines — so it is logged here as open, not attributed; the sibling's in-flight `tts/ming3` edits are the plausible but unproven cause). Also checked while here: all ten `*_registry_lock`s in `src/server/state.rs` are clones (chronos2/llm/tts/asr/rerank/embedding/vision/ocr/decision/imagegen), so this host-level gap is not repeated elsewhere. Judgement debt: the other nine registries still have neither a registry-level nor a host-level `resources` pin — their behavior is already correct and this cut does not widen into them; the live-server probe of dynamic-registration accounting was still not run — the invariant is pinned at the registry layer and at the host layer.Updated 2026-11-19 (**imagegen's resource tracker now shared across clones** — the family's last state still rebuilt on `Clone`: since the 2026-10-31 cut every registry shares `registered` via `Arc<Mutex<Vec<_>>>` and every registry's `resources` tracker is shared via `Arc<Mutex<ResourceTracker>>` — except `ImageGenRuntimeRegistry`'s — it stayed a plain `Mutex<ResourceTracker>` whose `Clone` impl built a fresh `Mutex::new(ResourceTracker::default())`, i.e. a full untouched budget on every clone, so a dynamically-registered engine's quota was charged against the clone's tracker while the original never saw it (registration visible, consumption invisible — failure looking like success; named as its own follow-up by the parent repo's U+380B ledger entry, the chronos2 cut). Fixed the family way in `src/imagegen/registry.rs`: the field is `Arc<Mutex<ResourceTracker>>` (:32), `Clone` does `self.resources.clone()` (:40), `new()` wraps once in `Arc::new` (:80); nothing else moved. All ten registries (the nine of 2026-10-31 plus `chronos2`, which was born shared) now share both lists. The new pin `test_imagegen_registry_clone_shares_its_resources` is behavioral, not `Arc::ptr_eq`, so a compiling mutation still trips it: the original consumes 8 GB of the default 16_000_000_000 CPU budget (`ImageGenImpl::Mock`, `#[cfg(test)]`, no candle feature needed), then the clone demands 9 GB — 17 GB > 16 GB must refuse with `InsufficientResources`, while a clone-local fresh tracker would grant it silently; the budget defaults themselves are pinned by `config.rs`'s test. Readings: `cargo check --offline --lib` EXIT=0; `registry_sharing` **11/11** (the new test is the 11th); mutation — revert the `Clone` impl to rebuild — yields **exactly 1 red** (this test alone), restore is sha256-identical, re-run green **2/2**; full `cargo test --offline --lib` **834 passed / 0 failed** (16 ignored, 101.69s — re-measured on the committed tree after the sibling's 5dc6d56 landed). Judgement debt registered, not widened in this cut: the other nine registries' sharing tests still pin only `registered`, not `resources` (behavior already correct there); the live-server probe of dynamic-registration accounting was not run — the invariant is pinned at the registry layer, and at the host layer since 2026-11-20. Updated 2026-11-18 (**local-model download repaired end-to-end** — four walls each fixed at its own layer: (1) **shared resumable download** — new `src/models/resumable.rs` (`fetch_file_resumable`: Range resume + streaming-to-disk + retry budget; treats `200 + Content-Range` as sliced — that is ModelScope's CDN shape, probed 2026-11-18; the ModelScope source stops one-shotting whole files via `resp.bytes()` and the HuggingFace source delegates to the shared implementation — one rule, one implementation); (2) **failure keeps partials** — the puller no longer `remove_dir_all`s the destination on failure (same discipline as cancel), so the byte-exact file skip + Range resume make retries continue instead of restarting; (3) **domestic source default** — catalog merge sorts sources `modelscope < hf-mirror < huggingface` and `default_repo` follows the primary source, so a client pulling `entry.default_repo` lands on ModelScope instead of a blocked hf.co (ModelScope API + Range both probed live); (4) **lazy registration** — `LlmRuntimeRegistry::runtime_for`'s miss path scans `model_dirs/llm/<id>/model.safetensors` and registers a candle engine in place (`try_register_downloaded`), so a pulled model is servable without an app restart; (5) **legacy library** — `LEGACY_MODEL_IDS` (qwen2.5 family, llama-3-8b, phi-3-mini, chatglm-3-6b, mistral-7b, yolov8n/s) marks superseded generations `recommended: false` (exposed on `/v1/models`), still downloadable; (6) **host-provided model dir** — `NeuronConfig::with_model_dirs` (**replaces** the whole list: `Registry::root()` takes the first root, appending would never win) for the embedded path where Android has no `$HOME` and cwd `/` is unwritable. Readings: `cargo test --lib models::` **76/76** (incl. two real-socket tests: 200+Content-Range must append, 200-without must truncate), `llm::registry` **10/10** (incl. miss-path no longer reporting ModelNotRegistered), `config::` **53/53**. Prior 2026-11-02 (**EmbeddingGemma 2 text-embedding capability landed** — the first non-BERT embedding family: `gemma2` engine + `NEURON_EMBEDDING_RUNTIME=gemma2` serves `google/embeddinggemma-2` (Apache-2.0, 768-d MRL) through a vendored bidirectional Gemma tower with per-layer embeddings, verified element-wise against the upstream transformers implementation at relative error 5.6e-7 (see the "EmbeddingGemma 2 (loadable)" section); prior 2026-10-31: **the capability registries now share their state across clones** — `ServerState` clones each registry twice (handler `Arc` + registration lock) and `registered` was a plain `Vec`, so a runtime-registered model never reached the handler ("ModelNotRegistered"); all nine registries fixed and pinned by `src/imagegen/registry_sharing_test.rs`; **764 lib tests** default / **859 with `tract,voxcpm,ocr`**). Updated 2026-10-30 (**MOSS-Image text-to-image capability landed** — the first image-generation capability: `imagegen` + `POST /v1/images/generations`, serving OpenMOSS MOSS-Image natively on candle with the DiT, the Qwen3.5 hybrid-GDN text encoder and the FLUX.2 decoder all vendored; prior 2026-10-26: **VoxCPM2 GPU backend landed** — `--features voxcpm-cuda` + `NEURON_DEVICE=nvidia` runs the 2B model on an NVIDIA GPU through burn's CubeCL CUDA backend in f16; five latent dtype assumptions the f32 path hid were fixed; the CPU stays the default because VoxCPM2's per-patch decode measured ~6× *slower* on an RTX 3090 than on a 12-core CPU; **701 lib tests** default / **734 with `--features voxcpm`** / **735 with `--features voxcpm-cuda`** / **761 with `--features tract`** / **741 with `--features ort`** (all re-measured 2026-10-27 after the RustSec dependency patches); prior 2026-10-25: **TTS model-level streaming landed** — `POST /v1/audio/speech/stream`, VoxCPM2 decodes each latent patch as the model emits it; verified bit-comparable against the full decode on the real `audiovae.pth`; four real-checkpoint load bugs fixed — pth wrapper, VAE module-tree paths, burn-store contiguous index remapping, RoPE head dim — plus the TTS default-shortcut startup panic; prior 2026-10-26: **llama.cpp backend landed** (commit `5318d3b` — 此前记成 2026-10-15 是错的) — `NEURON_LLM_RUNTIME=llamacpp`, gated by the `llamacpp` Cargo feature, see the "Llama.cpp (loadable)" section; **681 lib tests** default as of 2026-10-26; prior 2026-10-09 baseline: post-OCR capability (PP-OCR), **679 lib tests** default / **739 with `--features tract`** / **715 with `--features ort`** / **750 with `tract,ort`**; prior 2026-09-27 baseline: post-candle 0.11 upgrade per `huggingface/candle.git#aebc405`; post-`f643c1c` LLM auto-registration + USERPROFILE fallback on Windows GUI processes; **VoxCPM2 (2B/48 kHz) local inference landed** — `NEURON_TTS_RUNTIME=voxcpm2`, direct checkpoint load, see the "VoxCPM2 (loadable)" section; **model scheduler landed** — bounded-memory LLM swap queue behind `/v1/chat/completions` + `/v1/messages`, see the "Model scheduler" bullet and `docs/superpowers/specs/2026-09-29-model-scheduler.md`; GitHub Pages CI now base-URL-configured + adds a `lychee` link-check job; prior 2026-09-25 baseline: post-rename `neure → neuron` per commit `e3d2c41` (2026-09-21); `AppState::register_engine` capability per `bccef7c`; earlier 2026-07-19 baseline: license switch + Shadow decoupling).

## What neuron is

neuron is a **library-only** Rust crate (no standalone binary) that host processes embed via `run_embedded()` to serve OpenAI-compatible inference:

- Loads model weights (LLM, TTS, ASR, Rerank, Embedding, Vision, Decision)
- Runs inference using one of 3 ML frameworks (candle / burn / litert)
- Serves the result on **10+ OpenAI-compatible HTTP endpoints** + 2 liveness endpoints
- **TTS chunked-transfer streaming** (`stream: true` on `/v1/audio/speech` → `Body::from_stream`)
- **TTS model-level streaming** (`POST /v1/audio/speech/stream`) — VoxCPM2 decodes each latent patch into audio the moment the model emits it, so the first bytes arrive after one patch instead of after the whole utterance. The legacy `stream: true` on `/v1/audio/speech` is unchanged (full synthesis, then chunked transfer).
- **ASR multi-format decoding** (WAV, MP3, FLAC, OGG/Vorbis via symphonia, gated by `asr-audio` feature)
- **SenseVoiceSmall via sherpa-onnx** (`NEURON_ASR_RUNTIME=sherpa`, feature `sherpa`) — the official `sherpa-onnx` Rust binding (https://github.com/k2-fsa/sherpa-onnx, 1.13.x). Recognizer construction, fbank, LFR, CMVN and greedy CTC all live inside onnxruntime-backed C++ (`src/asr/sherpa.rs`).
- **SenseVoiceSmall via neuron's own tract ONNX stack** (`NEURON_ASR_RUNTIME=tract`, feature `tract`) — kaldi-style fbank (`src/asr/fbank.rs`), LFR stacking + CMVN stats parsed from the graph's `metadata_props` (`src/asr/onnx_meta.rs`), tract forward, in-repo greedy CTC (`src/asr/sensevoice.rs::ctc_greedy`). The export's dynamic PE chain must be moved out first -- by the Rust tool `cargo run --release --example prep_onnx_refactor -- --tool sensevoice <in.onnx> <out.onnx>` (the Python script `scripts/prep-sensevoice-onnx.py` was retired on 2026-12-08; the Rust tool's output is byte-identical to the retired script's, and the tool carries its own `--verify` comparator). See `docs/superpowers/specs/2026-09-26-sherpa-onnx-asr-backend.md`.
- **Embedding batched forward** (`encode_batch` + `BatchLongest` padding, single BERT forward)
- **Embedding base64 encoding** (`encoding_format: "base64"` → f32 LE bytes, base64 string)
- **Multi-reranker families** (BGE / mxbai / jina, gated by `NEURON_RERANK_RUNTIME`) — BGE: XLM-RoBERTa cross-encoder, real candle forward. **mxbai: WORKING since 2026-10-30** — mxbai-rerank-base-v2 is a *generative* Qwen2 (~0.5B, tied embeddings, no classifier head despite the model card) that answers `1`/`0`; `MxbaiRerankRuntime` builds the checkpoint's chat-template prompt, runs `ModelForCausalLM::forward`, and scores `sigmoid(logit["1"] − logit["0"])` (verdict ids from `1_LogitScore/config.json`, 16/15). Direction verified on real weights (relevant doc → "1" ≈ 1.00, irrelevant → "0" ≈ 0.00). Two load-bearing details: pass the UNPREFIXED VarBuilder to `ModelForCausalLM::new` (it adds `model.` itself), and use `ModelForCausalLM` not `Qwen2Model` — the bare model returns hidden states, not logits (the first cut scored hidden dims 15/16; found by the generation probe `examples/mxbai_score_check.rs`). **jina: WORKING since 2026-10-30** — jina-reranker-v2-base-multilingual's released checkpoint uses the flash-attention module tree (`roberta.encoder.layers.N.mixer.Wqkv` fused [Q;K;V], `norm1`/`norm2`, `mlp.fc1/fc2`, `emb_ln`), which vanilla candle `xlm_roberta` cannot load by name. `JinaRerankRuntime::load_remapped_safetensors` loads the safetensors into a HashMap and REMAPS the keys to vanilla names — splitting each fused `Wqkv` [3·hidden, hidden] linear into separate query/key/value linears by rows, renaming `out_proj`→`attention.output.dense`, `norm1`→`attention.output.LayerNorm`, `norm2`→`output.LayerNorm`, `mlp.fc1/fc2`→`intermediate.dense`/`output.dense`, `emb_ln`→`embeddings.LayerNorm`, and `encoder.layers.N`→`encoder.layer.N` — then builds the standard `XLMRobertaForSequenceClassification`. No architecture port needed: the math is vanilla, only the names differed. Direction verified on real weights (Paris doc 0.83, irrelevant ≈ 0.03). Gotcha learned: the remap must translate the SUBMODULE names too (`out_proj`→`dense`), not just split the fused tensor — the first cut produced `.dense.out_proj.weight` and the loader named the exact missing tensor. The three families each declare their OWN engine (`candle` / `mxbai` / `jina`).
- **Cohere rerank adapter** (`NEURON_RERANK_RUNTIME=cohere`) — proxies requests to Cohere's hosted `/v1/rerank` API; no local weights, requires `NEURON_COHERE_API_KEY`
- **Model scheduler** (2026-09-29; `src/scheduler/`, spec `docs/superpowers/specs/2026-09-29-model-scheduler.md`) — LLM requests on `/v1/chat/completions` + `/v1/messages` (OpenAI & Anthropic, SSE + non-streaming) queue against a memory budget: same-model runs immediately, a different model loads alongside when it fits, otherwise queued resident-model work drains first and idle residents are evicted LRU-first before the swap; idle models recycle after `NEURON_SCHEDULER_IDLE_SECS`. Memory reference values ship in `assets/model_memory_profiles.json` and are corrected at runtime by observed unload RSS (EWMA → `~/.neuron/models/scheduler/observed_profiles.json`). Disable with `NEURON_SCHEDULER_ENABLED=false` for the legacy always-load path. `LlmRuntimeRegistry`'s loaded cache is now a **std** mutex (never held across `await`) with a synchronous `unload()` — the scheduler evicts from lease-drop contexts; `EngineRegistry::unregister` covers the canonical table.
- **Laya decision scoring** (`POST /v1/decisions`) — non-autoregressive discriminative scorers (int8 ONNX, encoder-only, one forward per question) served natively via `tract`; scores a question's options plus an act-vs-escalate head with calibrated confidence. Convai ships **safetensors only, no ONNX** (`convaiinnovations/laya{,-multilingual,-typed-decisions}`), so the graph is upstream `scripts/export_onnx.py` → this repo's `examples/prep_onnx_refactor.rs --tool laya` (the Python script `scripts/prep-laya-onnx.py` was retired on 2026-12-08; the Rust tool's grounded output is semantically equal to the retired script's on every scope); `laya` is deliberately not a `SupportedModel` variant since nothing downloadable is loadable as-is. See `docs/superpowers/specs/2026-09-24-laya-decision.md`.
- **FlashAttention** for Llama 2/3 + Mistral (upstream candle-transformers) + Qwen 2/2.5/3 (via `src/llm/vendor/` with `use_flash_attn` + `From<upstream::Config>` + flash-attn forward branch); Phi-3/ChatGLM still warn + fall back to SDPA. Requires `--features flash-attn` + CUDA. **Qwen 3.5 is NOT covered** — its architecture is not the Qwen3 dense one (see "Qwen 3.5" below).
- **Qwen 3.5 is NOT served by the candle backend** (verified 2026-10-29 against the upstream `Qwen/Qwen3.5-*` configs). The real Qwen 3.5 `config.json` uses `model_type: "qwen3_5"` and nests the text tower under `text_config`, whose layers mix `linear_attention` and `full_attention` (`full_attention_interval: 4`, `attn_output_gate: true`, `partial_rotary_factor: 0.25`, mrope, `mtp_num_hidden_layers: 1`) — a gated-delta-net stack that upstream candle-transformers has **no module for**. `detect_arch` therefore rejects the config with an explicit "Qwen 3.5 is not supported by the candle backend" error (it must not fall through to the dense Qwen3 loader). `qwen3_5_moe` is in the MoE rejection list. Qwen 3.5 is servable through the `mistralrs` backend (mistral.rs v0.8.22 ships `MultimodalLoaderType::Qwen3_5` / `Qwen3_5Moe` and the auto-pipeline routes `Qwen3_5ForConditionalGeneration` to it) or through `llamacpp` from a GGUF (llama-cpp-sys-2 0.1.159's bundled llama.cpp implements `LLM_ARCH_QWEN35` / `LLM_ARCH_QWEN35MOE`). Every upstream size (0.8B / 2B / 4B / 9B / 27B dense + 35B-A3B / 122B-A10B / 397B-A17B MoE) is a **vision-language** model. **Qwen 3.8-27B inherits this verdict wholesale** — its published `config.json` is `model_type: "qwen3_5"` / `Qwen3_5ForConditionalGeneration` verbatim (64 layers = 48 linear + 16 full, 262144 ctx, one MTP layer, embedded vision tower). The loader path is **measured**, not just audited: `examples/qwen3_8_27b_smoke.rs` loads the family weights (Qwen3.5-4B bf16, same loader) and answers a fixed question correctly; the 27B itself remains shape-audited on the mistralrs leg (bf16 ≈54 GB exceeds local disk) and not-yet-run on the llamacpp leg (needs cmake + libclang to build `llamacpp`); registered in the catalog + `docs/reference/models.md` (en/zh). Measured side-finding, **now fixed**: mistralrs splits the model's `<think>` reasoning into `ResponseMessage.reasoning_content`, and neuron's mapping used to keep only `content` — thinking was discarded before the caller saw it (probe evidence: completion=210 tokens, content="7"). The reasoning now travels the whole chain: mistralrs mapper (non-stream + streaming deltas) → `ChatMessage`/`DeltaMessage.reasoning_content` → canonical `Reasoning` block (before the Text block) → OpenAI wire `reasoning_content` (DeepSeek/OpenRouter shape) / Anthropic `thinking` block — pinned by seam tests at every layer; the wire shape is additive (`skip_serializing_if`), so non-thinking responses are byte-identical to before.
- **Criterion benchmark suite** under `benches/perf.rs` (14 `bench_function` calls across all 5 model types; previously reported as 22 — corrected 2026-07-19)
- **Per-model benchmark harness** under `benches/model_bench.rs` (added 2026-10-29): one case per model in the capability catalog, run **in-process** through the public registry API (`register` → `runtime_for`) on the local device. `harness = false` (real forward passes take seconds, so the harness does its own warmup + p50/p95 and writes `target/model-bench-<device>.md`). Models whose weights are absent are reported as `skipped` with the reason, so the report doubles as a coverage matrix. Weights: `scripts/fetch-bench-models.sh`; the vision rows need `python scripts/export-yolo-onnx.py` (Ultralytics `.pt` → `model.onnx` + `config.json`). **CUDA builds need the MSVC environment** — nvcc cannot find `cl.exe` from a plain shell, so use `scripts\cuda-build.bat cargo bench --bench model_bench --features "candle,cuda,…"`.
- **Same-model × backend matrix** under `benches/backend_matrix.rs` (added 2026-11-19): the *other* question than `model_bench.rs` — **the same weights on every backend that can serve them**. One row per (model, backend, device); the two text backends locate the weights differently (candle via `NEURON_LLM_MODEL_PATH`, mistralrs via the directory as the model id) and the harness handles both. Every cell ends in exactly one of: a measured number, a **skip with the real reason** (candle's refusal to serve Qwen3.5's GDN stack is a *row*, not a footnote), or a failure with the real error. Writes `target/backend-matrix-<device>.md` with a speed table **and** a backend-coverage table. Run: `cargo bench --bench backend_matrix --features "candle,mistralrs"` (CUDA rows need `scripts\cuda-build.bat`).
- Runs only as an in-process library — the host binds the port, owns the process lifecycle, and calls `request_shutdown()` + `join().await` for graceful drain
- **Multi-source model registry** (`huggingface` + `hf-mirror` + `modelscope`): the puller accepts `<source>:<repo>` references and the platform default source is `modelscope` (set via `NEURON_DEFAULT_SOURCE`). `HF_TOKEN` and `MODELSCOPE_TOKEN` env vars authenticate against gated/private repos on their respective platforms.
- **One model, several addresses**: every supported model is one variant of the `SupportedModel` enum (`src/models/supported.rs`, one variant per model, `non_exhaustive`) and declares its download addresses there — a source id plus the repo on that source, best first. `Catalog::sources_of` turns them into the `SourceRef` list of a `CatalogEntry` (adding the `hf-mirror` twin of every `huggingface` address), so the UI can offer "download from ModelScope / mirror / HF" and `/v1/models` lists each model exactly once.
- **Puller management API**: `GET /v1/models/pull` lists active + completed jobs, `DELETE /v1/models/pull/{job_id}` cancels in-progress downloads (writes `JobStatus::Cancelled`). Failed downloads auto-clean the partial on-disk directory.
- **Platform default model**: `minicpm5-1b` (OpenBMB MiniCPM5 1B, Apache 2.0, standard `LlamaForCausalLM`, 131K context, hybrid `<think>` reasoning). Loaded via the `candle` runtime — auto-detected from `config.json` `architectures = ["LlamaForCausalLM"]`. **FIXED 2026-10-30 (gap found 2026-10-29 by `benches/model_bench.rs` on real weights)**: candle's `llama::Config` had no `head_dim` field, so `q_proj` was sized `[hidden, hidden]`, but MiniCPM5-1B's attention is 16 heads × head_dim 128 = 2048 ≠ hidden 1536 — the loader panicked with a shape mismatch, and candle's `Block::load` even `unwrap()`s it (process abort). `src/llm/vendor/llama_hd.rs` now vendors llama with explicit `head_dim` (upstream-compatible when the field is absent — every llama dispatch routes through it), fixes the q/kv projection sizing AND the attention-output reshape (`heads × head_dim` width before `o_proj`, not `hidden_size`), and propagates load errors instead of unwrapping. The 1B measured **62.4 tok/s on an RTX 3090** — the fastest LLM row. The config-dispatch unit test never caught this because it never loads weights; the per-model bench did.

## When to edit what

| You want to... | Edit file | Caveat |
|---|---|---|
| Add a new LLM architecture | `src/llm/candle_runtime.rs` | Update `Qwen3::new` / use correct model struct from `candle_transformers::models` |
| Add a new TTS model | `src/tts/voxcpm_burn/` | 0.5B: vendored from `madushan1000/voxcpm_rs`, pre-converted burn `.mpk` weights. VoxCPM2: `voxcpm2_model.rs` + `audiovae_v2.rs`, loads upstream safetensors/pth directly via `weights.rs` |
| Add a new model type (e.g. embedding) | Create new `src/<model_type>/mod.rs` | Follow the 10-step pattern (see the "Adding a new model type" checklist below and prior specs under docs/superpowers/specs/) |
| Add a new vision task (classify/segment/pose) | Extend `src/vision/lora.rs` + `candle_yolo.rs` | v1.0 implements full task dispatch + response shape + LoRA; detect head has preprocessing/NMS wired, classify/segment/pose are stubs pending heads |
| Add a new vision model family (RT-DETR / DETR / RF-DETR / Florence-2) | Create new `<family>.rs` in `src/vision/`, add a new `VisionImpl` variant, wire the loader | Add a `SupportedModel` variant in `src/models/supported.rs` **and** a row in `default_capabilities()` in `src/capabilities/catalog.rs` — a test fails until both exist |
| Add a new output layout to the ONNX backend | Extend `OrtOutputLayout` in `src/vision/ort_runtime.rs` and add a new decoder function (see `decode_yolov8_output` / `decode_rfdetr_output` for templates) | The unified `decode_detection_output` dispatcher routes by layout; add a new match arm |
| Add a new ONNX executor to the `ort` backend | Replace `build_session` in `src/vision/ort_runtime.rs` | The `OrtSession` type alias lets you wire in `ort` / `tract` / `onnxruntime` without touching the rest of the runtime |
| Add a new engine backend | `src/llm/` (new file) + wire into registry `runtime_for()` dispatch + add Cargo feature | Match the `LlmRuntime` trait shape |
| Add a new model type (register it) | `state.rs` + `config.rs` (ModelRegistration) | Add registration processing loop in `ServerState::new` for the new capability |
| Wire registrations from config | `state.rs` (process `config.registrations` per capability) | Each cap needs its own `Impl::parse` loop |
| Add a new model source (e.g. ModelScope, hf-mirror) | `src/models/<name>.rs` + `src/models/source.rs` + `src/server/state.rs` | Implement `Source` trait; register in `SourceRegistry::with_defaults()` AND in `ServerState::new`'s source registry block. If the source speaks HF-protocol use `HuggingFaceSource::with_identity()` so it gets a unique id. |
| Add a new HTTP endpoint | `src/server/mod.rs` (handler) + `routes` block | Follow OpenAI shape if it's a vendor endpoint |
| Add a new env var | `src/config.rs` (default field) + `src/server/mod.rs` (env-var dispatch in `ServerState::new`) | Document in docs/reference/env-vars.md (both locales) and docs/concepts/engines.md |
| Add a new Tauri command (when embedded) | `src/embedded.rs` (the public API) + host project's `src-tauri` integration | Don't break the `NeuronHandle` contract |
| Add a new reranker family (e.g. Cohere) | `src/rerank/<name>.rs` + register `RerankImpl` variant in `src/rerank/mod.rs` | Match `RerankRuntime` trait shape; add env-var arm in `state.rs` |
| Add a new TTS stream format (mp3 streaming, opus) | extend `synthesize_stream` impl or override per-runtime | The trait's default impl uses 16 KiB chunks; override if the runtime can yield in a more efficient shape |
| Add a new ASR audio format (e.g. AAC) | `src/asr/audio.rs` | Add a `detect_format` arm + decode path via symphonia |
| Add a new SenseVoice engine | `src/asr/{sherpa,sensevoice}.rs` + `examples/prep_onnx_refactor.rs --tool sensevoice` | sherpa runs the export unchanged (`NEURON_ASR_RUNTIME=sherpa`); the tract path needs the prep script first because tract 0.21 cannot translate the export's dynamic `Range` PE chain |
| Add a new decision model / scorer | `src/decision/tract_session.rs` (`from_dir`) + `examples/prep_onnx_refactor.rs --tool laya` | The graph must be prepped first (grounded dims + `DynamicQuantizeLinear` decomposition) or tract cannot load it. Keep `OUTPUT_NAMES` in sync with the export's `graph.output` order — tract discards output tensor names. |
| Add a new PP-OCR model variant (e.g. v5 mobile tiers, multilingual rec) | `src/models/supported.rs` (a variant with no download address and a `runtime_only_reason`) **and** `src/capabilities/catalog.rs` (capability row) + the model dir layout | A model dir = `det.prepped.onnx` + `rec.prepped.onnx` + `dict.txt`, optional `rec-<pack>/` language-pack subdirs (all prepped with `scripts/prep-ppocr-onnx.py` — metadata-only: dotted TDim symbols + `floor(...)` value_info hints break tract). Register with `capability = "ocr"`, `engine = "paddle-ocr"`. Pack dicts are `ppocr/utils/dict/ppocrv5_<script>_dict.txt`, not the v3-era `<script>_dict.txt` |
| Add a new OCR engine (e.g. `ort` executor, PP-Structure layout) | `src/ocr/paddle_runtime.rs` (`PlanCache` session) or a new `OcrImpl` variant in `src/ocr/mod.rs` + registry arm | The det/rec graphs take dynamic H×W / W, so tract plans are compiled per concrete shape — keep the det (H,W) plan cache and the 64 px rec width-bucketing, or compile time dominates |
| Extend the model scheduler to another capability | handler: `acquire` → execute with the lease (streaming: `HoldingStream`); add an `Arc<ModelScheduler>` + unload handle in `ServerState::new` | The scheduler is capability-generic (`Capability` keyed); v1 wires LLM only. The unload handle must reach every cache holding that capability's weights. |

### OCR (PP-OCR, loadable, 2026-10-09)

`POST /v1/ocr/recognize` serves a two-stage PP-OCR pipeline (DB++ text
detection + SVTR-LCNet recognition), gated by the `ocr` meta feature —
enabled by either executor feature, `tract` (default, pure Rust) or `ort`
(fast, host-supplied onnxruntime).
Weights are the official ONNX exports from the HF `PaddlePaddle/PP-OCRv5_*_onnx`
/ `PP-OCRv6_*_onnx` repos (Apache-2.0), prepped with
`scripts/prep-ppocr-onnx.py` — a metadata-only rewrite (Paddle2ONNX emits
`DynamicDimension.0` dotted symbol names and `floor(...)` value_info shape
hints that tract's TDim parser rejects; the export graphs themselves are pure
CNN + MatMul/Softmax with no `Range`/custom ops). Verified 2026-10-09 against
onnxruntime on all six v5-mobile/server + v6-medium det/rec exports
(max abs diff ≤ 2e-6 det maps, ≤ 2e-4 rec softmax) — parity spikes under
`target/ocr-spike/` + `target/ort-spike/` are scratch, not tracked.

Load-bearing points:

1. **`OcrRuntimeRegistry::default_runtime` never loads** — it always returns
   `UnavailableOcrRuntime`. Blocking on `runtime_for` from `ServerState::new`
   panics with "Cannot start a runtime from within a runtime" (every
   `#[tokio::main]` host); the lazy load happens on the handler's
   `runtime_for` async path. Same shape as the decision registry.
2. **Plan caches bound tract's per-shape compile cost.** Both graphs have
   dynamic extents; `PlanCache` compiles one plan per concrete (h, w), capped
   at 8 entries with FIFO eviction. rec widths are bucketed to multiples of
   64 (`rec_bucket_w`) so line crops don't multiply cache misses.
3. **DB++ post-processing is pure Rust** (`src/ocr/db_postprocess.rs`):
   binarize → 8-connected components → convex hull → min-area rect (rotating
   calipers) → box-thresh filter → unclip expansion
   (`offset = area·ratio/perimeter`). Output boxes are axis-aligned; rotated
   text crops keep their background (acceptable v1 trade-off vs OpenCV's
   polygon clipping).
4. **CTC layout mirrors `CTCLabelDecode`**: token 0 = blank, last = space,
   dict lines between. `ppocrv5_dict.txt` (18383) + 2 = the 18385-vocab
   export; v6 = 18710. The runtime errors (`invalid_input`) on vocab/graph
   mismatch instead of decoding garbage. Rec outputs are batch-major
   `[B, T, vocab]` in these exports (not Paddle's native `[T, B, V]`).
5. **Preprocessing replicates PaddleOCR verbatim, including BGR**: det uses
   ImageNet means applied to B, G, R in that order (channel 0 ← rgb[2]);
   rec uses `(x/255 − 0.5)/0.5` with zero-pad in normalized space, right-padded
   to the 64 px bucket. `DetResizeForTest` caps the longest side at
   `det_max_side` (default 960; v6 medium release default is 736) and rounds
   both sides to the *nearest* multiple of 32.
6. **Executors: tract is the default, `ort` the fast path** (`NEURON_OCR_EXECUTOR=ort`).
   Both implement the `OcrSession` trait in `src/ocr/paddle_runtime.rs`.
   tract CPU runs these CNNs 5-12× slower than onnxruntime (measured
   2026-10-09: v6 medium det 3.7 s vs 0.5 s at 736²; rec 120-233 ms vs
   10-35 ms per line) and pays a per-shape plan compile. The `ort` executor
   (`src/ocr/ort_session.rs`, feature `ort`) runs dynamic shapes natively —
   no plan cache — and measured 10.3× faster end-to-end on the smoke
   workload (526 ms vs 5.4 s including first compiles). The `ort` feature
   uses **load-dynamic** (host supplies `onnxruntime.dll` via
   `ORT_DYLIB_PATH` or `PATH`; rc.12's vitis.rs gating bug #547 is fixed in
   rc.13) — do NOT switch to static `download-binaries`: its /MD CRT
   objects conflict with the /MT objects cc-based deps (`esaxx_rs`) emit on
   Windows and fail linking with LNK2038. ort sessions live in a fixed pool
   (`NEURON_OCR_SESSIONS`, default 2) because `run` takes `&mut self`;
   tract plans are shared through `Arc` and need no pool.
7. **Multilingual rec packs** (`src/ocr/lang_route.rs`): optional
   `rec-<pack>/` subdirectories of the model dir hold per-script rec graph
   + dict pairs (upstream repos are `PaddlePaddle/<code>_PP-OCRv5_mobile_rec_onnx`
   — **named by language code**, not by our pack name: `latin_`, `korean_`,
   `cyrillic_`, `arabic_`, `devanagari_`, `th_`, `el_`, `te_`, `ta_`
   ⇒ ⇒ looking a repo up by our pack name gets a 404). A
   request's `languages` field routes the request to ONE rec model: BCP-47
   codes through the static table (`fr`→`rec-latin`, `ko`→`rec-korean`,
   `ru`→`rec-cyrillic`, `ar`→`rec-arabic`, `hi`→`rec-devanagari`,
   `th`→`rec-thai`, `el`→`rec-greek`, `te`→`rec-telugu`,
   `ta`→`rec-tamil`; `zh`/`en`/`ja` and unrouted codes stay on the
   default rec), or an exact pack name (`"latin"`) as the escape hatch.
   Packs build lazily on first routed request and cache. Response `languages`
   reports the pack actually used (`"default"` / `"latin"` / …).
   ⚠️ **包目录里的文件名是固定的**（`src/ocr/paddle_runtime.rs` 的
   `discover_rec_packs` ／ `find_file`）：图只认 `rec.prepped.onnx` ／
   `rec.onnx` ／ `rec_infer.onnx`，词表只认 `dict.txt` ／ `keys.txt` ⇒ ⇒
   上游那两个名字（`inference.onnx` ＋ `ppocrv5_<code>_dict.txt`）**照搬进去
   不认** ⇒ ⇒ 加载器打
   `[neuron] ocr: language pack dir <dir> lacks a rec graph or dict; ignored`
   并**静默丢掉那个包** ⇒ ⇒ 随后的请求报
   `languages routed to pack 'thai' but no rec-thai/ directory exists in the model dir`
   （目录其实在，只是从头就没被发现）。
   ⚠️ **词表大小必须与图的输出宽度逐字对上**（空白符 ＋ 行 ＋ 末尾空格）：
   拉丁 836 → 838、泰 524 → 526、希腊 354 → 356、泰卢固 540 → 542、
   泰米尔 513 → 515 ⇒ ⇒ 对不上时在**第一次路由到该包的识别请求**上被拒，
   错误信息带两边的词表大小 ⇒ ⇒ 旧 v3 时期的 `<script>_dict.txt` 与 v5 导出不配。
   ⚠️ **仓里没有脚本会替你抓语言包** —— `scripts/fetch-bench-models.sh` 只抓
   默认 rec（`PaddlePaddle/PP-OCRv5_mobile_rec_onnx` ＋ `..._det_onnx`），
   **没有**任何脚本或清单列出那几个带语言码的仓 ⇒ ⇒ 包目录得自己摆。
   ⚠️ **那张映射表只有一份** —— 真值源是 `pack_for_language`
   (`src/ocr/lang_route.rs:33-49`) ⇒ ⇒ `docs/howto/ocr.md` §5 与本条都
   **照它抄** ⇒ ⇒ 谁也不自己留一份 ⇒ ⇒ 改了那张表，两处一起改（**不许**
   只改一处 ⇒ ⇒ 三处各写一份 ⇒ ⇒ 迟早对不上）。
   ⚠️ **上游按语言码命名，我们按文字系统命名** —— `rec-thai/` 的图来自
   上游 `th_PP-OCRv5_mobile_rec_onnx`、词表来自 `ppocrv5_th_dict.txt`，
   `rec-greek/` 是 `el_…` ＋ `ppocrv5_el_dict.txt`，`rec-telugu/` 是 `te_…`
   ＋ `ppocrv5_te_dict.txt`，`rec-tamil/` 是 `ta_…` ＋ `ppocrv5_ta_dict.txt`
   ⇒ ⇒ **那是上游那一份的名字**；**摆进包目录时必须改名**（见上面那条）
   ⇒ ⇒ 按包名去 HF 上找仓会 404。
   ⚠️ **归一只有一份**（家族级 `synapse-languages` crate 的 `normalize_tag`
   —— 只截主标签，**不做前缀匹配**，否则 `zhongwen` 会被判成中文、
   `engineering` 被判成英文）⇒ ⇒ 父仓 `shadow` 的
   `scripts/check-language-vocabulary-cross-repo.mjs` 逐字比对 Rust ⇄ Dart
   （⇄ TS）的归一用例表 ⇒ ⇒ 归一语义不许在任一仓里另写一份。
8. **Optional layout model** (`src/ocr/layout.rs`, `ort` executor only):
   `layout.onnx` (PP-DocLayoutV3, HF `PaddlePaddle/PP-DocLayoutV3_onnx`,
   ~130 MB) in the model dir adds document structure — `layout[]` regions
   (25 classes: text/table/image/formula/…) in the response plus a per-line
   `kind` stamped from the smallest containing region. The yml lies about
   preprocessing; the verified contract is: RGB stretched to 800×800,
   `pixel/255.0` (raw 0-255 yields degenerate ~0.05 scores),
   `im_shape`=(h,w), `scale_factor`=(800/h, 800/w), output boxes
   `×(800/W, 800/H)` to reach source pixels. The op set (GridSample,
   ScatterND, dynamic Range) exceeds tract 0.21 — tract-only builds ignore
   the file with a warning. (No runtime kill-switch — omitting the file is
   the way to skip it.)
9. **Table structure (SLANeXt wired, `ort` only)**: `table.onnx`
   (`PaddlePaddle/SLANeXt_wired_onnx`, ~368 MB) in the model dir + layout
   running turns every `table` layout region into assembled `<table>` HTML
   on `LayoutRegion::html`: the region is re-cropped, SLANeXt predicts one
   cell quad per structure step (`loc [1,T,8]`, xyxyxyxy normalized to the
   512 canvas; `struct [1,T,50]` gates which steps are cells), and the
   already-recognized lines are assigned to cells by center containment.
   Decoding hard-won facts (all verified 2026-10-09): the alphabet is
   CTC-layout (0=blank, 1..48 = yml dict order, 49=space — `id 5`=`<tr>`,
   `id 6`=`</tr>` on a 4×4 grid); the wired export marks cells with
   `<td`-variant AND attribute tokens (`rowspan`/`colspan` carry the cell
   quads), so cell = non-structural id (`STRUCTURAL_IDS` =
   0,1,2,3,4,5,6,9,10,49) with a valid quad; preprocessing is RGB (the
   table ymls lie about BGR like layout's does), keep-ratio into 512²,
   top-left paste, `/255` + ImageNet. Known v1 limits: overlapping quads
   can duplicate/merge cells on synthetic tables (dedupe needs real-world
   tuning); colspan/rowspan spans are not reconstructed. Omitting
   `table.onnx` skips it (no runtime kill-switch).
10. **Table structure: SLANet_plus export is broken, use SLANeXt** (spiked
   2026-10-09, scratch under `target/ocr-table-spike/`): the official
   `PaddlePaddle/SLANet_plus_onnx` ONNX runs but its Loop-based
   autoregressive decoder is decoupled from the image — white noise, a
   blank canvas and a real table all decode to the same degenerate
   `<tr> rowspan="20" </tr>` sequence (RGB vs BGR identical too). The
   working PP-StructureV3 stack is **SLANeXt** (non-autoregressive, no
   Loop — that's why it exports cleanly): HF `PaddlePaddle/SLANeXt_wired_onnx`
   / `SLANeXt_wireless_onnx` (~368 MB each, wired = bordered tables),
   `PP-LCNet_x1_0_table_cls_onnx` (6.8 MB, wired/wireless router) and
   `RT-DETR-L_wireless_table_cell_det_onnx` (129 MB). Reference decode:
   ppocr-rs (`github.com/dariofinardi/PaddleOCR-OCR-rs`, Apache-2.0) —
   512 square canvas, ImageNet norm on **RGB** (the table ymls also lie
   about BGR), `<td`-like tokens carry the loc regression; the SLANeXt
   vocab is `table_structure_dict.txt`-shaped with merged `<td></td>`
   tokens. Not wired yet — next increment.

### MOSS-Image (text-to-image capability, 2026-10-30; real image verified 2026-11-01)

**It generates real images.** The full pipeline runs natively on an
RTX 3090 (24 GB) with the real 27 GB checkpoint: a 1024×1024 PNG that
matches the prompt (a grey tabby cat wearing a **red scarf** by a
**window**, **snowy forest** outside), 6 min 16 s for 50 steps on the
3090 with the staged residency. Build it with
`scripts\cuda-build.bat cargo build --release --example neuron_server --features candle,cuda`,
run with `NEURON_IMAGEGEN_RUNTIME=moss-image` + `NEURON_DEVICE=nvidia`.

neuron gained its first **text-to-image capability**: `imagegen`, served
at `POST /v1/images/generations` (OpenAI Images shape, `b64_json`).
The model is OpenMOSS **MOSS-Image** (Apache-2.0, released 2026-10-16):
a 5B single-stream DiT + a Qwen3.5 hybrid-GDN text encoder + a FLUX.2
small decoder VAE, 13.6B params / ~27.2 GB of BF16 safetensors in one
HF repo. Activation: `NEURON_IMAGEGEN_RUNTIME=moss-image` (+ the
default `candle` feature); weights load from the upstream repo layout
**directly** — no conversion. Full rationale + porting notes:
`docs/superpowers/specs/2026-10-30-moss-image-text-to-image.md`.

Everything is vendored into `src/imagegen/moss_image/` — candle 0.11
has no module for the gated-delta-net text stack, and the DiT is a
single-stream joint-sequence transformer (shared time modulation,
4-axis RoPE), not a Flux double-stream. Load-bearing points:

1. **The text encoder is the expensive part** (~8.4B of the 13.6B).
   `model_type: qwen3_5` is 32 text layers = 24 Gated DeltaNet + 8 full
   attention (`head_dim` 256, partial rotary 0.25, interleaved mrope,
   `attn_output_gate`). `src/llm/candle_arch.rs` maps `qwen3_5` onto
   the *dense* Qwen3 loader — that path cannot read this checkpoint, so
   the hybrid stack is ported here (prefill-only; the `visual.*` tower
   is never touched).
2. **Three silent-NaN traps in the port** (all now guarded by unit
   tests): an RMSNorm must *divide* by the RMS (`broadcast_mul` with
   `var^-0.5`, NOT `broadcast_div` — the inversion grows activations by
   ~10⁶ and makes attention scores `inf`); the GDN tril mask must be
   applied **before** the `exp` (the reference does `.tril().exp()`,
   and `exp(+hundreds)` → `inf` → `inf·0 = NaN`); and the chunk
   recurrence must keep `g_last` **un-exponentiated** when computing
   `(g[..., -1] − g[..., :]).exp()`.
3. **candle's `+`/`-` do not broadcast** and its `matmul` is 4-D only —
   the GDN chunk kernel folds its NC axis into the batch dim (or
   squeezes per chunk) before every matmul, and the UT transform's
   `attn[..., i, :i]` must squeeze the fixed row index like torch does.
   Note also that the reference **reassigns** `value = attn @ v_beta`
   before the chunk loop reads it — a port that keeps the raw `v`
   computes a different recurrence (it drops the `beta` factor). A
   `beta = 1` unit test cannot catch that; the analytic anchor uses
   `beta = 0.5` for exactly that reason.
4. **The FLUX.2 decoder's mid block runs at the largest channel count**
   (384), while `conv_norm_out`/`conv_out` run at the smallest (96).
   The latent path is BN de-normalization → 2×2 pixel unshuffle →
   `post_quant_conv` → decoder, all fp32.
5. **The scheduler's sigma grid is snapped to the training grid**, not
   continuous — a 50-step run has exactly 50 distinct sigmas
   (`1.0, 0.996, 0.992, 0.987, 0.983, …, 0.024`, verified against the
   upstream Python). The CFG negative branch **skips DiT block 22**
   (two forwards per step, not three).
6. **The weights are bf16 by default** (`NEURON_IMAGEGEN_DTYPE`), which
   is what the checkpoint ships (no conversion → the resident memory is
   the file size, ~27 GB) and the only half-precision dtype candle's
   **CPU** backend can matmul (bf16 gemms are widened to f32; there is
   no f16 CPU matmul). Practical speeds need a GPU: the CPU is a
   multi-PFLOP-per-image workload. A 24 GB card works in the staged
   mode (peak ≈ one component); the `cached` mode needs all 27 GB and
   is refused on smaller cards.

7. **Numerical parity against the upstream implementation**
   (`src/imagegen/moss_image/parity.rs` + the fixtures in
   `testdata/`). `scripts/gen-moss-parity.py` runs the **upstream code
   itself** — the GDN kernel from the installed `transformers`
   package (`transformers.models.qwen3_5.modeling_qwen3_5`), the DiT
   from the upstream `pipeline_moss_image.py` — and dumps
   deterministic inputs plus the reference outputs; nothing upstream
   is re-typed, so it is a real reference rather than a second
   transcription. The Rust test compares element-wise:
   `cargo test --lib moss_image::parity -- --nocapture`. Measured
   2026-10-30 (fp32, CPU): GDN kernel 1.1e-6, DiT 2.0e-6, DiT with a
   skipped block 1.3e-6 (float32 summation order, nothing semantic).
   **This caught the last two silent bugs**, which shape-level tests
   cannot see: the modulation chunks were read in the wrong order
   (upstream unpacks `shift_a, scale_a, gate_a, shift_f, scale_f,
   gate_f` — the port had scale and shift swapped), and the attention
   gate was applied to the wrong side of the output projection
   (upstream: `x + proj['o'](attn) * gate_a`; the port:
   `proj['o'](x + attn * gate_a)`). Before the fix the DiT's relative
   error was 0.38.
8. **Real-weight verification** (`src/imagegen/moss_image/real_weights.rs`
   + `scripts/gen-moss-real-ref.py`): the reference side runs the
   upstream implementations on the **real checkpoint** (transformers'
   `Qwen3_5Model`, the repo's own `pipeline_moss_image.py`,
   diffusers' `AutoencoderKLFlux2`) and dumps their outputs; the
   Rust test runs neuron's port on the same weights and compares
   element-wise: `cargo test --lib real_weights -- --ignored --nocapture`.
   The **VAE matches on the real weights** (relative error 1.5e-5
   against diffusers, measured 2026-10-30). The text encoder and the
   DiT need a host with a CUDA-enabled PyTorch and more RAM than a
   16 GB box (the text encoder is 8.4B parameters — a fp32 reference
   does not fit), so they are covered by the formula-level parity
   above instead. The tests **skip** when their reference is missing,
   so the suite stays green without the checkpoint.
   **This caught the prompt-template bug**: the upstream chat template
   renders `<|im_start|>user\n…<|im_end|>\n<|im_start|>assistant\n<think>\n`
   and neuron's hard-coded template had dropped the four turn
   markers — the model would have seen a malformed conversation on
   every request. The check compares the rendered text **and** the
   token ids (32 for the reference prompt). Note that the turn
   markers are invisible in most terminal output (they look like
   `<|…|>` and get filtered), so the comparison is done on the raw
   bytes, not on what a human reads.
9. **candle's CUDA matmul rejects strided operands.** The CPU backend
   tolerates the non-contiguous views that `transpose`, `narrow` and the
   RoPE arithmetic produce; the CUDA backend fails with "matmul is only
   supported for contiguous tensors". Every matmul input in the DiT, the
   text encoder's full attention and the GDN kernel materialises its
   operands with `.contiguous()`. This only shows on a GPU run.
10. **The registry's memory budget is a placeholder.** `ResourceTracker`
   ships a hard-coded 8 GB GPU / 16 GB CPU budget, so a 17 GB model cannot
   even be *registered* on a 24 GB card — and the registration error was
   swallowed by `let _ =`, surfacing as a confusing "ModelNotRegistered".
   The image-generation registry probes the device's memory (`nvidia-smi`,
   once at startup) and the registration estimate is the **peak residency**
   (~18 GB staged, ~28 GB cached), not the total.
11. **Staged residency** — the pipeline is ~27 GB at f16, which does
   not fit a 24 GB card, so the components load **per stage**: the
   text encoder encodes the prompt and is dropped, the DiT samples
   and is dropped, the VAE decodes. Peak residency is one component
   (~17 GB). `NEURON_IMAGEGEN_RESIDENCY=cached` keeps them all
   resident instead (faster, needs the memory).
12. **The HTTP contract is covered** (`src/imagegen/http_tests.rs`,
   mock runtime, no weights): the response shape, the base64 PNG
   payload, the parameter mapping, the defaults and every error
   path. Writing those tests surfaced a **pre-existing bug in every
   capability registry**: `ServerState` clones each registry twice —
   once for the `Arc` the handlers read, once for the lock the
   dynamic `register_model` path mutates — and `registered` was a
   plain `Vec`, so a clone **copied** it. A runtime-registered model
   landed in the lock's copy and the handler never found it
   ("ModelNotRegistered"). **Every registry is fixed now** — the
   `registered` list lives behind a shared `Arc<Mutex<_>>` (all nine
   registries of 2026-10-31; `chronos2` joined later and was born
   shared), and so does the resource tracker (`imagegen` was the last
   holdout, fixed 2026-11-19), pinned by
   `src/imagegen/registry_sharing_test.rs`. The `llm` case mattered:
   `register_model` is the documented path for a host to load a model
   at runtime.
13. **The remaining gap is the text encoder's own real-weight
    comparison** — 16.8 GB of weights, and the reference side needs a
    CUDA-enabled PyTorch. Its *formulas* are covered by the parity
    tests above; the DiT and the VAE are verified on the real weights.

14. **Weight-path + shape verification**
   (`src/imagegen/moss_image/weight_names.rs`): a recording
   `VarBuilder` backend answers every request with a one-element
   tensor and remembers the path **and the requested shape**, so
   building the three modules yields exactly what the port asks for
   (without materializing 27 GB). Two `#[ignore]`d tests fetch the
   upstream index files + shard headers (a few MB) and diff:
   `cargo test --lib verify_weight_paths_against_upstream -- --ignored`
   and `cargo test --lib verify_weight_shapes_against_upstream -- --ignored`.
   Verified 2026-10-30 against `OpenMOSS-Team/MOSS-Image-Base`:
   transformer 462/463 read (only `rope.bands` — a derived constant
   neuron rebuilds), text_encoder 426/759 (the 333 unread are all
   `visual.*` — text-only inference skips the vision tower), VAE
   142/251 (the rest is the encoder half of a decode-only VAE). Zero
   missing paths, zero spurious requests, and **all 1,030 requested
   shapes match** the upstream headers (so the Linear orientations and
   conv layouts are right). The **unused** direction is the one that
   catches a silent mistake: `linear_no_bias` where the checkpoint
   carries a bias leaves that bias unread and the model quietly wrong.

### EmbeddingGemma 2 (loadable, 2026-11-02)

`NEURON_EMBEDDING_RUNTIME=gemma2` registers Google's
`google/embeddinggemma-2` (Apache-2.0, 2026-10) — the first non-BERT
embedding family, served at `POST /v1/embeddings` with native MRL
support. 744M params / ~1.49 GB bf16 in one unsharded safetensors;
the upstream HF repo layout loads directly, no conversion. Weights:
`NEURON_EMBEDDING_MODEL_PATH` or `<model root>/gemma2/embeddinggemma-2/`
(ModelScope and HF both carry the repo; the catalog entry lists both
sources). Text-only scope: the checkpoint's vision/audio towers are
never loaded.

Load-bearing points (full rationale in
`docs/superpowers/specs/2026-11-02-embeddinggemma2.md`):

1. **The architecture is NOT the candle `gemma4` module** despite
   sitting on a Gemma-4-style tower — the checkpoint's text model is
   an *encoder*: bidirectional attention on every layer (no KV cache),
   per-layer embeddings (PLE — a 512→24×512 projection of the token
   embeddings gating every decoder block, each block ending in a
   trained `layer_scalar`), a bare RMSNorm on V (no weight tensor),
   attention scaling 1.0 (the QK norm replaces 1/√d), two head shapes
   (the four `full_attention` layers 5/11/17/23 use head_dim 512 /
   1 KV head; the twenty `sliding_attention` layers use head_dim 256 /
   2 KV heads), dual RoPE (θ=1e6 full / θ=1e4 sliding, `rope_type:
   "default"`), no lm_head — the tower ends `norm →
   embedding_projection` (Linear 512→768, no bias) and the runtime
   applies the sentence-transformers steps (masked mean pool + L2).
   Everything is vendored under `src/embedding/gemma2/`.
2. **The bidirectional sliding-window rule is `|q − kv| <= window`
   (inclusive)** — upstream `masking_utils`' bidirectional overlay,
   NOT the causal overlay's `kv > q − window`. The additive mask uses
   a finite large negative (-1e9), so a fully-blocked padded query row
   produces uniform attention instead of NaN (the same trick as
   upstream's `finfo.min`); the masked mean pool drops those rows.
3. **The GQA KV expansion must be INTERLEAVED (`repeat_interleave`
   semantics), not `Tensor::repeat`'s block form.** `Tensor::repeat`
   pairs query head 2 with KV head 0 and query head 3 with KV head 1 —
   semantically wrong but structurally valid, so shapes never catch it.
   This was the layer-0 divergence (max_abs 4.6 on layer00 while embed
   and PLE were exact) the parity probe isolated on 2026-11-02; the
   fix is `unsqueeze + expand + contiguous + reshape` in
   `repeat_kv_interleaved`. The mage_vl `repeat((0, rep, 1, 1))` fix
   guards the same trap one level up — both fail silently, so the
   parity test is the only net.
4. **Verification chain** (all three run against the real 1.49 GB
   checkpoint): `verify_egemma2_weight_paths` (recording `VarBuilder`
   vs the safetensors header fetched over a Range request — 413/413
   paths matched, zero missing, zero shape mismatches, and the strict
   direction: all 413 `language_model.*` tensors are actually read);
   `egemma2_parity` (element-wise vs upstream transformers ≥5.18 fp32
   eager, fixture produced by `scripts/gen-egemma2-parity.py` —
   measured rel 5.6e-7, fp32 summation order only); `real_weights_embed`
   (semantic sanity cos(cat,cat-rug)=0.854 > cos(cat,quantum)=0.589,
   MRL `dimensions=256` truncation + re-normalization, padded-batch
   vs solo embedding cos 0.999999). The parity probe caught the GQA
   bug; the semantic test alone would have passed both before and
   after the fix (0.79/0.71 vs 0.85/0.59 — related beat unrelated
   either way).
5. **Compute dtype: f32 on CPU, bf16 on CUDA** (`compute_dtype`) —
   the model card forbids f16. f32 CPU residency ≈ 1.1 GB (the text
   tower is 270M params). Sequence truncation defaults to 2048 tokens
   (`NEURON_EMBEDDING_GEMMA2_MAX_SEQ`) to bound the seq² mask.
6. **`dimensions` is a wire-level field now** (`EmbeddingRequest`
   + `EmbeddingHttpRequest`): MRL runtimes truncate + re-normalize;
   the MiniLM runtime ignores it (documented, no behavior change).
   The ST task prompts (`task: search result | query: `, `title: none
   | text: `) are documented in the spec but NOT applied by v1 —
   raw text is served; a `task` passthrough field is the obvious
   follow-up.

### VoxCPM2 (loadable, 2026-09-27)

The OpenBMB 2026-04 release of VoxCPM (2B params, 48 kHz AudioVAE V2, 30 languages, three cloning modes — Voice Design, Controllable Cloning, Ultimate Cloning) is now **loadable** via `NEURON_TTS_RUNTIME=voxcpm2` (feature `voxcpm`). The former P0 list is closed except model-level streaming:

1. ~~**AudioVAE V2 port**~~ — landed as `src/tts/voxcpm_burn/audiovae_v2.rs`: same encoder as V1 (reused), decoder gains a sixth upsampling stage (`decoder_rates = [8, 6, 5, 2, 2, 2]`, `decoder_dim = 2048`, total ×1920 → 48 kHz) plus per-block **sample-rate conditioning** (`SampleRateConditionLayer`, `scale_bias` embeddings indexed by `torch.bucketize(sr, [20000, 30000, 40000])`; 48 kHz → bucket 3).
2. ~~**2B-parameter model config**~~ — landed as `src/tts/voxcpm_burn/voxcpm2_model.rs` (`VoxCPM2Config` serde-mirrors the upstream `config.json`; `VoxCPM2<B>` model). V2 deltas vs the V1 vendored tree: new `fusion_concat_proj` (`Linear(2h → h)`) fusing encoder output + masked feature embed into the residual LM's input; `residual_lm_no_rope: true` (RALM drops RoPE — `MiniCPMConfig::no_rope`, `rope_emb` is now `Option`); LocDiT V2 feeds the LM condition as **two raw prefix tokens** (`cat(lm_to_dit, res_to_dit)` along features, timestep as a separate token, slice offset `prefix + 2 + 1`); patch_size 4; FSQ latent 512; 28L/2048h TSLM (vocab 73448); 12L LocEnc + LocDiT.
3. ~~**Voice cloning wire format**~~ — `SpeechRequest` gains optional `reference_audio` (base64 / `data:` URI / server-local file path, decoded to mono 16 kHz via `src/tts/clone_audio.rs`, 30 s cap) and `prompt_text` (transcript). Reference-isolation prefix uses sentinel tokens 103/104. **Voice Design needs no new field**: upstream convention is a "(description)" prefix on `input`. Cloning ignores `stream: true` (returns full WAV). Continuation + combined prompt modes exist at the model layer (`ClonePrompt`) but only reference-isolation is wired to HTTP so far.
4. ~~**Multi-language (30)**~~ — model-side; no `lang` field needed (upstream auto-detects from text; the multichar-Chinese tokenizer wrapper `VoxCpm2Tokenizer` splits pure-CJK multi-char vocab entries per char, mirroring upstream `mask_multichar_chinese_tokens`).
5. ~~**Streaming override — pipeline landed, HTTP wiring blocked on fidelity**~~ — **wired and verified (2026-10-25)**. The old blocker was an artifact of the unit test's randomly-initialized toy weights: the per-chunk boundary taps get amplified through the upsampling stages, so that test could not assert fidelity. On the shipped `audiovae.pth` the streamed decode reproduces the full decode essentially bit-for-bit (measured with `examples/voxcpm2_stream_smoke.rs`): **stage A** (real-encoder latent) max_abs_diff 6.3e-6 / 9.4e-6, pearson r = 0.999999, identical sample count; **stage B** (2B-LM-generated latent) max_abs_diff 7.6e-7, pearson r = 1.000000. The endpoint is `POST /v1/audio/speech/stream` (`src/server/handlers.rs::audio_speech_stream`); the trait method is `TtsRuntime::synthesize_stream_incremental` (`src/tts/mod.rs`), overridden by `VoxCpm2TtsRuntime` (`src/tts/voxcpm2.rs`). `response_format` picks the container: `wav` (default — 44-byte header with `0xFFFFFFFF` placeholder sizes, the standard streamed-WAV convention) or `pcm` (raw 16-bit LE mono). The legacy `/v1/audio/speech` `stream: true` path is **unchanged** (full synthesis, then 16 KiB chunked transfer) so existing hosts see byte-identical output.

**End-to-end HTTP numbers** (`examples/voxcpm2_stream_http_smoke.rs`, real checkpoint, 12-core desktop CPU): first byte after **51.6 s** on the streaming endpoint vs **651.0 s** on `/v1/audio/speech` — a **12.6×** first-byte speedup — and both responses carried **exactly 92 204 bytes** (8 streamed chunks over 430 s), an end-to-end confirmation that the streamed audio is the same audio. Absolute latency is CPU-bound: the 2B model generates ~111 s per latent patch on an ndarray CPU backend, so the streaming win is "hear the first syllable 12× sooner", not "realtime" — a CUDA backend is what turns that into actual realtime.

**Weights load directly — no conversion**: `src/tts/voxcpm_burn/weights.rs` reads `model.safetensors` (SafetensorsStore) / `audiovae.pth` (PytorchStore) via burn-store's snapshot API and adapts per tensor: bf16/fp32 → f32 (ndarray has no bf16 matmul), PyTorch `[out,in]` → burn 0.21 `[in,out]` Linear transpose (2-D `*.weight` not containing `embed`), norm `*.weight` → `*.inner.gamma` rewrite, and `apply(..., skip_enum_variants=true)` to bridge PyTorch's flat `decoder.model.N.…` paths to burn's enum-wrapped module tree. Required model dir: `config.json` + `tokenizer.json` + `model.safetensors` (4.58 GB bf16) + `audiovae.pth` (377 MB fp32) — exactly the upstream download. **Budget ~10 GB RAM** (2.29B params as f32). The registry dispatches `model_id == "voxcpm2"` → `VoxCpm2TtsRuntime` under the shared `TtsImpl::Burn`; `NEURON_TTS_RUNTIME=voxcpm2` registers the catalog id.

**Real-checkpoint load fixes (2026-10-25)** — the "loads upstream checkpoints directly" claim was never exercised against the real files until the streaming smoke pulled `openbmb/VoxCPM2` from ModelScope. Three loader bugs and one model bug surfaced; all are fixed:

1. **`.pth` wrapper** — upstream ships `audiovae.pth` as a Lightning-style `{metadata: {...}, state_dict: {...}}`, not a flat state dict. The loader now tries `with_top_level_key("state_dict")` first and falls back to the flat read (burn-store errors with `KeyNotFound` rather than falling back itself).
2. **VAE module tree** — upstream nests the decoder under `decoder.model.N` and the sample-rate conditioning under `decoder.sr_cond_model.N`; neuron's burn tree keeps them as siblings (`decoder` / `sr_cond_model`). `remap_vae_path` rewrites the prefixes. The LM checkpoint (`model.safetensors`) has no `decoder.*` keys at all, so the rewrite is a no-op there (verified: 577 tensors applied, 0 missing, 0 unused).
3. **Contiguous index remapping** — burn-store's `PytorchStore` defaults to `map_indices_contiguous(true)`, which compacts the gaps in upstream's VAE lists and shifts every sample-rate-conditioning tensor onto the wrong decoder stage. The loader now calls `.map_indices_contiguous(false)`.
4. **RoPE head dim** (`src/tts/voxcpm_burn/minicpm4.rs`) — `MiniCPMConfig::init` built the RoPE cache from `hidden_size / num_attention_heads` while the attention projections use `kv_channels` as the head dim. For the VoxCPM2 encoder/DiT stacks (hidden 1024 / 16 heads = 64 vs `kv_channels` = 128) the `inv_freq` length (32) then mismatched the `short_factor`/`long_factor` length (64) and the cache build panicked with a broadcast error. The rope config now receives `kv_channels`.

**TTS default shortcut** — `TtsRuntimeRegistry::default_runtime` used `Handle::block_on` to load the first registered model, which panics with "Cannot start a runtime from within a runtime" inside `ServerState::new` (i.e. in every host that embeds neuron in a tokio runtime). The registry now exposes `lazy_default_runtime()`, handing out a proxy that resolves the model on the first async call — the same lazy-load intent, no startup panic.

**GPU backend (burn CUDA / CubeCL)** — the VoxCPM2 runtime is backend-generic: `LoadedVoxCpm2` is an enum with one arm per burn backend, and the inference bodies live in generic helpers (`synthesize_generic`, `stream_generic`). Build with `--features voxcpm-cuda` (adds `burn/cuda`) and set `NEURON_DEVICE=nvidia` (alias `cuda`) to run the 2B model on the GPU. **The default stays on the CPU** (`NEURON_DEVICE=auto` → CPU): measured on an RTX 3090 against a 12-core desktop CPU, the first audio byte of the same utterance arrived after **708 s on the GPU versus 112 s on the CPU**. VoxCPM2's autoregressive decode advances one latent patch (4 frames) per step, so the work is latency-bound rather than throughput-bound and the GPU's per-op launch overhead dominates. The GPU path also hit `CUDA_ERROR_ILLEGAL_ADDRESS` in a CubeCL kernel on the full 2B model (the tiny model runs clean), so it is opt-in, not a default.

The GPU path runs the model in **f16** (`burn::backend::cuda::Cuda<f16, i32>`): the f32 weights need ~9.2 GB of VRAM, which does not fit next to a desktop compositor's allocation on a 24 GB card, while f16 needs ~4.6 GB and roughly doubles the matmul throughput. The upstream checkpoint ships bf16, so f16 is not a precision regression for the weights.

Notes for the CUDA path:

- **No build-time CUDA toolkit** — `cubecl-cuda` uses cudarc with `driver` + `nvrtc` + `fallback-dynamic-loading`, so the driver is enough to build. At runtime the CUDA toolkit's `bin` directory must be on `PATH` so NVRTC can be loaded (same rule as the candle CUDA path).
- **The device's float dtype is set once, before anything touches the device** — burn's `set_default_dtypes` only accepts the first call per device (see `configure_cuda_device`).
- **f16 exposed dtype assumptions the f32 path never had.** Five fixes were needed, all of them latent bugs that the f32 CPU path hid:
  1. A reduction may accumulate in a wider dtype than the weights (the CubeCL backend sums f16 in f32), so the weight normalization in `WNCausalConv1d` / `WNCausalTransposeConv1d` casts the norm back to the weight dtype — otherwise the product is rejected as a dtype mismatch.
  2. Integer scalars mixed with float tensors (`self.scale as u32` in the FSQ layer, the RoPE position scale) are int/float ops; they must be float scalars.
  3. `Tensor::from_floats` always produces f32 data — the RoPE cache (`inv_freq`, the LongRoPE factors) has to be cast to the device's float dtype or the rotary multiply mismatches.
  4. `apply_rotary_pos_emb` forced the queries to f32 while the cache stayed f16; the rotary math now runs in the tensors' own dtype (identical behaviour on the f32 path).
  5. The Int dtype is backend-dependent (i64 on ndarray, i32 on CUDA) and burn's data reader does **not** convert, so the stop head's `argmax` result is cast to i64 before it is read back.
- **One CUDA session per process** — the CubeCL runtime does not survive a second session on the same device in one process, so the GPU test lives in a single test (`voxcpm2_model::cuda_f16_tests`).
- The `cuda` feature (candle's) and `voxcpm-cuda` (burn's) are independent: combine them as `--features cuda,voxcpm-cuda` to put both the LLM and the TTS on the GPU.

**Test strategy (no 4.58 GB weights in CI)**: `weights.rs` builds a PyTorch-style fixture from a random-init burn module (invert each adaptation, serialize via the `safetensors` dev-dep) and asserts `load_checkpoint_into` restores every tensor bit-exact; `voxcpm2_model.rs` runs **end-to-end tiny generate** (structural config, ~30 s of ndarray CPU) through zero-shot and reference-prompt paths down to the V2 VAE decode.

### Llama.cpp (loadable, 2026-10-26)

`NEURON_LLM_RUNTIME=llamacpp` registers a [ggerganov/llama.cpp](https://github.com/ggerganov/llama.cpp) backend via the safe Rust binding [`llama-cpp-2`](https://github.com/utilityai/llama-cpp-rs) (pinned by git rev `70cd1fd5` in `Cargo.toml`; MIT/Apache-2.0). One GGUF file is the whole story — 40+ model families load directly (Qwen 2/3, Llama 2/3, Mistral, DeepSeek, GLM, Phi 4, Gemma 2/3, Yi, Mixtral, DBRX, Command-R, ...) with no safetensors→GGUF conversion. Auto-applies the GGUF's embedded chat template when present (so Qwen2.5-Instruct gets `<|im_start|>` framing, Llama-3-Instruct gets `<|start_header_id|>`, Mistral-Instruct gets `[INST]`, etc.); falls back to ChatML for the pre-2024 GGUFs that omitted `tokenizer.chat_template` metadata.

**Build prereq** (gated behind the `llamacpp` Cargo feature — default builds are unaffected):

| Tool | Windows | Linux | macOS |
|---|---|---|---|
| `cmake` | Visual Studio 2022 Build Tools + cmake on PATH | `apt install cmake` / `dnf install cmake` | `brew install cmake` |
| C++ compiler | MSVC `cl.exe` (from VS Build Tools) | `gcc` / `clang` | Xcode CLT |
| `libclang` | `winget install LLVM` (for bindgen) | `apt install libclang-dev` | Xcode CLT (ships `libclang.dylib`) |

`cargo build --features llamacpp` on a host missing any of these fails inside `llama-cpp-sys-2`'s build script with a clear "cmake not found" / "no C++ compiler" / "couldn't find libclang" error pointing at the missing tool. **Default `cargo build` is unaffected** — the dep is `optional = true` and the entire `src/llm/llamacpp_runtime.rs` module is `#[cfg(feature = "llamacpp")]`-gated.

**Activation**:

```bash
# 1. Build (one-time, needs the toolchain above):
cargo build --release --features llamacpp

# 2. Pre-stage a GGUF (the runtime does NOT download weights):
mkdir -p ~/.neuron/models/llamacpp/qwen2.5-7b-instruct
# download Qwen2.5-7B-Instruct-Q4_K_M.gguf into that directory as model.gguf

# 3. Run with the env-var:
NEURON_LLM_RUNTIME=llamacpp \
  NEURON_LLM_DEFAULT_MODEL=qwen2.5-7b-instruct \
  NEURON_MODEL_DIRS=~/.neuron/models \
  ./target/release/your-host-binary
```

**Model id resolution** (in `LlamaCppLlmRuntime::resolve_gguf_path`):

1. Absolute path that exists on disk → use it.
2. Relative path that exists on disk → use it (canonicalized).
3. Bare id → search `$NEURON_MODEL_DIRS/llamacpp/<id>/model.gguf`, then `$NEURON_MODEL_DIRS/candle/<id>/model.gguf` (legacy conv for the candle-era path layout). The first hit wins.

**Sampling**: greedy by default; non-greedy requests (`temperature > 0`) get a chain of `penalties → top-K → top-P → temperature → dist` mirroring `examples/simple.cpp` in upstream llama.cpp. The same request with the same `stop` list always lands on the same seed (deterministic per request shape).

**GPU offload**:

| `DeviceSelection` | `n_gpu_layers` |
|---|---|
| `Auto` | 0 (CPU; matches candle's `Auto` default) |
| `Cpu` | 0 |
| `Cuda` / `Apple` / `Vulkan` | `u32::MAX` (full offload) |
| any | overridden by `NEURON_LLAMA_CPP_GPU_LAYERS=<n>` for partial offload |

**Context size**: `NEURON_LLAMA_CPP_N_CTX` (default `2048`). Each `chat()` / `chat_stream()` call creates a fresh `LlamaContext` (the llama-cpp-2 design is one context per stream of inference; the model + backend are shared via `Arc`); KV-cache memory per in-flight request = `n_ctx × n_layers × 2 × head_dim × sizeof(half)`. For a 7B f16 model at 2048 ctx that's ~1 GiB — drop the count on small-VRAM hosts.

**Wired endpoints**: `/v1/chat/completions` (chat + stream), `/v1/messages` via `adapter_dispatch` (Anthropic compat), `/v1/models` (one `ModelInfo` per registered id, `owned_by = "llamacpp"`). `/v1/embeddings`, `/v1/rerank`, vision endpoints are not served by this backend (use the candle / sherpa / vision runtimes for those).

**Catalog registration**: each supported model (`SupportedModel`, `src/models/supported.rs`) can ship an extra download address via `sources()` (surfaced through the `CatalogEntry.sources` vector); the catalog itself doesn't add LlamaCpp entries by default — `NEURON_LLM_RUNTIME=llamacpp + NEURON_LLM_DEFAULT_MODEL=<id>` is the documented registration path (mirrors how `mistralrs` is wired).

**Not yet wired**: tool use (capabilities() reports `supports_tools = false`; ChatML fallback coerces unknown roles to user), prompt caching (capabilities() reports `supports_prompt_caching = false`; every chat call pays prompt prefill), extended thinking, audio input. Adding these is the obvious follow-up — the llama.cpp side has the `mtmd` audio path and the `llguidance` grammar (tool / JSON) feature available behind optional `llama-cpp-2` features. **Multimodal image input is wired** — see "MiniCPM-V 4.7 via llamacpp mtmd (loadable, 2026-10-26)" below.

### MiniCPM-V 4.7 via llamacpp mtmd (loadable, 2026-10-26)

The llama.cpp backend now serves multimodal image input through llama-cpp-2's `mtmd` feature — `NEURON_LLAMA_CPP_MMPROJ` (or auto-discovery) loads a vision-projector GGUF, and `POST /v1/chat/completions` with OpenAI's `image_url` content blocks flows through `MtmdBitmap::from_buffer` → `MtmdContext::tokenize` → `MtmdInputChunks::eval_chunks` → the existing generation loop. `MiniCPM-V 4.7` (OpenBMB, 2026-10-12, 35B-A3B + 1B variants) is the first upstream model that works end-to-end through this path (llama.cpp's `PROJECTOR_TYPE_MINICPMV4_7` was merged before the model release).

**Build**: the `llamacpp` feature now always pulls `llama-cpp-2` with the `mtmd` feature flag enabled, so the same toolchain prereq as the base llama.cpp backend (cmake + C++ compiler + libclang on PATH) gets you multimodal too — no extra flag to remember.

**Activation**:

```bash
# 1. Build (one-time):
cargo build --release --features llamacpp

# 2. Stage the GGUF + mmproj side by side:
mkdir -p ~/.neuron/models/llamacpp/minicpm-v-4.7-1b
#   text GGUF     -> ~/.neuron/models/llamacpp/minicpm-v-4.7-1b/model.gguf
#   mmproj GGUF   -> ~/.neuron/models/llamacpp/minicpm-v-4.7-1b/mmproj-MiniCPM-V-4.7-f16.gguf

# 3. Run (server detects the mmproj at load; capabilities() reports ImageInput):
NEURON_LLM_RUNTIME=llamacpp \
  NEURON_LLM_DEFAULT_MODEL=minicpm-v-4.7-1b \
  NEURON_MODEL_DIRS=~/.neuron/models \
  ./target/release/your-host-binary

# 4. Send a multimodal request (OpenAI shape):
#   POST /v1/chat/completions
#   {
#     "model": "minicpm-v-4.7-1b",
#     "messages": [{
#       "role": "user",
#       "content": [
#         {"type": "text", "text": "What's in this image?"},
#         {"type": "image_url", "image_url": {"url": "data:image/png;base64,iVBOR..."}}
#       ]
#     }]
#   }
```

**mmproj auto-discovery** (in `LlamaCppLlmRuntime::load`): in priority order,

1. `$NEURON_LLAMA_CPP_MMPROJ` (absolute or relative; relative resolved against CWD, not the text-GGUF dir).
2. `<text-gguf-dir>/mmproj-*.gguf` (HF llama.cpp convention — most converted VLM GGUFs ship under this prefix).
3. `<text-gguf-dir>/model.mmproj.gguf` (alternative).
4. `<text-gguf-dir>/mmproj.gguf` (bare convention).

If none of these resolve, the runtime loads as a text-only LLM (capabilities() reports `ImageInput = false`) and `chat_with_media` returns a clear "no mmproj found" error. A second `model.gguf` (text + a quantized variant) is not mistaken for an mmproj — the `mmproj-` prefix is the marker.

**Trait shape** (load-bearing extension; ⚠️ **待补**：那份 spec `docs/superpowers/specs/2026-10-15-minicpm-v-47-via-llamacpp-mtmd.md` **在任何分支都不存在** —— `docs/superpowers/` 整体被 `.gitignore` 排除，库里只有四份已跟踪的 spec ⇒ ⇒ 这条引用当前悬空；spec 补进来之前，以本节与 `src/llm/llamacpp_runtime.rs` 为准):

```rust
// src/llm/mod.rs — default impl returns not_implemented; only
// LlamaCppLlmRuntime overrides.
async fn chat_with_media(
    &self,
    req: ChatRequest,
    media: Vec<MediaAttachment>,
) -> ChatResult<ChatResponse>;

// src/engine/mod.rs — same default-fallback pattern.
async fn execute_with_media(
    &self,
    req: CanonicalLlmRequest,
    media: Vec<MediaAttachment>,
) -> ChatResult<CanonicalLlmResponse>;
```

**Wire format on the request side** (the adapter already has this for Anthropic compat; the multimodal path reuses the same `ContentBlock::Image(ImageBlock)` shape):

```jsonc
{
  "role": "user",
  "content": [
    {"type": "text",      "text": "..."},
    {"type": "image_url", "image_url": {"url": "data:image/png;base64,...", "detail": "high"}}
  ]
}
```

`dispatch.rs::extract_media` walks every user message, base64-decodes `ImageSource::Base64` to bytes, and routes through `execute_with_media` / `execute_with_media_stream`. v1 supports `ImageSource::Base64` only; `ImageSource::Url` and `ImageSource::FileId` are rejected at the translator with a clear "set `NEURON_MEDIA_FETCH_HOST_ALLOWLIST` for http(s) fetch" or "pre-resolve to Base64" error rather than silently dropping the image.

**Not yet wired (v1 multimodal scope)**:

- `ImageSource::Url` (http(s) fetch) — needs an http client + Mimosa-style host allowlist. The env-var knob is named (`NEURON_MEDIA_FETCH_HOST_ALLOWLIST`) but the fetch path is not implemented in this commit; pre-decode to a `data:` URI in the caller.
- `ImageSource::FileId` — host-private file abstraction; pre-resolve in the adapter.
- Audio input (`MtmdBitmap::from_audio_data` is plumbed through mtmd; capabilities() reports `AudioInput = false` so the adapter short-circuits).
- KV-cache prefix reuse across `eval_chunks` — every multimodal call pays full prefill; no `supports_prompt_caching` flag flip yet.
- Tool calls — `llama-cpp-2`'s `llguidance` feature is the path; not enabled.

**Multi-image / multi-turn**: OpenAI allows multiple `image_url` blocks per user message; `extract_media` preserves order and the mtmd marker substitution places one `<__media__>` per image in the text stream. KV cache is fresh per request (no prefix reuse), so multi-turn conversations still pay the full image+text prefill on every chat call.

## Architectural rules (DO NOT BREAK)

1. **Wire format is OpenAI byte-for-byte compatible** for `/v1/chat/completions`, `/v1/audio/speech`, `/v1/audio/transcriptions`, `/v1/rerank`, `/v1/embeddings`, AND Anthropic Messages v1 compatible for `/v1/messages`. Any client that works with OpenAI / vLLM / ollama / llama.cpp server / Anthropic SDK should work with neuron unchanged.

2. **All model types share the same trait shape**: `load`, `infer`, `list_models`, `name`. See the "Adding a new model type" checklist in existing specs and the trait shapes under src/.

3. **`run_embedded()` returns a `NeuronHandle` that owns the server lifetime**. Hosts MUST call `request_shutdown()` + `join().await` for graceful drain. Dropping the handle without shutdown leaks the bind port.

4. **Feature flags are the only way to gate ML framework pulls**:
   - `candle` (default) — pulls `candle-core` (imported as crate `candle` since upstream 0.11), `candle-nn`, `candle-transformers`, `tokenizers` (all from git rev `aebc405`, version 0.11.0 — see the "candle upgrade" note below)
   - `voxcpm` — pulls `burn`, `burn-store`
   - `litert` — pulls `litert-lm`
   - `mistralrs` — pulls `mistralrs` (mistral.rs v0.8.22, MIT); implicitly activates `candle`. mistral.rs pins `regex-automata ^0.4.13` while candle 0.11's `fancy-regex` needs `^0.4.16` — a fresh `Cargo.lock` (delete and regenerate) resolves both at 0.4.18; a lockfile pinned to 0.4.14 fails resolution.

5. **No echo stubs — real engines required (since 2026-06-30)**. Prior versions shipped `EchoLlmRuntime` / `EchoTtsRuntime` / `EchoAsrRuntime` / `EchoRerankRuntime` / `EchoEmbeddingRuntime` as always-available stubs for integration testing and wire-format validation. Those have been removed. Each `*RuntimeRegistry` now exposes `default_runtime()` which returns an `Unavailable*Runtime` error stub — every inference call against an unregistered or unloadable model returns `NeuronError::not_initialized(...)` so the HTTP layer can surface a clear 4xx response. To exercise the full HTTP stack end-to-end, integration tests must select a real engine via env vars (`NEURON_*_RUNTIME=candle|burn|mxbai|jina|cohere|litert|mistralrs`) and provide model weights.

6. **Models live under `$NEURON_MODEL_DIRS` (default `~/.neuron/models/`)** in `{engine}/{id}/` subdirectories. `NEURON_MODEL_DIRS` is a colon-separated list of roots; the first root containing a given model wins on collision. The legacy single-root `NEURON_MODEL_DIR` is still honored for backward compatibility. Each engine knows how to find its own files inside the subtree.

7. **The HTTP endpoints are stable**. Adding a new endpoint means adding a route + handler + (for OpenAI/Anthropic-compat ones) preserving the byte-for-byte shape. `/v1/chat/completions` and `/v1/messages` are routed through the `ApiAdapter` (`adapter_dispatch`) system; all other endpoints still go through their dedicated handlers. Future work will move the remaining OpenAI endpoints through `adapter_dispatch` too.

   Current routes (in `src/server/mod.rs`):
   - `GET /health`, `GET /v1/info` — liveness
   - `GET /v1/models?engine=&source=` — model catalog (with filters)
   - `GET /v1/catalog/sources` — list registered download sources (id, name, endpoint)
   - `POST /v1/models/pull` — start a download; `GET` lists active/completed jobs
   - `GET /v1/models/pull/{job_id}`, `DELETE /v1/models/pull/{job_id}` — query / cancel
   - `GET /v1/models/{engine}/{id}`, `DELETE /v1/models/{engine}/{id}` — local model file introspection / deletion
   - `POST /v1/chat/completions`, `POST /v1/audio/speech`, `POST /v1/audio/transcriptions`, `POST /v1/rerank`, `POST /v1/embeddings` — OpenAI-compat inference
   - `POST /v1/audio/speech/stream` — model-level streaming TTS (VoxCPM2): audio bytes arrive as the model produces them, not after the whole utterance
   - `POST /v1/vision/detect`, `/classify`, `/segment`, `/pose` — Vision tasks
   - `POST /v1/vision/lora/register`, `GET /v1/vision/lora/list` — LoRA management
   - `POST /v1/ocr/recognize` — PP-OCR text detection + recognition (lines + boxes + reading order)
   - `POST /v1/decisions` — Laya discriminative decision scoring (options + act/escalate)
   - `POST /v1/forecast` — Chronos2 zero-shot time-series forecast
   - `POST /v1/vision/gate/score` — Mage-VL StreamMind gate score
   - `POST /v1/images/generations` — MOSS-Image text-to-image (OpenAI Images shape, `b64_json`; neuron extensions: `negative_prompt`, `steps`, `guidance_scale`, `seed`)
   - `GET /v1/scheduler/status` — model scheduler snapshot (residents, queue, budget, correction stats)
   - `DELETE /v1/scheduler/models/{id}` — administratively evict a resident model (409 while in use)
   - `POST /v1/messages` — Anthropic Messages v1 (via `adapter_dispatch`)

8. **Each capability uses a `*RuntimeRegistry`** (e.g. `LlmRuntimeRegistry`) that holds registered model entries, a loaded-instance cache, and a `ResourceTracker`. Handlers route via `runtime_for(model_id)` which lazy-loads on first request. `ServerState` keeps both the registry (primary) and shortcut fields (backward compat). **A registry clone must share its state**: `ServerState` clones each registry twice (once for the handler's `Arc`, once for the registration lock), so `registered` and the `ResourceTracker` live behind `Arc<Mutex<_>>` — a plain `Vec`/`Mutex<ResourceTracker>` is copied by the clone and a runtime-registered model would never reach the handler (the `registered` list fixed 2026-10-31 for the nine registries that existed then, `chronos2` born shared; the `ResourceTracker` completed 2026-11-19 — `imagegen` was the last one whose `Clone` rebuilt a fresh tracker; pinned by `src/imagegen/registry_sharing_test.rs`).

9. **TTS trait has a default `synthesize_stream` impl** that yields 16 KiB chunks of the synthesized audio. Runtimes only need to override it if they can stream from the model itself. The `/v1/audio/speech` handler respects the request's `stream: bool` field; `false` (default) returns the full audio as a single response body, `true` returns axum `Body::from_stream` with chunked transfer encoding. **Model-level streaming is a separate trait method** — `TtsRuntime::synthesize_stream_incremental(text, TtsStreamOptions)` — because it needs a container choice (`TtsStreamFormat::Wav` | `Pcm`) and an optional voice-clone reference; the default impl falls back to the full-synthesis path so runtimes without model-level streaming keep working. It is served by `POST /v1/audio/speech/stream`.

10. **ASR audio decoding is feature-gated** behind `asr-audio` (opt-in). Without it, only the manual WAV decoder is compiled in. The `detect_format` function in `src/asr/audio.rs` sniffs magic bytes; `decode_to_pcm16k_mono` is the single entry point for all formats.

11. **Rerank enum variant `RerankImpl::Candle` is a deprecated alias** for `RerankImpl::Bge`. Parsing the string `"candle"` is still accepted (with a `tracing::warn!`) for one release cycle, then should be removed.

### candle upgraded to upstream main (2026-09-27)

neuron now pins `huggingface/candle.git#aebc405` (0.11.0, upstream main of
2026-09-25), up from `a9667ca` (0.10.2, Jan 2026). This brings new model
families, the cuTILE + fused-MoE kernel integration, paged flash-attn
kernels, and the CUDA launch-parameter cache. Performance on neuron's
single-stream decode is unchanged within noise (A/B below) — the upgrade
is for features, not speed. Four adaptation points, each load-bearing:

1. **Upstream `layer_norm` regression worked around in
   `src/candle_compat.rs`.** `candle-nn@b96522e` (Sep 2) probes
   `bias`/`beta` via `contains_tensor` *before* checking
   `config.affine`, so every bias-free norm (RmsNorm — llama/qwen/gemma/
   chatglm checkpoints) fails with "Failed to find weight tensor".
   Upstream CI misses this because unit tests use `VarMap`/zeros. The
   `NormBiasShim<B: SimpleBackend>` here reports a synthetic bias for
   `…norm.bias` / `…norm.beta` paths only; affine norms with a real
   checkpoint bias are unaffected, and `affine = false` never loads the
   probe result. ALL `VarBuilder::from_mmaped_safetensors` and
   `from_tensors` call sites go through `candle_compat::{from_mmaped_safetensors,
   from_tensors}` — remove the shim once upstream gates the probe on
   `affine`.
2. **Crate rename.** From 0.11, `candle-core` is re-exported as the crate
   name `candle` (`package = "candle-core"` in Cargo.toml), so sources
   use `use candle::…`; `candle-nn` keeps its name. Feature flags become
   `candle/cuda`, `candle/metal`.
3. **Strict `Tensor::repeat` semantics.** candle ≥ 0.11 follows PyTorch:
   a `0` repeat narrows the dim to zero (old candle treated it as a
   no-op). `src/mage_vl/gate.rs` used `repeat((0, rep, 1, 1))` for GQA
   head expansion — fixed to `repeat((1, rep, 1, 1))`, correct on both
   versions.
4. **CUDA-on-Windows build & runtime.** `candle-kernels/build.rs` (in the
   cargo git checkout, not this repo) needs `-Xcompiler /Zc:preprocessor`
   for the CUDA 13 CCCL preprocessor hard-error under MSVC; cargo does
   NOT re-run a build script when you edit files inside a git checkout —
   `rm -rf target/release/build/candle-kernels-*` after patching. At
   runtime, `Device::new_cuda` fails (and before 2026-09-27 *silently*
   fell back to CPU) unless cudarc's DLLs resolve — launching the host
   with the CUDA toolkit `bin` directory on `PATH` is the reliable fix.
   The `Auto` device fallback now logs the CUDA init failure instead of
   swallowing it.

**A/B benchmark** (same machine, greedy 12-token decode, llama.cpp CUDA as
the machine-mood control row, p50 of 3):

| row | a9667ca (0.10.2) | aebc405 (0.11.0) |
|---|---|---|
| neuron-candle-cuda (bf16) | 30.6 / 38.0 tok/s | 26.5 / 26.0 tok/s |
| neuron-candle-cpu (f16) | 2.15 / 2.12 tok/s | 2.58 / 1.63 tok/s |
| llama-cuda q8_0 (control) | 142.9 / 141.5 | 131-135 (separate run) |

Within run-to-run noise on both devices — the perf commits in the range
target batch serving and quantized paths, not single-stream f16/bf16
GEMM-bound decode. `neuron-mistralrs-cpu` (Q4_K ISQ) re-tested under
the upgrade hits **~6.7 tok/s** steady-state, matching the pre-upgrade
~7 tok/s — all three neuron backends (candle CPU/GPU + mistralrs CPU)
work end-to-end on 0.11.

## Model scheduler invariants (2026-09-29)

`src/scheduler/` + the `adapter_dispatch` integration. Full design in
`docs/superpowers/specs/2026-09-29-model-scheduler.md`; load-bearing
points if you touch it:

1. **Grant channels flush after the state lock drops.** A failed
   oneshot send drops a `ModelLease`, whose `Drop` calls `release`
   which re-locks — sending under the lock self-deadlocks. Same
   reason `run_evictions`/`do_unload` execute outside the lock with
   two-phase `evicting` marking (`mark_for_eviction` → unload →
   remove under lock → re-scan).
2. **`LlmRuntimeRegistry::unload` is synchronous by design.** The
   loaded cache uses a std mutex that is never held across `await`
   (the load runs outside it and re-checks on insert). Do not revert
   to `tokio::sync::Mutex` — the scheduler evicts from lease-drop
   contexts where blocking on a tokio mutex is not allowed.
3. **The lease must outlive execution, not the handler.** Streaming
   responses wrap the wire stream in `HoldingStream` so the model
   stays resident until the SSE body drops (completion *or* client
   disconnect). Dropping the lease early lets a swap unload weights
   under a live stream.
4. **Engine-resolution failures must call `mark_load_failed`.** The
   scheduler reserves the model's estimate at admission, before the
   lazy weights load; without the hook a failed load would pin a
   phantom reservation until the idle reaper.
5. **RSS observation is `cpu`-only** (`SchedulerConfig::observes_rss`):
   GPU-resident weights are invisible to process RSS, so `cuda` /
   `metal` platforms keep the shipped reference estimates.
6. `NEURON_SCHEDULER_ENABLED=false` must keep the legacy path
   byte-identical (no queue, no unload, silent default-model
   fallback) — hosts rely on it as an escape hatch.

## Conformance tests

```bash
cargo test --lib                                  # 788 unit tests (src/**/mod.rs) — 0 failures (2026-11-02, after the EmbeddingGemma 2 capability landed: +24 gemma2 suites on the 2026-10-31 baseline of 764)
cargo test --lib verify_egemma2_weight_paths -- --ignored  # EmbeddingGemma 2: diff the vendored tower's requested tensor paths + shapes against the real checkpoint header (needs network; ~3 s)
cargo test --lib egemma2_parity -- --ignored --nocapture   # EmbeddingGemma 2: element-wise parity against the upstream transformers fp32 forward on the real weights (needs the checkpoint + testdata fixture; prints the measured relative error)
cargo test --lib real_weights_embed -- --ignored --nocapture  # EmbeddingGemma 2: end-to-end semantic sanity + MRL dimensions + padding invariance (needs the checkpoint)
cargo test --lib --features voxcpm                # 734 unit tests — 0 failures (VoxCPM2 adds the weights/model/runtime/clone-audio/streaming suites; two pre-existing V1 audiovae roundtrip tests are slow, ~5 min, on ndarray)
cargo test --lib --features voxcpm-cuda           # 735 unit tests — 0 failures (adds the f16 GPU stack test; needs an NVIDIA GPU + the CUDA toolkit's bin on PATH)
cargo test --lib --features tract                 # 761 unit tests — 0 failures (tract adds the decision + vision-ONNX + sensevoice paths + the full PP-OCR pipeline suites: DB++ postprocess, CTC decode, preprocess, paddle runtime)
cargo test --lib --features ort                   # 741 unit tests — 0 failures (the PP-OCR pipeline suites on the ort executor + the layout suites; needs ORT_DYLIB_PATH only for the runtime, not the tests)
cargo test --lib --features tract,sherpa          # 695 unit tests — 0 failures (sherpa adds SherpaAsrRuntime + from_dir + the wav/onnx_meta/fbank/sensevoice coverage)
cargo build --bench asr_speed --features tract,sherpa  # in-process tract-vs-sherpa benchmark compiles
cargo bench  --bench asr_speed --features tract,sherpa  # writes target/asr-speed-compare.md
cargo build --bench llamacpp_speed --features llamacpp  # in-process llama.cpp backend benchmark compiles (needs cmake + C++ toolchain + libclang on PATH)
cargo bench  --bench llamacpp_speed --features llamacpp  # writes target/llamacpp-speed.md (set NEURON_LLAMACPP_MODEL_PATH=/path/to/model.gguf)
cargo build --bench model_matrix --features "candle,tract,sherpa,voxcpm"  # per-cap × per-engine matrix harness compiles
cargo bench  --bench model_matrix --features "candle,tract,sherpa,voxcpm"  # writes target/model-matrix.md (requires neuron_server on :18083)
cargo run --release --example scheduler_smoke --features candle  # optional real-weights scheduler verification: coexistence + drain-then-swap + admin evict + RSS observation (needs 2 downloaded LLM models)
cargo test --lib verify_weight_paths_against_upstream -- --ignored  # MOSS-Image: diff the port's requested tensor paths against the upstream checkpoint index (needs network; ~10 s)
cargo test --lib verify_weight_shapes_against_upstream -- --ignored  # MOSS-Image: same, for the tensor shapes (needs network; ~40 s)
cargo test --lib moss_image::parity -- --nocapture  # MOSS-Image: element-wise parity against the upstream PyTorch implementation (GDN kernel + DiT) — prints the measured relative error
cargo run --release --example voxcpm2_stream_smoke --features voxcpm  # real-weights streaming-vs-full decode comparison (needs the openbmb/VoxCPM2 download; --with-lm adds the 2B LM stage)
cargo run --release --example voxcpm2_stream_http_smoke --features voxcpm  # end-to-end HTTP check of POST /v1/audio/speech/stream: first-byte latency vs the legacy endpoint
cargo build --lib                                 # library-only build (no standalone binary)
cargo bench --no-run --bench perf                 # 14 Criterion benchmarks compile
cargo bench --bench perf -- --quick               # fast CI smoke
cargo bench --no-run --bench llm_speed            # cross-framework HTTP harness compiles (see below)
```

The **cross-framework LLM speed harness** (`benches/llm_speed.rs`, `harness = false`) needs live servers, so it is not part of CI — only its compilation is. To actually run it: `./scripts/run-llm-speed-compare.sh` starts whatever servers are installed (neuron via `examples/neuron_server`, llama.cpp, ollama, vLLM) and skips the rest; the report lands in `target/llm-speed-compare.md`. `benches/compare.rs` by contrast is a microbenchmark scaffold whose non-neuron backends are noop stubs — it does not measure real cross-framework latency.

Run all three before submitting a PR. **All must pass**.

> **Note**: The `tests/integration.rs` end-to-end suite referenced in earlier versions of this doc was retired — the integration scenarios it used to cover (HTTP round-trip with a real model) now live under `examples/real_model_smoke.rs` and require model weights on disk plus `NEURON_*_RUNTIME` env vars. They are not part of CI.

## ServerState fields

| Field | Type | Purpose |
|---|---|---|
| `llm_registry` | `Arc<LlmRuntimeRegistry>` | Primary LLM model registry |
| `tts_registry` | `Arc<TtsRuntimeRegistry>` | Primary TTS model registry |
| `asr_registry` | `Arc<AsrRuntimeRegistry>` | Primary ASR model registry |
| `rerank_registry` | `Arc<RerankRuntimeRegistry>` | Primary Rerank model registry |
| `embedding_registry` | `Arc<EmbeddingRuntimeRegistry>` | Primary Embedding model registry |
| `vision_registry` | `Arc<VisionRuntimeRegistry>` | Primary Vision model registry |
| `ocr_registry` | `Arc<OcrRuntimeRegistry>` | Primary OCR (PP-OCR) model registry |
| `decision_registry` | `Arc<DecisionRuntimeRegistry>` | Primary Decision (Laya) model registry |
| `imagegen_registry` | `Arc<ImageGenRuntimeRegistry>` | Primary image-generation (MOSS-Image) model registry |
| `chronos2_registry` | `Arc<Chronos2Registry>` | Chronos2 forecasting registry (backing `/v1/forecast`) |
| `vision_lora_registry` | `Arc<vision::LoraRegistry>` | Dynamically registered Vision LoRA adapters |
| `llm_scheduler` | `Arc<scheduler::ModelScheduler>` | Bounded-memory LLM scheduler (leases, queue, evictions) |
| `mage_vl_gate` | `Arc<mage_vl::http::GateRuntime>` | Mage-VL StreamMind event-gate runtime (`/v1/vision/gate/score`) |
| `engines` | `Arc<CapabilityRegistries>` | New (post-plugin-architecture): per-capability engine registry with `Arc<dyn AnyCapabilityEngine>` entries. Populated via `register_engine(...)` on `NeuronHandle`. Used by `adapter_dispatch` for `/v1/chat/completions` + `/v1/messages` and any future adapter-routed endpoint. |
| `adapters` | `Arc<AdapterRegistry>` | New (post-plugin-architecture): per-path `Arc<dyn ApiAdapter>` entries. Built-in adapters: `OpenAiChatAdapter` (`/v1/chat/completions`), `AnthropicMessagesAdapter` (`/v1/messages`). Hosts can register additional adapters via `register_adapter(...)`. |
| `llm` | `Arc<dyn LlmRuntime>` | Shortcut: first registered LLM (backward compat) |
| `tts` | `Arc<dyn TtsRuntime>` | Shortcut: first registered TTS (backward compat) |
| `asr` | `Arc<dyn AsrRuntime>` | Shortcut: first registered ASR (backward compat) |
| `rerank` | `Arc<dyn RerankRuntime>` | Shortcut: first registered Rerank (backward compat) |
| `embedding` | `Arc<dyn EmbeddingRuntime>` | Shortcut: first registered Embedding (backward compat) |
| `vision` | `Arc<dyn VisionRuntime>` | Shortcut: first registered Vision (backward compat) |
| `ocr` | `Arc<dyn OcrRuntime>` | Shortcut: first registered OCR (backward compat) |
| `decision` | `Arc<dyn DecisionRuntime>` | Shortcut: first registered Decision (backward compat) |
| `imagegen` | `Arc<dyn ImageGenRuntime>` | Shortcut: first registered image-generation model (backward compat) |
| `config` | `NeuronConfig` | Effective config |
| `puller` | `Arc<Puller>` | Download job manager |
| `catalog` | `Arc<Catalog>` | Model registry (supported + available models) |

Handlers use `registry.runtime_for(&model).await.unwrap_or_else(|_| state.shortcut.clone())`
to resolve a model string from an HTTP request. This means:
- If the model is registered → its runtime is returned (lazy-loaded on first access)
- If the model is NOT registered → falls back to the shortcut (first registered model)

## Integration

neuron is a library, so its "integration" is via the OpenAI-compatible HTTP surface it exposes when embedded. Concrete host patterns:

- **Tauri 2 desktop shell** (or any Rust desktop app): declare `neuron = { path = "../neuron" }` in `src-tauri/Cargo.toml`. Call `neuron::run_embedded(NeuronEmbedConfig { port: 8085, ... })` in the `setup()` hook. Expose a thin Tauri command (e.g. `neuron_health`) so the front-end can introspect the model state.
- **Server-side process** (any HTTP gateway or orchestrator agent): spawn the binary, point an HTTP client at `/v1/chat/completions` / `/v1/audio/speech` / etc. on the embedded port. No code coupling — just the OpenAI wire format.
- **Mobile** (Android / iOS): Rust hosts can `cargo-ndk` build neuron into a shared library and call `run_embedded()` from a Kotlin/Swift shim. Mobile platforms that prefer their own native inference (MNN / LiteRT) can run a thin Kotlin `OpenAIServer`-shaped wrapper instead — neuron is not required on-device.
- **Embedded hosts overriding the default port**: 8083 is the default; many hosts override to 8085 (or any free port) via `NeuronEmbedConfig.port`.

neuron has **no direct dependency** on any particular host — the integration contract is the OpenAI HTTP wire format, which is what makes the library drop-in portable.

## Configuration knobs (env vars)

| Env var | Default | Purpose |
|---|---|---|
| `NEURON_PORT` | 8083 | HTTP bind port (embedded hosts commonly override to 8085) |
| `NEURON_HOST` | `0.0.0.0` | HTTP bind host (read by `from_env_map()` since the 2026-06-26 follow-up; `embedded.rs::run_embedded` uses `config.host` for `TcpListener::bind`) |
| `NEURON_MODEL_DIRS` | `~/.neuron/models/` | Colon-separated list of roots scanned for downloaded model weights (use `NEURON_MODEL_DIR` for single legacy value) |
| `NEURON_DEFAULT_SOURCE` | `modelscope` | Default source id used by `POST /v1/models/pull` and `parse_reference` when the reference has no `<source>:` prefix |
| `NEURON_LLM_SOURCE` / `NEURON_TTS_SOURCE` / `NEURON_ASR_SOURCE` / `NEURON_RERANK_SOURCE` | (unset) | Per-engine source id override |
| `NEURON_MODEL_SOURCE_<ENGINE>_<ID>` | (unset) | Per-model source id override (underscores map to hyphens in the id) |
| `NEURON_SOURCE_<ID>_ENDPOINT` | (unset) | Base URL for the named source (e.g. `NEURON_SOURCE_HUGGINGFACE_ENDPOINT=https://hf-mirror.com`) |
| `NEURON_HUGGINGFACE_CLI` | (auto, on PATH) | Path to `huggingface-cli` binary for `HuggingFaceSource` (also used by `hf-mirror`) |
| `NEURON_MODELSCOPE_CLI` | (auto, on PATH) | Path to `modelscope-cli` binary for `ModelScopeSource` |
| `HF_TOKEN` | (unset) | Bearer token sent on every HuggingFace / hf-mirror HTTP download. Empty / unset is fine — `reqwest` simply omits the header. Used to un-gate private repos. |
| `MODELSCOPE_TOKEN` | (unset) | Bearer token sent on every ModelScope HTTP download. Same semantics as `HF_TOKEN`. |
| `NEURON_LLM_RUNTIME` | (unset) | `candle` \| `litert` \| `mistralrs` \| `llamacpp` — which LLM engine to load. `llamacpp` requires the `llamacpp` Cargo feature (`cmake` + C++ toolchain + `libclang` on PATH) and a local GGUF file at the resolved path; see the "Llama.cpp (loadable)" section. |
| `NEURON_LLM_DTYPE` | `f32` | `f32` \| `f16` \| `bf16` — storage dtype the candle runtime materialises weights (and the Llama KV cache) in. `f16`/`bf16` halve resident weight memory. candle's CPU backend has **no BF16 matmul** (loads but fails forward), so `f16` is the memory-lean choice on CPU; F32 for a 2B model is ~10 GB resident and pages on a 16 GB host. |
| `NEURON_USE_FLASH_ATTN` | (unset) | `1` / `true` opts into FlashAttention-2 in the candle runtime. Requires the `flash-attn` Cargo feature **and** a CUDA device to be useful |
| `NEURON_REMOTE_BASE_URL` | (unset) | Base URL of an OpenAI-compatible endpoint registered as a remote LLM engine — each id in `NEURON_REMOTE_MODELS` is proxied verbatim (tools included). Lets a host serve cloud-quality models without local weights |
| `NEURON_REMOTE_MODELS` | (unset) | Comma-separated model ids registered against `NEURON_REMOTE_BASE_URL`. The first id becomes the default engine |
| `NEURON_REMOTE_API_KEY` | (unset) | Bearer token sent to the remote endpoint |
| `NEURON_MISTRALRS_ISQ` | `q4_0` | `q4_0` \| `q8_0` \| `none` — in-situ quantization applied by mistral.rs at load time |
| `NEURON_LLAMA_CPP_N_CTX` | `2048` | Llama.cpp context length (tokens) for KV-cache sizing. Each `chat()` / `chat_stream()` call allocates a fresh context sized by this. Set lower on small-VRAM hosts (a 7B f16 model needs ~1 GiB at 2048). |
| `NEURON_LLAMA_CPP_GPU_LAYERS` | (auto from `DeviceSelection`) | Override GPU layer offload count for the llama.cpp backend. `0` = full CPU; `u32::MAX` = full GPU offload; integer in between = partial offload. Ignored unless `NEURON_LLM_RUNTIME=llamacpp`. |
| `NEURON_LLAMA_CPP_FORCE_CHATML` | (unset) | When `1` / `true` / `TRUE`, skip the GGUF's embedded chat template and render every request through the ChatML fallback (`<|im_start|>` framing). Useful for testing model behaviour under a known prompt format. |
| `NEURON_LLAMA_CPP_MMPROJ` | (unset) | Override path to a vision-projector GGUF (mmproj) for multimodal requests. Default auto-discovery searches `<text-gguf-dir>/mmproj-*.gguf` then `<dir>/model.mmproj.gguf` then `<dir>/mmproj.gguf`. When unset and no co-located mmproj is found, the runtime loads as text-only. |
| `NEURON_MEDIA_FETCH_HOST_ALLOWLIST` | (unset) | Comma-separated host allowlist for `ImageSource::Url` http(s) fetches in the multimodal path. **Not yet implemented in v1** — declared for future use; v1 only accepts `data:` URIs via `ImageSource::Base64`. |
| `NEURON_EMBEDDING_RUNTIME` | (unset) | `candle` (MiniLM BERT) \| `gemma2` (EmbeddingGemma 2) — which Embedding engine to load |
| `NEURON_EMBEDDING_MODEL_PATH` | (unset) | Path to the Embedding model directory (must contain `config.json` + `tokenizer.json` + `model.safetensors`; EmbeddingGemma 2 falls back to `<model root>/gemma2/embeddinggemma-2/`) |
| `NEURON_EMBEDDING_GEMMA2_MAX_SEQ` | `2048` | Right-truncation limit (tokens) for the EmbeddingGemma 2 runtime — caps the `batch × seq² × 4 bytes` bidirectional attention mask; the model itself accepts 8192 |
| `NEURON_LLM_MODEL_PATH` | (unset) | Path to the LLM model directory (must contain `config.json` + `tokenizer.json` + `*.safetensors`) |
| `NEURON_TTS_RUNTIME` | (unset) | `voxcpm` / `burn` (0.5B, requires `--features voxcpm`) \| `voxcpm2` (2B/48 kHz, same feature; loads upstream checkpoints directly, ~10 GB RAM) |
| `NEURON_DEVICE` | `auto` | Device for the LLM and TTS engines: `auto` \| `cpu` \| `nvidia` (alias `cuda`) \| `apple` \| `vulkan`. `auto` picks the GPU for the candle LLM path; the **burn** TTS backend stays on the CPU because VoxCPM2's per-patch decode is latency-bound and measured ~6× slower on an RTX 3090 (see the "GPU backend" note in the VoxCPM2 section). `nvidia` puts VoxCPM2 on the GPU when built with `--features voxcpm-cuda`. |
| `NEURON_TTS_MODEL_PATH` | (unset) | Path to the TTS model directory. 0.5B: pre-converted burn `.mpk` weights (`config.json` + `tokenizer.json` + `model.mpk` + `audiovae.mpk`). VoxCPM2: the upstream `openbmb/VoxCPM2` download (`config.json` + `tokenizer.json` + `model.safetensors` + `audiovae.pth`) |
| `NEURON_ASR_RUNTIME` | (unset) | `candle` (Whisper) \| `tract` (SenseVoiceSmall via neuron's own tract ONNX stack) \| `sherpa` (SenseVoiceSmall via the official sherpa-onnx Rust binding) |
| `NEURON_ASR_MODEL_PATH` | (unset) | Path to the ASR model directory (SenseVoiceSmall needs `model.onnx` + `tokens.txt`; tract path also wants the `model.prepped.onnx` produced by `scripts/prep-sensevoice-onnx.py`) |
| `NEURON_ASR_ONNX_FILE` | (unset) | Override the SenseVoice graph file (e.g. `model.int8.onnx`); ignored by the Whisper runtime |
| `NEURON_ASR_SHERPA_NUM_THREADS` | (unset, default 2) | Thread count for the sherpa-onnx recognizer |
| `NEURON_RERANK_RUNTIME` | (unset) | `candle` (BGE-reranker, deprecated alias for `bge`) \| `bge` \| `mxbai` \| `jina` \| `cohere` |
| `NEURON_RERANK_MODEL_PATH` | (unset) | Path to the Rerank model directory (BGE/mxbai/jina only — cohere uses the API) |
| `NEURON_COHERE_API_KEY` | (unset) | Cohere API key (required when `NEURON_RERANK_RUNTIME=cohere`) |
| `NEURON_COHERE_ENDPOINT` | `https://api.cohere.com` | Cohere API base URL |
| `NEURON_COHERE_MODEL` | `rerank-english-v3.0` | Cohere model id (e.g. `rerank-multilingual-v3.0`) |
| `NEURON_VISION_RUNTIME` | (unset) | `candle` \| `candle-yolo` \| `ort` — which Vision engine to register (read since 2026-10-29; before that it was documented but never read). `candle` is an alias for `candle-yolo`. The candle RT-DETR / DETR ids were **removed** on 2026-10-29 — the architectures were never implemented, and a registration that answers `not_implemented` on every request is a promise the server cannot keep; serve those families through `ort`. `ort` is the **ONNX session path** — its executor is tract (pure Rust, `--features tract`), NOT onnxruntime: the `ort` Cargo feature does not touch the vision path. |
| `NEURON_VISION_MODEL_PATH` | (unset) | Path to the Vision model directory. `ort` reads `model.onnx` + `config.json` from it; `candle-yolo` reads `*.safetensors` from it (and refuses to run without a checkpoint that covers every architecture variable). |
| `NEURON_VISION_MODEL_ID` | `vision` | The model id vision requests refer to when the runtime is registered through `NEURON_VISION_RUNTIME` (embedded hosts can instead register through `config.registrations`). |
| `NEURON_DECISION_RUNTIME` | (unset) | `tract` — which Decision engine to load (requires `--features tract`) |
| `NEURON_DECISION_MODEL_ID` | `laya` | Model id registered for the Decision capability |
| `NEURON_DECISION_MODEL_PATH` | (unset) | Path to the prepped Decision model dir — a single `*.onnx` (plus `.onnx.data` if external) + `tokenizer.json`, optional `rl_agent_config.json` for the temperature tables |
| `NEURON_SCHEDULER_ENABLED` | `true` | `false` disables the model scheduler (requests never queue, weights never unload) |
| `NEURON_SCHEDULER_BUDGET_MB` | auto (80% RAM) | Resident-weights memory budget in MiB (`0` = auto) |
| `NEURON_SCHEDULER_IDLE_SECS` | `120` | Idle residents (0 leases, no queued demand) recycled after this |
| `NEURON_SCHEDULER_MAX_CONCURRENCY` | `4` | Concurrent leases per resident model |
| `NEURON_SCHEDULER_MAX_QUEUE_WAIT_SECS` | `300` | Queue dwell time before `503 queue_timeout` (`0` = forever) |
| `NEURON_SCHEDULER_PLATFORM` | from `NEURON_DEVICE` | Platform key into the memory profile (`cpu` \| `cuda` \| `metal`); RSS observation runs on `cpu` only |
| `NEURON_SCHEDULER_PROFILE_PATH` | (unset) | Override where observed memory-profile overrides persist (default `<first model dir>/scheduler/observed_profiles.json`) |
| `NEURON_OCR_MODEL_PATH` | (unset) | Path to the PP-OCR pipeline directory (`det.prepped.onnx` + `rec.prepped.onnx` + `dict.txt`, all prepped with `scripts/prep-ppocr-onnx.py`); falls back to scanning `<model_root>/ocr/<model_id>`. Requires the `ocr` feature (`tract` or `ort`) |
| `NEURON_OCR_EXECUTOR` | `tract` | `tract` \| `ort` — PP-OCR session executor. `ort` is ~10× faster on CPU but loads onnxruntime at runtime |
| `NEURON_OCR_SESSIONS` | `2` | ort sessions per graph (its `run` takes `&mut`, so concurrent requests need one session each; tract plans are `run(&self)` and ignore this) |
| `ORT_DYLIB_PATH` | (unset) | Path to `onnxruntime.dll` for the `ort` crate's load-dynamic linking (needed by the OCR `ort` executor; falls back to `PATH` lookup) |
| `NEURON_IMAGEGEN_RUNTIME` | (unset) | `moss-image` — which text-to-image engine to register (MOSS-Image on candle, `POST /v1/images/generations`). Requires the `candle` feature (default on) |
| `NEURON_IMAGEGEN_MODEL_PATH` | (unset) | Path to the MOSS-Image model dir — the upstream HF repo layout (`transformer/` + `text_encoder/` + `vae/` + `tokenizer/` + `scheduler/`). Unset falls back to `$NEURON_MODEL_DIRS/imagegen/<model_id>/` |
| `NEURON_IMAGEGEN_DTYPE` | `bf16` | `bf16` \| `f16` \| `f32` — storage dtype for the DiT + text encoder weights (the VAE always decodes fp32). `bf16` is the default: it is what the checkpoint ships (no conversion → the resident memory is the file size, ~27 GB) and the only half-precision dtype candle's **CPU** backend can matmul (bf16 gemms are widened to f32; there is no f16 CPU matmul). `f32` ≈ 54 GB |
| `NEURON_IMAGEGEN_RESIDENCY` | `staged` | `staged` \| `cached` — how the three components share device memory. `staged` loads one at a time (the text encoder is dropped before the DiT loads), so the peak residency is ~17 GB at f16 instead of ~27 GB — the only way a 24 GB card can serve the model. `cached` keeps everything resident (faster; needs the memory) |

## Where the design specs live

- `docs/superpowers/specs/` — current design docs (8). These are **maintainer-facing**: spec rationales, design pivots, and post-mortems for major features. End users do not need them.

When you add a new model type or engine, write a one-page spec under `docs/superpowers/specs/` and link it from the docs (docs/concepts/engines.md) and AGENTS.md.

## Source registry (multi-source puller)

`SourceRegistry` ships with three registered sources out of the box:

| Source id | Backend | Default endpoint | CLI fallback | Notes |
|---|---|---|---|---|
| `huggingface` | HF REST + `huggingface-cli` | `https://huggingface.co` | `huggingface-cli` | Primary HF. `HF_TOKEN` env var for gated repos. |
| `hf-mirror` | HF REST + `huggingface-cli` | `https://hf-mirror.com` | `huggingface-cli` | China-friendly CDN; same wire protocol as HF so the HF download logic works unchanged. |
| `modelscope` | MS REST + `modelscope-cli` | `https://www.modelscope.cn` | `modelscope-cli` | Alibaba's open model hub. `MODELSCOPE_TOKEN` env var for gated repos. **Platform default source.** |

References on `POST /v1/models/pull` and in catalog `default_repo` use the `<source>:<repo>` syntax. When the prefix is omitted the platform falls back to `NEURON_DEFAULT_SOURCE` (default `modelscope`). The puller also strips a leading `<other-source>:` prefix if the user has overridden the source via `NEURON_LLM_SOURCE` / `NEURON_MODEL_SOURCE_*` — so requesting `modelscope:openbmb/MiniCPM5-1B` from a process whose per-engine source is `hf-mirror` correctly routes to `openbmb/MiniCPM5-1B` on the mirror rather than 404-ing.

Both HF-family sources fall back to a streaming HTTP path (reqwest `bytes_stream`) when the CLI binary is not on disk. The HTTP fallback:

- Reads `HF_TOKEN` and attaches it as `Authorization: Bearer <token>` (HF family only).
- Reads `HTTP_PROXY` / `HTTPS_PROXY` env vars and builds a `reqwest::Proxy` (intentionally skips `ALL_PROXY` — it may be SOCKS which reqwest can't handle without the `socks` feature).
- Streams to disk in chunks; publishes `DownloadProgress` every 1 MiB so the UI progress bar moves without burning CPU on the consumer side.

Catalog addresses: each supported model is one `SupportedModel` variant (`src/models/supported.rs`) and declares its download addresses once, best first (`SOURCE_PRIORITY`: `modelscope`, `hf-mirror`, `huggingface`). A model with several addresses is **one repo on several sources** — 换源不换仓 — and the addresses of one model must agree on the repo (pinned on the data, not only on the wire). `hf-mirror` is never declared: `Catalog::sources_of` adds it as the twin of every `huggingface` address, and only when that source is registered. `/v1/models` therefore shows each model exactly once, exposes every available download source, and sets `default_repo` to the first one.

## Platform default model

`DEFAULT_MODEL_ID` in `src/capabilities/catalog.rs` is what `/v1/models` tags with `"is_default": true`. Currently set to `minicpm5-1b`:

- **Model**: MiniCPM5-1B from OpenBMB — 1B `LlamaForCausalLM` (24 layers, 16 Q-heads GQA, 131K context), Apache 2.0.
- **Why this one**: 1B-class open-source SOTA on agentic tool-use, code generation, and difficult reasoning (per OpenBMB's public leaderboard); fits on 2-core 4 GB edge devices via candle (Llama path); built-in hybrid `<think>` reasoning without a separate model.
- **Where it lives**: `modelscope:OpenBMB/MiniCPM5-1B` (`source_id = "modelscope"` in the catalog). HF fallback at `huggingface:openbmb/MiniCPM5-1B` if the user has switched the default source via `NEURON_DEFAULT_SOURCE=huggingface`.
- **Runtime**: `candle` — auto-detected from `config.json` `architectures = ["LlamaForCausalLM"]` by `src/llm/candle_arch.rs::select_architecture()` → `load_llama()`.

### MiniCPM5-2B (registered alongside the default, not the default itself)

`minicpm5-2b` is registered in the same default catalog as a higher-fidelity alternative for hosts that have the VRAM headroom. It is NOT the platform default — `DEFAULT_MODEL_ID` remains `minicpm5-1b` to preserve the edge-tier branding.

- **Model**: MiniCPM5-2B from OpenBMB (released 2026-09-07) — 2.52B `LlamaForCausalLM` (42 layers, hidden_size 2048, intermediate_size 6144, GQA 16Q/2KV, head_dim 128, 131K native context, vocab 130560, `rope_theta=5_000_000`, `tie_word_embeddings=false`, bos=0, eos=[1, 130073]), Apache 2.0. Self-positioned by OpenBMB as "2B-class SOTA, competitive with 4B-class models"; same Standard `LlamaForCausalLM` architecture as MiniCPM5-1B.
- **Why alongside (not instead of) the 1B**: 2.52B BF16 needs ~6–7 GB VRAM (vs 1B's ~3 GB), so the 2B is impractical on the 2-core 4 GB edge tier the platform targets. Hosts that want higher-quality chat serve 2B explicitly via `with_llm_model("minicpm5-2b")` or the equivalent `NEURON_LLM_MODEL_PATH` pointing at OpenBMB/MiniCPM5-2B.
- **Where it lives**: `huggingface:openbmb/MiniCPM5-2B` (also on `modelscope:OpenBMB/MiniCPM5-2B` — same dedup-by-`(engine, id)` catalog path used for MiniCPM5-1B).
- **Runtime**: `candle` — same `model_type = "llama"` dispatch as MiniCPM5-1B. `candle_arch::detect_arch` returns `CausalArch::Llama` and the structural fields (42 layers, GQA 2, hidden_size 2048, intermediate_size 6144, vocab_size 130560, `rope_theta=5_000_000`, `tie_word_embeddings=false`) are preserved end-to-end. Verified by `src/llm/candle_arch.rs::test_detect_arch_minicpm5_2b_dispatches_to_llama` against a synthetic config blob mirroring OpenBMB's published checkpoint spec (see `src/capabilities/catalog.rs` top-of-file doc-comment for the side-by-side 1B/2B field table).
- **Hybrid `<think>`**: same `enable_thinking` chat-template flag as MiniCPM5-1B — no per-model code change needed.

Other catalog families — loadable by capability, by backend. ✓ = the model is served by that backend today; the source of truth for capabilities is `default_capabilities()` in `src/capabilities/catalog.rs`, and for the model list and its download addresses the `SupportedModel` enum in `src/models/supported.rs` — the two are pinned against each other by `test_capability_and_download_catalogs_agree` (see docs/reference/models.md for the full table including defaults + build flags):

| Capability | candle | burn | litert | mistralrs | sherpa | tract | ort | Cohere |
|---|---|---|---|---|---|---|---|---|
| LLM | ✓ (Qwen2/3, Llama2/3, Phi-3, Mistral, ChatGLM, MiniCPM5) + **Mage-VL** (model family on candle) | | ✓ (`gemma3-1b`, `phi-4-mini`, `qwen2.5-1.5b`) | ✓ (40+ families) | | | | |
| TTS | | ✓ (VoxCPM 0.5B + VoxCPM2) | | | | | | |
| ASR | ✓ (Whisper) | | | | | ✓ | ✓ | |
| Rerank | ✓ (BGE / mxbai / jina) | | | | | | | |
| Embedding | ✓ (MiniLM; EmbeddingGemma 2 via its own `gemma2` engine) | | | | | | | |
| Vision | ✓ (ONNX session path: YOLOv8 / YOLO11 / RT-DETR / DETR / RF-DETR) | | | | | | | ✓ (tract executor) |
| Chronos2 | ✓ (needs `--features chronos2` + a checkpoint) | | | | | | | |
| Decision | | | | | | | ✓ | ✓ (bit-exact path) |

**Mage-VL is a model family on the candle engine, not a separate execution backend.** `MageVlRuntime` (`src/mage_vl/runtime.rs`) implements `engine::LlmRuntime` on top of candle directly — its own MageViT vision tower + Mage-specific multimodal token sequencer + per-request KV-cache reset. candle-transformers ships none of those, so the generic candle LLM runtime cannot serve `microsoft/Mage-VL`. The engine underneath is still **candle**: `src/mage_vl/` is gated by the `candle` Cargo feature and there is no `mage_vl` feature of its own. Hence Mage-VL is listed inside the candle column as a model family, and `NEURON_LLM_RUNTIME=mage_vl` is a runtime *implementation* selection within candle — not a switch of execution backend.

## Open TODOs (in source)

_The runtime registry refactor (2026-06-12) added `LlmRuntimeRegistry`, `TtsRuntimeRegistry`, `AsrRuntimeRegistry`, `RerankRuntimeRegistry`, `EmbeddingRuntimeRegistry` — each with lazy load + resource checking. The previous singleton-runtime era entries (streaming, weight-conversion) were completed in `d9e131d` and `11fe410`. All three post-refactor gaps (capability-aware registration processing, shortcut reflecting first registered model, `embedding_loaded` in `NeuronHealth`) were closed in the 2026-06-16 follow-up commit._

### Known gaps
_None — see commit log for the 2026-06-16 gap-closure follow-up, the 2026-06-25 plugin-architecture follow-up (Chunks 1-5 implemented: Canonical types, pluggable engines, pluggable adapters, Anthropic Messages v1 adapter, `/v1/messages` route wired), and the 2026-07-13 ModelScope-default + MiniCPM5-1B pass (3-source registry, MODELSCOPE_TOKEN, cancel API, dedup catalog, default-model switch)._

### Sprint 3 — Chronos2 forecasting (**upstream-compatible runtime landed**, 2026-11-19 status)

⚠️ **两套端口，两个世界**（这一刀才把它们分开）：

| 端口 | 认哪一份 checkpoint | 状态 |
|---|---|---|
| `src/chronos2/vendor/` ＋ `candle_runtime.rs` | **自造**布局（`token_emb` / `self_q` / `ffn_up`，RmsNorm 味） | 只配它自己造的合成夹具 ⇒ ⇒ **加载不了任何上游 checkpoint** |
| `src/chronos2/bolt.rs`（**新**） | **上游发布**布局（`amazon/chronos-bolt-*`：原版 T5 张量名 ＋ 两个 patch-MLP） | **真跑**：加载 `amazon/chronos-bolt-small`（190,888,824 B）⇒ ⇒ 出真预测 |

注册表（`src/chronos2/registry.rs`）按 **checkpoint 布局**分派：`is_released_layout(dir)`（看 `config.json` 里有没有 `chronos_config.input_patch_size`）⇒ ⇒ 上游的走 `BoltRuntime`，自造的走老端口 ⇒ ⇒ 不用猜、也不用改调用方。

`bolt.rs` 的数值口径逐条对着上游参考实现（`chronos-forecasting` 2.3.2 的 `chronos/chronos_bolt.py` ＋ HF `modeling_t5.py`）：instance norm（mean/std，eps 1e-5）· **前面**补 NaN 再切 patch（patch 16 ／ stride 16）· patch 输入＝[值(16) ; 观测掩码(16)] · 末尾追加 [REG] token · 注意力 **`scores = Q·Kᵀ`（**不缩放**）＋ position_bias ＋ mask** · T5 相对位置桶（逐层共享）· **cross-attention 的位置偏置是零**（发布权重里没有那张表，transformers 4.39 与 5.x 在这一点上一致）· decoder 只吃一枚 `decoder_start_token_id` · 头 → 9 条分位曲线 → 反归一化。

⚠️⚠️ **T5 的注意力「不缩放」——这一条会静默出错**（2026-11-19 真撞）：HF `modeling_t5.py` 里 `scores = torch.matmul(q, kᵀ)` **之后直接加 position_bias**，**没有** `d_kv^-0.5`（它的源码注释写着 「Mesh TensorFlow initialization to avoid scaling before softmax」）⇒ ⇒ 加上那个常规缩放**不报错**，只会让预测**变成别的数**（实测漂移 **5.92**，首点 32.109 → 26.899）⇒ ⇒ 「形状全对、语义全错」⇒ ⇒ 抓住它的只有**与上游 Python 真值逐点对数**。

**数值与上游真值逐点对齐**（这一格现在有仓内守卫）：
- `src/chronos2/testdata/bolt_reference.json` —— 上游 `chronos-forecasting` 2.3.2 在真 checkpoint 上跑出来的真值（`sine120` 120 点 / `ramp64` 64 点，9 条分位曲线 ＋ 中位 16 步）。
- `src/chronos2/bolt.rs::tests::matches_the_upstream_reference_when_the_checkpoint_is_present` —— Rust 侧逐点对数（容差 1e-2；权重不在盘时**如实跳过**并打印说明）。
- `tests/chronos2_http_e2e.rs` —— **真 HTTP 面**（真 axum 路由 `POST /v1/forecast` ＋ 真权重）⇒ ⇒ 线上那一面也必须与上游一致。
- `examples/chronos2_http_server.rs` —— 独立起一个 HTTP 面的探针（`NEURON_CHRONOS2_HTTP_PORT`，默认 8083）⇒ ⇒ 别的进程（顶叶）能真连。

**分位档位不再丢**：`ForecastMethod::Quantile(f64)` 带着档位过线（wire 形态 `quantile:N`）⇒ ⇒ 以前 `quantile:0.9` 与 `quantile:0.1` 是同一件事，而且**连解析都过不去**（serde 只认裸词）。

**Still not done**:
- `SupportedModel` 变体（权重仍要自己放：`$NEURON_MODEL_DIRS/chronos2/<id>/` 或 `NEURON_CHRONOS2_MODEL_PATH`；默认模型 id 是 `chronos-bolt-small`）。
- **horizon > 64** 那一段（上游那一刀是「把分位曲线接回上下文再递归」；本运行时目前只出模型原生那 64 步 ⇒ ⇒ 超出会**明确报错**，不假装）。

### Sprint 4 — Mobile / edge optimization (Phase 1 landed 2026-09-01)

`TensorPool` (in `src/vision/memory_pool.rs`) reuses pre-allocated tensors across forward passes to reduce allocation overhead and peak memory on mobile/edge devices. Thread-safe, bucketed by shape, diagnostics API (`size()`, `memory_bytes()`, `clear()`).

Wired into `CandleYoloRuntime` as a private field with three public diagnostic methods (`pool_size()`, `pool_memory_bytes()`, `pool_clear()`). Returned tensors are NOT zeroed — callers overwrite values before use, matching the typical forward-pass pattern where every tensor slot is filled by computation or `copy_from`.

Benchmark (`benches/mobile_bench.rs`, registered in `Cargo.toml`):
- `alloc_without_pool_640x640`: **~460 µs** per fresh `Tensor::zeros(1,3,640,640)` allocation
- `alloc_with_pool_640x640`: **~292 ns** per get+release — **~1574× speedup**
- `pool_warmup/warm_steady_state`: hot path stays below 200 ns after 5-call warmup
- `pool_size_scaling/[1,10,100,1000]`: throughput ~3.7 Melem/s regardless of pool size

For YOLOv8n (640×640 input), poolable intermediates (input tensor, P3/P4/P5 feature maps, head outputs) total ~32 MB vs ~200 MB peak without pooling — a **6× reduction** in poolable footprint.

**Phase 2 (pending)**: ONNX Runtime activation via tract backend (pure Rust ONNX, no C++ toolchain), targeting sub-30 ms YOLOv8n latency on 2-core ARM.
**Phase 3 (pending)**: MNN backend integration via FFI for low-end Android/iOS devices with 2-core ARM + 4 GB RAM.

523 lib tests pass as of 2026-09-01. No regression.

### Sprint 4 — Mobile / edge optimization (Phase 2 landed 2026-09-01)

The `tract` Cargo feature activates pure-Rust ONNX inference. When the feature is on, `build_session()` in `src/vision/ort_runtime.rs` dispatches to the existing `TractSession` in `src/vision/ort_backends/tract_backend.rs` (rewritten for tract 0.21 API: `Arc<TypedRunnableModel<TypedModel>>`, `tvec![…]`, `into_tvalue()`). When the feature is off, the previous `not_implemented` stub is still returned.

**What this unlocks**:
- YOLOv8 / RT-DETR / DETR / Florence-2 / RF-DETR ONNX exports run on ARM / x86_64 / Apple Silicon without any C++ toolchain, system ONNX Runtime, or GPU.
- The runtime's full preprocessing (letterbox 640×640), output decoding (YOLOv8 anchors / DETR queries), task dispatch (detect/classify/segment/pose), and NMS already work — only the session construction was missing.
- The TensorPool wired in Phase 1 buffers forward-pass intermediates, so tract's allocation-heavy decode benefits from the same pool.

**Build**:
```bash
cargo build --lib --features tract            # ~30s incremental
cargo test  --lib --features tract            # 524 lib tests pass (+1 tract test)
cargo build --lib                              # default slim build, 523 lib tests pass
```

**Verified** (commit `5b2ab73`):
- Default build: 523 lib tests, no regression
- With `tract`: 524 lib tests, no regression
- `build_session("/nonexistent/path.onnx")` returns a clear `invalid_input` error
- `build_session` with a real ONNX file loads via `tract_onnx::onnx().model_for_path(...)` and runs via `model.into_optimized().into_runnable()`

**Phase 3 (pending)**: MNN backend integration via FFI for low-end Android/iOS devices with 2-core ARM + 4 GB RAM.
