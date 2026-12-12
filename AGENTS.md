# neuron (神经元) — AGENTS guide

**Status:** READ-ONLY contributor reference. **「真机上『跑一遍 benchmark ⇒ ⇒ 落盘 ⇒ ⇒ 下次注册按它走』这一整条接上了 —— 而这一刀真正的收获：**「三处各说各话」的模型目录定位，收成一份真源之后，那一格才第一次跑得起来**」** —— 用户逐字（「继续」）＋ 承上一刀（落盘根那一刀）。
**新** `src/model_dirs.rs`：**模型目录定位的一份真源**（候选子目录 `llm`／`llamacpp`／`candle`／裸 ＋ 目录判据 ＋ GGUF 文件判据 ＋ 权重扫描 ＋ 纯函数查找 `find_model_dir_in`）。
**改** `src/bench/harness.rs`：`resolve_model_dir` 归真源 ⇒ ⇒ **GGUF 目录不再 404**。
**改** `src/accel.rs`：`ModelFacts::from_dir` —— 缺 `config.json` **只有 GGUF 那一族不算缺件**（arch 如实 `unknown`）＋ 权重扫描归真源。
**改** `src/llm/llamacpp_runtime.rs`：根与候选归真源 ⇒ ⇒ **认 `NEURON_MODELS_DIR`**（嵌脑那一格）＋ in-dir 判据归真源。
**改** `src/server/state.rs`：启动扫描扫**四个**候选目录 ＋ 只注册**装得进去**的目录 ＋ **分类目录不许当成模型**。
**改** `src/llm/registry.rs`：懒注册与启动扫描**同一口径**。
**改** `src/lib.rs`（挂载）。
**新** `tests/neuron_model_dirs.rs`：**13** 条（GGUF 目录认得出／候选布局只有一份／执行面与加载面落在**同一个文件**上／分类目录不许当成模型／两个量化目录 ⇒ 不猜／…）。
**判据级**＝**判据级✔**（新测试 **13 passed / 0 failed**；全量 lib ⇒ ⇒ **1266 passed / 0 failed / 16 ignored**，EXIT=0，44.03 s）。
**真机级**＝**真机级✔**（SM_F946U／Android 15／arm64-v8a，instrumentation **OK (2 tests)**）—— 真机逐字：`bench/run`（llama.cpp × cpu）⇒ ⇒ **200** ＋ `status=measured` ＋ **52.9 tok/s**（TTFT 306 ms，load 0.21 s）＋ `saved=ok` ＋ `index_path` ＝ `/data/user/0/com.ibloc.shadow/files/neuron/bench.json`；读面 ⇒ `kind=measured` ＋ 理由「引擎：**实测选出来的**」；`preview/models` ⇒ **只有那一枚**（`engine=LlamaCpp`）。
**变异级**＝**变异级✔**（`has_loadable_weights` 去掉 GGUF 分支 ⇒ ⇒ 真机**恰红 1**（红的正是「注册面没注册这一枚 GGUF」）⇒ ⇒ 复原源码 sha **逐字**回到 `DB123F82…` ⇒ ⇒ 复跑**全绿**）。
⚠ **本仓那一半的诚实边界**：**宿主编译级判不了 `llamacpp` 那一档**（本机无 cl／clang／gcc ⇒ llama.cpp 的 build.rs 挂）⇒ ⇒ 那一档只有**安卓交叉编译级✔**；**真机上「因为那份读数才这么选」不可分辨**（GGUF 只有 llama.cpp 一条腿 ⇒ 启发式与实测同解）⇒ ⇒ 那条语义目前是**代码事实 ＋ 单元层**；**真机上没真发过一次对话**（只跑了一格 bench）⇒ ⇒ 记欠账；**同一份源码两次出包，`.so` 的 sha 不同**（`9465F4C6…` vs `E517BBDF…`）⇒ ⇒ 产物**不是逐字可复现的** ⇒ ⇒ 「复原」的证据落在**源码 sha** ＋ **功能读数**上，不在产物 sha 上；本仓未提交、未推远端 ⇒ ⇒ CI 没跑 ⇒ ⇒ 全部读数是**主机级 ＋ 本机真机级**。. Updated 2026-12-10 (**「落盘根」—— 而这一刀真正的收获：**「落点」与「落点根」是两件事；一根根指路是两份名单，一根指一次是**一份真源**** —— 用户逐字（「继续」）＋ 承上一刀（安卓出包到真机那一刀）。 **改** `src/config.rs`：新增**「落盘根」** `NeuronConfig::state_dir()`（读 `NEURON_STATE_DIR`；**空串视为没指**）／`state_dir_from(get, default_root)`（**纯函数那一半** ⇒ ⇒ 判据可以在**不碰进程环境**的前提下证「覆盖与回落」⇒ ⇒ **不与别的判据抢环境变量**）／`default_state_dir()`（＝`resolved_model_dir().parent()` ⇒ ⇒ 桌面端 `~/.neuron` **逐字不变** ⇒ ⇒ 桌面端行为零变化）。 **改** `src/bench/selection.rs`：`default_index_path()` ⇒ ⇒ **从落盘根派生**（新增纯函数 `default_index_path_from(state_dir)`）。 **改** `src/accel/patterns.rs`：`default_config_path()` ⇒ ⇒ **从同一个落盘根派生**（新增纯函数 `default_config_path_from(state_dir)`）⇒ ⇒ 「读数」与「匹配结果」落在**同一处** ⇒ ⇒ 两份名单不会漂成两个地方。 **新** `tests/neuron_state_dir.rs`：**4** 条承载级（宿主覆盖赢／回落默认根／空串当作没指／两个落盘点**共用一个根**）。 **判据级**＝**判据级✔**（新测试 **4 passed / 0 failed**；全量 lib ⇒ ⇒ **1266 passed / 0 failed / 16 ignored**，EXIT=0，56.00 s）。 **真机级**＝**真机级✔**（**端脑仓** `src/embedded.rs` 的 `neuron_state_dir_for` ⇒ ⇒ `<dataDir>/neuron` ⇒ ⇒ `src/mobile/mod.rs` 的 `nativeStart` 里 `set_var("NEURON_STATE_DIR")` ⇒ ⇒ 与 providers **同一手法** ⇒ ⇒ 真机逐字 `index_path` ＝ `/data/user/0/com.ibloc.shadow/files/neuron/bench.json`（**绝对路径 ＋ app 私有目录的 neuron 子目录**）⇒ ⇒ 此前那个 `./.neuron/bench.json`（相对路径 ⇒ ⇒ 工作目录 `/` 不可写）**消失了** ⇒ ⇒ 「跑一遍 benchmark ⇒ ⇒ 下次注册按它走」那条链在手机上**接上了**）。 **变异级**＝**变异级✔**（端脑侧派生路径写错 ⇒ ⇒ 重编 `.so` ⇒ ⇒ 重打 APK ⇒ ⇒ 真机判据**恰红 1**（红的正是「不在 neuron 子目录里」那一格）⇒ ⇒ 复原后 `.so` sha 与变异前**逐字一致** ⇒ ⇒ 复跑**全绿**）。 ⚠ **本仓那一半的诚实边界**：真机上**写入那一面仍未证**（手机**没有权重** ⇒ ⇒ `accel/bench/run` 真机 404「盘上找不到这份权重」⇒ ⇒ **`bench.json` 真被写出来 ＋ 重启后注册路径真吃到它**那一格**没量**）⇒ ⇒ 记欠账；**落盘根的默认那一档在桌面端逐字不变**（`~/.neuron/bench.json`／`~/.neuron/accel.json`，老读数**不用迁移**）⇒ ⇒ 这一刀是**纯增量**；`NEURON_STATE_DIR` 是**新增**旋钮（不与任何既有 env 撞名）⇒ ⇒ 桌面端若显式设它 ⇒ ⇒ 桌面端那两个落盘点也会跟着搬（**这是设计** ⇒ ⇒ 不是副作用）；本仓未提交、未推远端 ⇒ ⇒ CI 没跑 ⇒ ⇒ 全部读数是**主机级**。) Updated 2026-12-10 (**「只英模型＋未声明语种」从「结构上关不掉」变成「推理前拒绝」—— 而这一刀真正的收获：**「关不掉」是**引擎那一层**的事实，而护栏在**引擎之前** ⇒ ⇒ 同一个缺陷有两个层面，治法要挑对层面** —— 用户逐字：「把"只英模型＋未声明语种"改为推理前拒绝，并补齐 HTTP 探针与回归测试」＋ 承上一刀（兜底那条腿也必须过能力表）。 **改** `src/asr/language.rs`：新增**「单语族」判据** `family_is_monolingual`（＝**官方清单长度** ⇒ ⇒ 从真源算出来 ⇒ ⇒ **不许**另写一张「哪些族是单语」的表）＋ **「能不能接这一种请求」** `family_accepts_request`（声明了 ⇒ ⇒ 必须会它；没声明 ⇒ ⇒ **单语族不许接**）＋ **唯一的拒绝文案出处** `monolingual_family_rejection`／`ensure_family_accepts_request`（文案里**说清请递什么**：`pass language=en explicitly`）＋ `ensure_family_can_understand` 接到新护栏上。 **改** `src/asr/registry.rs`：显式腿接新护栏（**没声明语种 ＋ 单语族 ⇒ ⇒ 推理前拒绝**，**0.0 s**、压根不碰权重）＋ 路由面「默认腿／候选」按 `family_accepts_request` 判（**单语族不当默认腿**）＋ 兜底 runtime（`LazyAsrRuntime::transcribe`）：**没声明语种 ＋ 兜底那一枚是单语族 ⇒ ⇒ 换一枚多语族（换得到就不误拒）／换不到才拒绝**；**声明了语种**那条路**逐字不变**（上一刀的承重格原样保留）。 **改** `tests/asr_language_guard.rs`（承载级 6 ⇒ ⇒ **10** 条）：上一刀那条「没提示不许误拒」钉的**正是胡话那一格** ⇒ ⇒ 用户裁决把它推翻了 ⇒ ⇒ 本刀**改写**它（不是删掉 ⇒ ⇒ 判据不许凭空少一条）＋ 新增「路由面不许挑单语族／显式腿拒未声明／多语族没提示照旧放行／兜底腿换多语族」四条。 **改** `docs/reference/api.md`＋`docs/zh/reference/api.md`（「`language` 那一格是护栏」补「**单语族是那一格的例外**」：没给提示 ⇒ ⇒ 多语族放行／单语族**推理前拒绝** ＋ 显式腿 400／兜底腿 500）。 **真 HTTP 面读数**（neuron_server 真起 ＋ 真 multipart ＋ 真 WAV `~/.neuron/models/asr/sensevoice-small/{zh,en}.wav`）：显式 `whisper-tiny.en` ＋ **没给提示** ＋ 中文音频 ⇒ ⇒ **400**（`only understands 英文 -- … pass language=en explicitly`，**0.0 s** ⇒ ⇒ **推理前**）／**不点名** ＋ **没给提示** ⇒ ⇒ **500**（同一句，**0.0 s**）／多语版 ＋ **没给提示** ⇒ ⇒ **200** ＋「開放時間早上酒店 遭人下午5點」（**没误拒**，它自己判出中文）⇒ ⇒ **契约 9/9 格**（探针在父仓 `scripts/probe-asr-language-guard.mjs`，EXIT=0；「已知边界」那一档**已删**）。 读数：`cargo test --offline --features candle --test asr_language_guard` ⇒ **10 passed / 0 failed**；`cargo test --offline --features candle --lib asr::language` ⇒ **14 passed / 0 failed**；`cargo test --offline --features candle --lib` ⇒ **1266 passed / 0 failed / 16 ignored**（EXIT=0，61.21 s）。 **变异级✔**（把探针那一格的**期望**从 400 改成 200 ⇒ ⇒ **恰红 1**（**8/9**，红的正是那一格）⇒ ⇒ 复原后 sha256 与变异前**逐字一致** ⇒ ⇒ 复跑 **9/9** 绿 ⇒ ⇒ **尺子有牙**；⚠ 变异落在**探针这一侧** ⇒ ⇒ 共享 Rust 树此刻有兄弟 agent 在并发构建 ⇒ ⇒ **不去污染他们**）。 ⚠ **诚实边界**：兜底腿的拒绝在 HTTP 面上是 **500**（handler 把转写错误一律映成 Internal ⇒ ⇒ **那个文件有兄弟在飞面** ⇒ ⇒ 不代改）⇒ ⇒ 状态码那一格仍欠着；端脑那一侧仍**自己写**一份护栏（另一个仓，本刀没动）⇒ ⇒ 手机上那一格仍会绕过；显式腿只拿得到**解析后**的语种 ⇒ ⇒ 词表外的那一种声明在显式腿上被说成「没声明出它会的那种」（措辞**故意**中性 ⇒ ⇒ 两种情形都真）；`.en` 形状检查点是**模拟**（真 `.en` 权重本机没有 ⇒ ⇒ 护栏那一格**只取决于 model id**）⇒ ⇒ **权重那层没量**；whisper-small 那格**没量到**（180 s 超时）⇒ ⇒ 不许拿别的档位顶替；两仓未提交、未推远端 ⇒ ⇒ CI 没跑 ⇒ ⇒ 全部读数是**主机级**。) Updated 2026-12-10 (**兜底那条腿也必须过能力表 —— 而这一刀真正的收获：**「能力表存在」与「每条腿都查它」是两件事** —— 用户逐字：「继续」＋ 承上一刀（ASR 语种能力表按官方卡片补全）。 **改** `src/asr/registry.rs`：兜底 runtime（`LazyAsrRuntime::transcribe`）⇒ ⇒ **先过护栏再转写** ⇒ ⇒ 此前**只有**「显式点名 model」那条腿过能力表 ⇒ ⇒ 而「**不点名**」那条腿**压根不看** ⇒ ⇒ 一枚**只英**的引擎被喂中文音频 ⇒ ⇒ **胡话** ＋ HTTP **200**（失败长得像成功）⇒ ⇒ 现在**响亮拒绝**（**未知语种放行** ⇒ ⇒ 老行为逐字不变）。 **改** `docs/reference/api.md`＋`docs/zh/reference/api.md`（转写端点补「`language` 那一格是护栏」的产品契约：点名腿 400／兜底腿同样拒绝／没给提示放行）。 **改** `tests/asr_language_guard.rs`（承载级 4 ⇒ ⇒ **6** 条：新增「兜底腿拒中文」＋「没提示不许误拒」）。 **真 HTTP 面读数**（neuron_server 真起 ＋ 真 multipart ＋ 真 WAV `~/.neuron/models/asr/sensevoice-small/{zh,en}.wav`）：显式 `whisper-tiny.en` ＋ zh ⇒ ⇒ **400**（`cannot understand 中文 (it only understands 英文)`，**0.0 s**，压根不碰权重）／**不点名** ＋ zh ⇒ ⇒ 改前 **200 ＋ 胡话** ⇒ ⇒ 改后 **500 ＋ 同一句拒绝**（**0.0 s**）／多语版同一段中文 ⇒ ⇒ **200 ＋「開放時間早上酒店 遭人下午5點」**（**对照**：音频确实是中文，胡话是只英那一族造成的）／英文那条**照旧 200**（老行为不变）⇒ ⇒ **契约 6/6 格 ＋ 已知边界 1 格**（探针在父仓 `scripts/probe-asr-language-guard.mjs`，EXIT=0）。 ⚠ **诚实边界**：「**没给语种提示** ＋ 只英引擎」仍是胡话 ⇒ ⇒ 那一格**结构上关不掉**（只英检查点的语种检测头只可能吐 `<|en|>` ⇒ ⇒ 引擎**自信地错**）⇒ ⇒ 治法是**产品级裁决**（「单语族 ＋ 没提示 ⇒ ⇒ 拒」）⇒ ⇒ **本刀不代做**；兜底腿的拒绝在 HTTP 面上是 **500** 不是 400（handler 把转写错误一律映成 Internal ⇒ ⇒ **那个文件有兄弟在飞面** ⇒ ⇒ 不代改）⇒ ⇒ 文案是响亮的；`.en` 形状检查点是**模拟**（真 `.en` 权重本机没有 ⇒ ⇒ 用「真权重 ＋ 只认 en 的 tokenizer」）⇒ ⇒ 护栏那一格**只取决于 model id** ⇒ ⇒ 结论对真权重同样成立，但**权重那层没量**；whisper-small 那格**没量到**（180 s 超时）⇒ ⇒ 不许拿别的档位顶替。 读数：`cargo test --offline --features candle --test asr_language_guard` ⇒ **6 passed / 0 failed**；`cargo test --offline --features candle --lib` ⇒ **1263 passed / 0 failed / 16 ignored**（EXIT=0）。) Updated 2026-12-10 (**ASR 的语种能力表按官方模型卡片补全 —— 而这一刀真正的收获：**「官方清单」与「仓里词表」不是同一张表，**交集**才是路由用的那张** —— 用户逐字：「基于官方模型卡片完善neuron中asr模型支持的语言列表」。 **改** `src/asr/language.rs`（整文件重写）：五族**官方清单**落成数据（SenseVoice **5**（随权重发下来的 onnx metadata 的 `lang_*` 键）／Whisper 多语 **99**（官方 tokenizer 的语言 token）／Whisper `.en` **1**（官方卡 YAML `language: [en]`）／Cohere **14**（官方 processor_config 的 prompt_slots）／Qwen3-ASR **30** ＋ **22** 方言（官方卡片的语种列））⇒ ⇒ 路由与护栏用的那张 **5 语视图不再手写** ⇒ ⇒ 它是**词表 ∩ 官方清单**（`OnceLock` 算一次）⇒ ⇒ **两张表之间没有「同步」这件事**。 **`whisper-*.en` 从「会中／日／韩」改成「只英」**：官方卡写着 `language: [en]` ⇒ ⇒ 此前护栏**放行**中文音频 ⇒ ⇒ 出来的是**胡话**（失败长得像成功）⇒ ⇒ 现在**响亮拒绝**（说清它只会英文）⇒ ⇒ 判据是 **`.en` 后缀**(**不许用「名字里含 en」那种松判据** —— **实测**:真名 `whisper-tiny` 里连那两个字母都没有 ⇒ ⇒ 那种判据**没有形状** ⇒ ⇒ **误拒比放行更糟**)。 **`qwen3-asr` 从空表变成有规格**（原先注释写着「仓里没有一份可查的规格」⇒ ⇒ 护栏形同虚设 ⇒ ⇒ 官方卡一直写着 30 语 ＋ 22 方言）⇒ ⇒ **路由行为不变**（5 语视图仍是中英日韩粤）。 **拒绝理由只剩一处**：`src/asr/registry.rs` 里那份内联文案 ⇒ ⇒ 改为引用 `ensure_family_supports_language` ⇒ ⇒ 「它不会听这一种」这句话在仓里**只有一种说法**。 **改** `src/asr/cohere_asr_v2.rs`：14 语常量 ⇒ ⇒ 改为 `pub use crate::asr::language::COHERE_TRANSCRIBE_2_TAGS` ⇒ ⇒ 官方清单改了运行时不跟的那条路**不存在了**。 **新** `tests/asr_language_guard.rs`（**4** 条承载级：注册表与护栏的拒绝理由**逐字同源**／只英的模型**不许**被路由面选去吃中文／英文音频照旧走那一枚／Cohere 运行时那份 14 语**就是**能力表里那一份）。 **改** `docs/reference/models.md`＋`docs/zh/reference/models.md`（ASR 段补官方语种清单 ＋ 逐条出处）。 **共享词表一字未动**（`synapse-languages` 是家族 crate ＋ 跨仓闸逐字比对 ⇒ ⇒ 扩词表会破跨仓闸且超出本刀 ⇒ ⇒ 词表外的语种仍落 Unknown ⇒ ⇒ **放行**）。 读数：`cargo test --offline --features candle --lib asr::language` ⇒ **11 passed / 0 failed**；`cargo test --offline --features candle --lib` ⇒ **1263 passed / 0 failed / 16 ignored**（EXIT=0，改动前 1257 ⇒ ⇒ 本刀新增 **6** 条）；`cargo test --offline --features candle --test asr_language_guard` ⇒ **4 passed / 0 failed**；**变异级✔**（❶ 把 `.en` 判定改成恒假 ⇒ ⇒ **恰红 4**；❷ Cohere 官方清单里 `ja`→`zz` ⇒ ⇒ **恰红 2**；两处复原后 sha256 `38D50F2A02CEF50C8E1FF069597A632A11952593033936039D9ABA7898D6492E` 与变异前**逐字一致**）；父仓新闸 `check-asr-language-tables` EXIT=**0**（五族与上游产物**逐字**对得上）＋ 其**自检** EXIT=**0**（**3/3** 处变异都被报出来）。 ⚠ **诚实边界**：本机外网不通 ⇒ ⇒ SenseVoice／Whisper 多语的官方清单取自**随权重发下来的官方产物**（onnx metadata／tokenizer）而非卡片；**词表外语种仍放行**（共享词表那一层的事，本刀不代扩）；端脑那一侧仍**自己写**一份拒绝文案（另一个仓，本刀没动）；两仓未提交、未推远端 ⇒ ⇒ CI 没跑 ⇒ ⇒ 全部读数是**主机级**；这一刀**没在真机上用真音频量过**（没喂一段中文音频给 `whisper-tiny.en` 看它真的被拒）。) Updated 2026-12-10 (**neuron 支持 Cohere Transcribe 2 系列（candle 原生，纯 Rust，零 ONNX／零 FFI）** —— 用户逐字：「neuron尝试支持transcribe2系列并与 Whisper、Qwen ASR、NVIDIA Nemotron 等进行推理速度对比」。**新** `src/asr/cohere_frontend.rs`：**128 维 log-mel 前端**（torch.stft(n_fft=512, hop=160, win=400, hann periodic=False, center=True) → |X|² → librosa Slaney mel(sr=16k, n_mels=128, fmin=0, fmax=8000, norm=slaney) → log(x+2⁻²⁴) → 逐 bin 无偏归一 (x−mean)/(std+1e-5) → 末帧置 0）—— ⚠️ **预加重是单遍 FIR**（`x[t] −= 0.97 · pcm[t−1]`，右边取**原始**样本）⇒ ⇒ 写成递归(IIR) ⇒ ⇒ 多一个 0.97 极点 ⇒ ⇒ 低频放大约 30 dB ⇒ ⇒ 原始 log-mel 差 3.2～5.3，**而整句文本照样逐字全等** ⇒ ⇒ 「文本一样」那一格**没有牙**；⚠️ **dither 关掉**（上游那 1e-5 走 torch RNG ⇒ ⇒ 跨平台不可复刻）⇒ ⇒ 偏差**量出来**（原始 log-mel 上游开／关最大 0.14、均值 0.012）而不是口头声明。**新** `src/asr/cohere_model.rs`：**FastConformer 编码器**（24 层 × 768 / 8 头 / head_dim 96 / RMSNorm eps 2.44140625e-10 / 逐头 QK RMSNorm / RoPE theta 10000 / conv module k=9 BN GLU / 降采样 ×8）＋ **GQA 解码器**（4 层 × 1024 / 8 头 4 kv 头 / head_dim 128 / vocab 16384 / tie_word_embeddings / multi_modal_projector 768→1024）＋ 贪心解码（KV cache）。**新** `src/asr/cohere_asr_v2.rs`：`CohereAsrV2Runtime` 实现 `AsrRuntime`（装载校验 `model_type == "cohere_asr_v2"`、**14 语种白名单**、`prompt_text`／`build_prompt`）⇒ ⇒ 这一族**不是** Whisper 那种纯解码器 ⇒ ⇒ **注册成独立引擎 id `cohere_asr_v2`**，**绝不挂在 `candle` 底下**（它是自己的装载器 ＋ 自己的前端 ＋ 自己的提示）。**改** `src/asr/{mod,registry,language}.rs`（`AsrImpl::CohereAsrV2`／按 config.json 的 model_type 判别／`as_str`·`parse`／独立装载臂／`cohere-transcribe` 语种族）。**新** `tests/cohere_asr_v2_parity.rs`：**五层**逐层对账（原始 log-mel → 归一化特征 → 编码器输出 → 提示 token → **整句词级严格全等**）⇒ ⇒ 判据钉在**原始 log-mel**那一层（实测 en 1.907e-6／zh 1.907e-6）⇒ ⇒ 归一化那层的容差按 `NORM_TOL_ABS + RAW_TOL/(std_bin+1e-5)` 放大（近静音 bin 自动放宽 ⇒ ⇒ 不跟噪声较劲）⇒ ⇒ ⚠️ 上游金标的**归一化后 bin 0 是噪声**（近静音 mel bin 功率 ~1e-13，比对数地板低 5 个数量级 ⇒ ⇒ 除以 (std+1e-5) 放大成 O(1)）⇒ ⇒ 拿它当判据**永远红**。**新** `benches/asr_family_speed.rs`：ASR 族**同机同音频**bench（同一进程、同一批 WAV：en 7.15s／zh 5.59s／ja 7.20s／ko 4.61s）⇒ ⇒ 出 p50/p95 与 **标准 RTF ＝ 推理耗时 ÷ 音频时长（越小越快；1.0 ＝ 实时）**。**报告可以只重出、不重测**（`NEURON_ASR_BENCH_REPORT_ONLY=1` ⇒ ⇒ 从已存的 JSON 读数重画 MD ⇒ ⇒ 报告与读数**不可能漂移**）⇒ ⇒ 报告措辞（口径／标题）改了**不必**重烧机器 ⇒ ⇒ 这一刀正是靠它把 RTF 那一行改对（**旧的那份 MD 写的是「音频时长 ÷ 耗时」，与它自己的数字相反** ⇒ ⇒ 读者会把整列读反 ⇒ ⇒ 而两份脚本各自都写反了这件事，只能靠**把口径写成同一句**来堵）。**新** `examples/cohere_asr_v2_feat_probe.rs`（导出原始／归一化 mel 网格与逐 bin std）。**改** `Cargo.toml`（candle 加 `dep:rustfft`；新 `[[bench]] asr_family_speed`；新 `[[example]] cohere_asr_v2_feat_probe`）。**改** `docs/reference/models.md`＋`docs/zh/reference/models.md`（ASR 表加一行 ＋ 写明**词级时间戳未实现**：上游要 CTC 头 ＋ 词边界头，`aux_ctc.*` **未实现**）。**新** `scripts/…`（在父仓）：上游金标生成器 ＋ dither 探针 ＋ 逐点对照工具 ＋ 两轴合并器。读数：`cargo test --offline --features candle --lib cohere_frontend` ⇒ **4 passed / 0 failed**；`cargo test --offline --features candle --test cohere_asr_v2_parity -- --ignored --nocapture` ⇒ **1 passed**（149.96 s）—— en 原始 log-mel 最大偏差 **1.907e-6**／归一化 2.027e-6／编码器前 8 值 **2.515e-4**，zh 分别 **1.907e-6 / 4.262e-6 / 6.979e-4**；两语种整句**逐字全等**（"The tribal chieftain called for the boy, and presented him with fifty pieces of gold."／"开放时间早上九点至下午五点。"）；**变异级✔**（把预加重改回递归 ⇒ ⇒ `cargo test --lib cohere_frontend` **恰好红 1**（`preemphasis_is_single_pass`）⇒ ⇒ 其余 3 条照绿 ⇒ ⇒ 复原后 sha256 **57A089F0E5002AA9B88F0A1BD2E53052909CF12145CDFD12D90BF20FEEF8235F** 与变异前逐字一致）。⚠️ **这一族在本仓的诚实边界**：**Qwen3-ASR 在 neuron 里走 llama.cpp**（`llamacpp` 那一档）⇒ ⇒ 本机**缺 libclang** ⇒ ⇒ 这条腿**编不出来** ⇒ ⇒ 它只在**参考栈**那一轴（transformers）⇒ ⇒ **后端不同，不可与轴 A 并排**；**NVIDIA Nemotron 3.5 Transcribe 30B-A4B**（fp16 权重约 60 GB）⇒ ⇒ **盘放不下 ⇒ ⇒ 未测**；**SenseVoice**（tract 那条腿）⇒ ⇒ 图优化在内存压力下过不去 ⇒ ⇒ **那一格没量到**（不许拿别的档位顶替）；**CUDA 档（neuron 自家腿）没测**（本刀只量了 CPU 档）⇒ ⇒ 本刀全部读数是**主机级**，**CI 没跑过**（未推远端）。) Updated 2026-12-10 (**安卓出包第二层 —— 而这一刀真正的收获：**「升上游一版」比「给宿主装 OpenSSL」更便宜，也比「砍掉一条引擎腿」更不伤产品** —— 用户逐字（「继续」）＋ 承上一刀（上一刀把安卓 `.so` 出包的真因量成三层，并给出两条候选治法：装 perl 走 `openssl/vendored`，**或者**把手机渠道的 `mistralrs` 那一档拿掉 ⇒ ⇒ 两条都**不最优**）。 改 `Cargo.toml`：**`litert-lm` 0.1 → 0.2**（真凶是它 —— 0.1.0 的 reqwest 声明漏写 `default-features = false` ⇒ ⇒ 一个人把 `reqwest/default` 拖进来 ⇒ ⇒ `default` 里带着 `default-tls` ⇒ ⇒ `native-tls` ⇒ ⇒ `openssl-sys` ⇒ ⇒ 安卓交叉编译必挂；**0.2.0／0.2.1 上游已修好那一行** ⇒ ⇒ 升版即断 ⇒ ⇒ 那两条候选治法**都不需要**了：不用装 perl，**也不必**砍掉 `mistralrs` 那一档（那违了「每个引擎都要进 Android 打包」那条裁决）⇒ ⇒ 产品级决定不必做）；**reqwest feature 显式列全**（`json`／`charset`／`http2`／`multipart`／`rustls-tls`／`stream`／`system-proxy`）—— 关掉 `default` 会**连带**掉 `charset`／`http2`／`system-proxy`（`default = ["default-tls", "charset", "http2", "system-proxy"]`）⇒ ⇒ 按家族口径显式写出来，不许蹭别人的 feature 合并 ⇒ ⇒ `system-proxy` = `hyper-util/client-proxy-system` ⇒ ⇒ 纯 Rust，**不拉 openssl** ⇒ ⇒ 安卓侧开着也安全）。 改 `Cargo.lock`：`litert-lm` 0.1.0 → 0.2.1（checksum 仍是 crates.io 原始 source ⇒ ⇒ 可移植）⇒ ⇒ **`native-tls`／`openssl-sys`／`openssl`／`hyper-tls`／`tokio-native-tls`／`vcpkg`／`foreign-types*` 七族从图里消失**。 API 兼容：`litert_lm::LitManager` 那三个调用点（`new()`／`pull(model, Option<&str>, Option<&str>)`／`run_completion(&str, &str)`）在 0.2.1 里**逐字相同** ⇒ ⇒ `src/llm/litert_runtime.rs` **一行没改**；`lit` 二进制仍钉 **v0.7.0**（逐字相同）⇒ ⇒ 模型白名单表也不用改。 读数：`cargo test --lib` **1257 passed / 0 failed / 16 ignored**（EXIT=0）；`cargo check --offline --lib --features litert` EXIT=**0**；`cargo tree --target aarch64-linux-android -i native-tls` ／ `-i openssl-sys` ⇒ ⇒ **"nothing to print"**（端脑与大脑两侧各验一次）⇒ ⇒ 那条线**不存在**，不是「被跳过」；桌面侧 `cargo tree -e features -i reqwest@0.12.28` ⇒ ⇒ `charset`／`http2`／`system-proxy` 三格**全部由本仓自己声明**。 ⚠ 真撞：`cargo tree` **不带 `-e features`** 的那棵树只说「谁依赖谁」⇒ ⇒ 上一刀据此把真凶记成了 `mistralrs-core` ⇒ ⇒ 而它**是干净的**（`default-features = false` ＋ `rustls-tls`）⇒ ⇒ **差一个 feature 名，整条因果就指错了人** ⇒ ⇒ 纪律：依赖图的真因必须问「**哪个 feature 被谁点亮**」；`hf-hub` 里那句 `reqwest?/default` 是**假线索**（它挂在**没被启用**的 `native-tls` feature 上 ⇒ ⇒ 没启用的那条边不是边）；上游修了就别打补丁（本地 patch ＝ 长期维护一份分叉）。 **新** `tests/android_openssl_gate.rs`：**那道墙有牙**（**5** 条 —— 每一条 reqwest 声明都不许带 `default`／feature 必须显式列全／本仓 lock 里不许再有 openssl 那一族／`litert-lm` 版本下限 ≥ 0.2／不许给安卓单开一段 reqwest）⇒ ⇒ **变异级✔**（去掉 `default-features = false` ⇒ ⇒ 恰红 2；把 `litert-lm` 降回 0.1 ⇒ ⇒ 恰红 2；两处均已复原 ⇒ ⇒ 5/0 回绿）。 承载级：安卓 `.so` **真编出来了**（仓里 `encephalon/scripts/build-android.ps1` ⇒ ⇒ EXIT=0 ⇒ ⇒ `libencephalon.so` **374.5 MB** ＋ 178 个 C++ 符号全在随包 libc++ 里 ＋ 16 个 JNI 符号在位 ⇒ ⇒ 第三层 MNN／llama.cpp 的 C++ 构建**也过了**）⇒ ⇒ 产物里 `OPENSSL_` 前缀符号 **4** 个**全是 WEAK UND** 且静态符号表里**一个都没定义** ⇒ ⇒ 真源是 `aws-lc`（`aws-lc-rs` ← `object_store` ← lance）⇒ ⇒ **与 openssl crate 无关**。 ⚠ 未做：`.so` **装进 APK ＋ 上真机**（本刀只到「编出来了」）⇒ ⇒ 记欠账；手机渠道的 Vulkan 那一腿（`mnn-vulkan`）仍没接通；llama.cpp 那一腿按用户裁决**回头在另一台 ubuntu 开发机打包**；本机 crates.io 的 CDN 不通（走 rsproxy 镜像 ＋ 手工补 `.crate`，sha256 与官方逐字相同）；本刀未提交、未推远端 ⇒ ⇒ CI 没跑 ⇒ ⇒ 全部读数是**主机级**。) Updated 2026-12-09 (**跨仓文档跟随升级 —— N3／N4／N5／N6／N7 ＋ llama.cpp 日期订正** —— 《跨仓关联项目文档待升级清单》里属于 neuron 的五条文档升级全部落盘 ⇒ ⇒ **只改文档：零行代码、零行判据**（本仓的判据脚本一个都没碰）：❶ **N3** 语种表补 th→`rec-thai`／el→`rec-greek`／te→`rec-telugu`／ta→`rec-tamil` 四行（en/zh 两版），并写明归一住在家族级 `synapse-languages`（只截主标签，**不做前缀匹配** —— 前缀匹配会把 `zhongwen` 判成中文、把 `engineering` 判成英文）；❷ **N4** 本条补「归一只有一份」＋ 跨仓闸 `shadow/scripts/check-language-vocabulary-cross-repo.mjs` 逐字比对 Rust ⇄ Dart（⇄ TS）的归一用例表；❸ **N5** 架构目录树注释补 `document_input`（五个输入面）＋ 写明对外只出 canonical 那一套（`document_input`→`pdf`，词表住在 `synapse-modalities`（synapse 提交 `c2cfab8`）⇒ ⇒ neuron／synapse／端脑共用一份）；❹ **N6** 三处语种说法统一到**代码那处**（`src/ocr/lang_route.rs` 的 `pack_for_language`，`src/ocr/lang_route.rs:33-49`）⇒ ⇒ 文档与台账各自点明真相源，并写明新增四包**按文字系统命名、上游却按语言码发布**（上游那一份是 `th_…` ＋ `ppocrv5_th_dict.txt`…… ⇒ ⇒ 按包名去 HF 找仓会 404；⚠️ **包内要摆的文件名是另一回事**，见下一条）；❺ **N7** `/v1/models` 的响应字段口径补齐（`input_modalities`／`input_modalities_source`（`"upstream"` 或 `null`）＋ 列表面与单模型面各一份字段表，并写明「空 ＝ 不知道，**不许**拿「文本模型」顶」）——⚠️ **那一版还写了 `documented_input_modalities`／`documented_input_modalities_doc` ⇒ ⇒ 复核判它是假绿 ⇒ ⇒ 已由后一笔撤回**（见下一条）。⚠️ **日期订正**：llama.cpp 后端与 mtmd 多模态**同在提交 `5318d3b`（2026-10-26）落地**（`git log --diff-filter=A -- src/llm/llamacpp_runtime.rs` 只有这一笔）⇒ ⇒ 本文件四处 `2026-10-15` 订正为 `2026-10-26`（Status 行／两个章节标题／一处交叉引用），顺带把 `llama-cpp-2` 的版本说法从「v0.1.159」改成 `Cargo.toml` 实际钉的 git rev `70cd1fd5`。读数：`cd docs && npm ci && npm run build`（vitepress 1.6.4）**EXIT=0**（构建产物逐字命中新写的四行语种表与两张响应字段表）；父仓 `check-language-vocabulary-cross-repo.mjs` **EXIT=0**（三头一致：语种 5 条／归一用例表 19 条／音色 locale 6 档）。⚠️ **本轮不做 N1／N2**（明确列为待办，未擅自处理）：**N1** 是承重缺陷 —— neuron 用 path dep 引 `../synapse/crates/modalities` 并调 `catalog_input_modalities`／`catalog_input_modalities_doc`，而这两个函数在 synapse **master（23ebf87）上还不存在** ⇒ ⇒ neuron 现在只能对着未提交代码编译 ⇒ ⇒ 修它必须等 synapse 那 5 项在飞改动先提交（否则会把兄弟在飞面带进本提交）；**N2**（模型卡真相第二轴）它描述的规则表正住在那 5 项未提交改动里 ⇒ ⇒ **等 N1 解除后再做** ⇒ ⇒ 本轮只以「**明确标注未上线**」的方式出现在文档里（**不进字段表**）。未做：lychee 链接检查**本轮未跑**（本机没装；CI 侧那一步 `fail: false` 非阻塞）；主检出的在飞改动（当前 18 项已改 ＋ 4 项未跟踪）**全程未碰** —— 本轮改动全在隔离工作树 `feat/auto-20261209-5dc7b74d`（⚠️ 兄弟会话也在改 `docs/reference/api.md`／`docs/zh/reference/api.md`，但改的是 Embeddings 段 ⇒ ⇒ 与本轮的 Models 段**不同 hunk**，合并不冲突）。) Updated 2026-12-09 (**N7 复核返工 —— 撤回「文档描述了还没提交的代码」那一处假绿** —— 独立复核判 `71f2f7e` 的 N7 没过：`/v1/models` 的字段表里写了 `documented_input_modalities`／`documented_input_modalities_doc`，而**这两列只活在主检出的未提交改动里**（`git log --all -S 'documented_input_modalities' -- src/` 全仓历史**零命中**；规则表在 synapse 侧还是未跟踪文件 `crates/modalities/src/input_modalities.rs`）⇒ ⇒ 文档描述了一个**没上线**的响应形状 ⇒ ⇒ 返工四刀：❶ 两版 api.md 的字段表**只留 `c0d6f94` 真有的列**（列表面 21 列／单模型面 12 列，各一份），「模型卡真相第二轴」**明确标成未上线**（含未来字段名供客户端准备，但**不在**已支持字段表里）⇒ ⇒ 与台账「N2 不进字段表」自洽；❷ `input_modalities_source` 的措辞改弱 —— 已提交代码里它是「数组非空 ⇒ `"upstream"`，空 ⇒ `null`」的**硬编码推导**，数组来自**静态能力目录** `capabilities::catalog::default_input_modalities()`（按 model id 查目录并归一），**不是**运行时引擎逐行上报；❸ **会误导实操的一处**：`docs/howto/ocr.md` §5 与 zh 同段原写「`rec-thai/` 装 `th_PP-OCRv5_mobile_rec_onnx` ＋ `ppocrv5_th_dict.txt`」，而已提交的加载器只认 `rec.prepped.onnx`／`rec.onnx`／`rec_infer.onnx` 与 `dict.txt`／`keys.txt`（`src/ocr/paddle_runtime.rs` 的 `discover_rec_packs`／`find_file`）⇒ ⇒ 照字面摆文件会打 `lacks a rec graph or dict; ignored` 并**静默丢包** ⇒ ⇒ 两段改成把「上游那一份叫什么」与「我们包里必须摆哪几个文件名」分开写，并补上「`scripts/fetch-bench-models.sh` 只抓默认 rec，**没有**任何脚本或清单列出那四个语言码包 ⇒ ⇒ 得自己摆」；❹ 本文件里指向 `docs/superpowers/specs/2026-10-15-minicpm-v-47-via-llamacpp-mtmd.md` 的引用**在任何分支都不存在**（`docs/superpowers/` 整体被 `.gitignore` 排除，库里只有四份已跟踪 spec）⇒ ⇒ 如实标「待补」。读数：`cd docs && npm ci && npm run build`（vitepress 1.6.4）**EXIT=0**；父仓 `check-language-vocabulary-cross-repo.mjs` **EXIT=0**；两版 api.md 的字段表**逐字对着 `git show c0d6f94:src/models/handlers.rs` 核过**。⚠️ **N1／N2 仍是待办**：N1 是承重缺陷（neuron 对 synapse 未提交的 `catalog_input_modalities`／`catalog_input_modalities_doc` 的 path dep）⇒ ⇒ 修它必须等 synapse 那 5 项在飞改动先提交；N2 现在只以「**明确标注未上线**」的方式出现在文档里 ⇒ ⇒ 真字段随那一刀出仓后再补。本笔**未碰**主检出的在飞改动、未碰 shadow 仓、**未 push**（`71f2f7e` 保留在历史里 ⇒ ⇒ 能看出改了什么）。) Updated 2026-12-09 (**加速工具的模式匹配 ＋ 实测选优 ＋ 落盘，注册路径真的吃它** —— 用户逐字：「最好neuron能自动进行加速工具的模式匹配比如qnn或者cuda 或者rcom 或者mtp如果成功就把配置保存下来」＋ 上一刀「把 benchmark 能力集成到 shadow，用户可以执行一遍 benchmark 自动选择最优方案」。 新 `src/accel/patterns.rs`：**模式匹配层**（七族 cuda／rocm／metal／vulkan／opencl／qnn／mtp 逐族点名；**机器侧**「这台机器真有吗」与 **build 侧**「这个 build 编了吗」是**两个事实、两个字段** ⇒ ⇒ 机器有而 build 没编 ⇒ ⇒ **两句都在**；探到了但第三方用不了 ⇒ ⇒ `Blocked`「在但走不通」（厂商内部 NPU 运行时那一族）；别名认口语拼写 `rcom`／`mps`／`mtp`，而 `npu` **认不出就是认不出** ⇒ ⇒ 不猜；**匹配上才落盘**，空匹配不写「空配置」；落盘 `~/.neuron/accel.json`，`NEURON_ACCEL_CONFIG` 可覆盖；**每次用之前重验 build 腿** ⇒ ⇒ 配置漂了长得像配置）。 新 `src/bench/selection.rs`：**实测选优**（一格实测带**真因**——跳过／失败不是「没有数据」而是「有原因」；读数落 `~/.neuron/bench.json` ⇒ ⇒ 跨进程复用；选优是**纯函数**；「没跑过」与「跑过但全失败」**两句话**）。 新 `src/bench/harness.rs`：**测量真源**（原来测量逻辑住在 bench binary 里 ⇒ ⇒ **服务进程里根本跑不了** ⇒ ⇒ 提到库里，bench binary 改用它 ⇒ ⇒ 报告里那一格与服务里那一格**不可能漂移**；顺带修掉一个真 bug：candle／mnn 是「按 id 在根下找」⇒ ⇒ 传模型目录本身会去找 `<模型目录>/<模型目录>` ⇒ ⇒ 传**上一级**才落得住）。 新 `src/accel/auto.rs`：**汇流层**（实测 ＞ 落盘 ＞ 启发式）。 改 `src/accel.rs`：`WeightFormat` 加 `Mnn` 一档（MNN 的权重格式原来落进 `Unknown` ⇒ ⇒ 「按权重格式选引擎」对 MNN 模型永远说「认不出来」⇒ ⇒ 而 MNN 是 neuron **唯一承载 Vulkan 的腿**）；新增 `resolve_strategy_with_hint`（**纯函数**，提示由调用方喂进来）⇒ ⇒ `plan_with` 在「用户没说话」那一格先查实测／落盘 ⇒ ⇒ 落盘的档位**整段替换**启发式的设备理由（不许「走 CPU」与「走 Vulkan」并存 ⇒ ⇒ 那是自相矛盾）⇒ ⇒ 而**用户显式指定的那一格永远压过它**。 改 `src/llm/mnn_runtime.rs`：`resolve_tier` 接**已落盘**的 MNN 加速档（`NEURON_MNN_DEVICE` ＞ 落盘 ＞ 设备档映射）。 新 `src/server/accel.rs`：**读面 ＋ 执行面**（`GET /v1/accel/match` 七族两半 ＋ 已落盘配置 ＋ 逐族人话；`GET /v1/accel/bench?model=` 读数 ＋ 选优结论；`POST /v1/accel/bench` **真跑一格并落盘**，重跑**替换**旧格）。 读数：`cargo test --lib` **1249 passed / 0 failed / 16 ignored**（新增 8 条判据：策略层 4 ＋ 读面 4；同批另有 patterns 10 条 ＋ selection 11 条）；`cargo check --bench backend_matrix` EXIT=0；**承载级**：`examples/accel_face_smoke` 真跑一格 ⇒ candle × cpu on `qwen2.5-0.5b` = **11.5–12.2 tok/s（TTFT 42 ms，总 2304 ms，load 2.6 s）** ⇒ ⇒ 选优从「没有实测读数」变成「**实测选出来的**」⇒ ⇒ 落盘 ⇒ ⇒ **重启后注册路径真的吃到它**（逐字：「设备：实测选出来的那一档：cpu（同一份读数，12.1 tok/s）」），而**没有实测读数的那一枚**（`qwen3-0.6b`）照旧走启发式 ⇒ ⇒ 没跑过的那枚**没有被冒充**；**变异级** 4 处（提示压过用户显式指定 ⇒ 恰红 1；「跑过但全失败」说成「没有实测读数」⇒ 恰红 1；读面 `matched` 写死 ⇒ 恰红 1；让 cuda 腿「永远存在」⇒ 恰红 1 —— 第四条判据**先被加承重**才判得住，原判据只查「两半都有话」，机器在而 build 没编时 build 侧说什么都不构成谎）。 ⚠ 未做：端脑那一侧**还没有** `/v1/accel/*` 的代理面（`telencephalon/src/api/neuron_public.rs` 是逐条路由）⇒ ⇒ shadow-mobile **打不到**这两条端点 ⇒ ⇒ 「用户跑一遍 benchmark」**服务侧通了、客户端侧还差一跳**；渠道表 `mobile-android` 的 `neuron_features` **不含 `mnn-vulkan`** ⇒ ⇒ 玄戒 O3 那台设备唯一真能用的加速通道（Vulkan）在手机渠道上**还没接通**（这一刀接通了主机侧）；`match_and_save()` 已写好但**没有人自动调它** ⇒ ⇒ 落盘那份配置得先有人跑一次匹配；MNN 的 opencl／npu 档**测不了**（设备档枚举是跨厂商的）⇒ ⇒ 不许假装测过；另两个 bench（`embedding_bench`／`model_bench`）**改动前就是红的**（兄弟在飞面：`EmbeddingRequest` 加字段、TTS `synthesize` 改签名）⇒ ⇒ **不代改**；本刀未提交、未推远端 ⇒ ⇒ CI 没跑 ⇒ ⇒ 全部读数是**主机级**。) Updated 2026-12-08 (**Android 基准快照的同步脚本接上了 schema v2 与原始证据面** —— shadow 侧把结构化数据的 schema 从 `shadow.neuron-android-data/1` 升到 `/2`（**enum：v1 与 v2 都合法**，v1＝没有证据面，v2＝run.json 多一份 `evidence` 清单 ＋ 每格多 `evidence_refs`），那一笔在 shadow 分支 `feat/auto-20261208-d4f4ab58`（commit e1970997，**尚未合进 master、也未 push**）⇒ ⇒ neuron 侧 `scripts/sync-android-benchmark-snapshot.mjs` 原来把 `EXPECTED_SCHEMA` 钉死 `/1`，v2 快照会被它判红 ⇒ ⇒ 本刀改两处：❶ `EXPECTED_SCHEMA` 改成**白名单** `{1,2}`（`KNOWN_DATA_SCHEMA_VERSIONS`，对标 shadow 侧同名常量）⇒ ⇒ **升版不许把已提交的旧快照判死**；❷ 同步时把 run 目录里的 **evidence/ 整棵树一起搬进快照**（原来只搬 run.json ＋ cells.jsonl ⇒ ⇒ run.json 记的证据相对路径在快照里**全部悬空**）⇒ ⇒ 搬完**逐件核对**（存在 ＋ 字节数 ＋ sha256，与 shadow 侧证据面同口径）⇒ ⇒ 拷坏一件当场判红，不许「搬完就算」。另：`index.json` 的顶层 `schema_version` 改成索引自己的版本 `shadow.neuron-android-index/1`（索引横跨 v1/v2 两种数据版本 ⇒ ⇒ 单一版本号表达不了；各 run 的数据版本记在 `runs[].schema_version`）。读数：同步 `20261208-evidence-mnn-tiers`（20 件原始证据：dumpsys gpu 全文／/proc/stat 两次快照／kgsl gpubusy 采样序列／proc_status）⇒ EXIT=0，证据面 20 件逐件核对通过；shadow 侧权威数据闸（v2 那份，脚本在 shadow 分支上）对**neuron 仓里的快照副本**判 EXIT=0（`20261207-rust-rerun-v6` 13 格／`20261208-mnn-rerun-v12` 4 格／`20261208-evidence-mnn-tiers` 2 格）⇒ ⇒ **旧 v1 快照没被判死**；**变异级✔**（把快照副本的 evidence/ 去掉 ⇒ ⇒ 闸当场红在「证据的文件不存在」20 条；把其中一件的字节改一个字 ⇒ ⇒ 闸红在「字节数对不上／sha256 对不上」）⇒ ⇒ 闸读的是**快照里**那份证据、不是源目录，这一格真承重；`node --check` EXIT=0；`cd docs && npm run build` EXIT=0，页面九个筛选维度（platform／channel／model／backend／accel／quantization／dtype／availability／correctness.verdict）在四个 run 上**逐维度实跑**都分得出不同行集。⚠️ 口径提醒：shadow **master** 上那份闸仍是 v1-only（schema const `/1`）⇒ ⇒ 对 v2 快照**必然**判红 ⇒ ⇒ 判 v2 要用分支上那份闸（v2 的 schema ＋ 证据面检查在 `feat/auto-20261208-d4f4ab58`）；本刀**没有**为了让 master 那份闸变绿去放宽 shadow 侧的判据（那是 shadow 仓那一笔的事）。未做：证据随分支合进 shadow master 后要不要**再同步一次**（快照自带出处与证据 ⇒ ⇒ 合分支不改变快照内容，但索引的出处字段会指向旧 commit）；evidence 目录对仓容量的影响（本 run 20 件 ≈ 100 KB 量级，随每次真机跑测线性增长 ⇒ ⇒ 长期要么定期归档要么只留摘要）。) Updated 2026-12-06 (**流式在 f16 权重下空流 —— V100 真机撞出来并修掉** —— 真机读数（2×V100-SXM2-16GB，单卡，qwen3-0.6b，`NEURON_DEVICE=nvidia` ＋ `NEURON_LLM_DTYPE=f16`，CUDA 12.8 构建）：**decode 44.21 tok/s（三轮中位，64 tokens），TTFT 0.158s**；非流式同一请求也出答案。两个模型 qwen3-0.6b 与 3090 上的 43.8 tok/s 基本一致。⚠ 这条读数是**非流式**先通的：流式在 f16 权重下**整条流是空的**，日志一句 `[candle chat_stream] read prompt logits: unexpected dtype, expected: F32, got: F16` —— 根因：`forward` 的 logits dtype **跟着权重走**，而两个流式读点直接 `to_vec1::<f32>()`；非流式那条路不经过 `to_vec1` 所以看不出来。修法：新增 `logits_row_to_f32`（`to_dtype(F32)` 再读），两个流式读点共用；判据 `test_logits_row_is_readable_when_the_weights_are_f16` 钉住「f16 行不转读不出来、转了数值不漂」两件事（CPU 上就能跑，不需要 GPU）。读数：`cargo test --lib` **1055 passed / 0 failed / 16 ignored**；`cargo build --features cuda --example neuron_server` EXIT=0；V100 真机流式三轮 44.04–44.34 tok/s。未做：bf16 路径（V100 上不可用）；多卡/张量并行（candle 腿没有）；长上下文与并发读数。注：跑之前按用户确认停掉了 `strata launch` 的 v100-q2_0（两张卡各 ~15 GiB），跑完保持停止，用户要用时 `strata launch` 重新拉起即可。) Updated 2026-12-06 (**CUDA 构建在本机走通；V100 上的实跑被 Strata 服务占满显存挡住** —— 先说结论：`cargo check --features cuda --lib` EXIT=0、`cargo build --features cuda --example neuron_server` EXIT=0，服务起得来、`device=Nvidia` 注册成功、按 `NEURON_LLM_DTYPE=f16` 走到加载；**第一条请求 OOM**，原因是那会儿两张 V100 各被一个 `strata --serve`（用户自己 01:09 起的 Q2_0 预设）占着 ~15 GiB，neuron 只拿到 310 MiB ⇒ ⇒ `build Qwen3/3.5: DriverError(CUDA_ERROR_OUT_OF_MEMORY)`。**这是环境冲突，不是代码问题**，实跑读数还欠着。构建链的两个硬坑（可复现）：① pip 的 `nvidia-cuda-nvcc-cu12` 轮子**只带 ptxas、不带 nvcc**，nvcc 要从 `conda.anaconda.org/nvidia` 装 `cuda-nvcc=12.8`（12.8.93）；② **CUDA 12.8 的 nvcc 解析不了 GCC 15 的 libstdc++**（`<type_traits>` 的 `__is_pointer` 报错），`-allow-unsupported-compiler` 不解决 ⇒ ⇒ 必须 `NVCC_CCBIN` 指到 GCC 13/14（本机装的是 conda-forge `gxx_linux-64=13` → 13.4.0）。顺带证实：`candle-kernels` 自己按检测到的计算能力在 sm<80 时定义 `NO_BF16_KERNEL`，与本刀的门禁方向一致。文档：engines.md（en/zh）在 GPU acceleration 下加了这两条构建注记。未做：V100 上的真实推理读数（等显存让开）。) Updated 2026-12-06 (**按卡判的两条硬门槛：V100／Volta 上 bf16 与 FlashAttention 都不存在** —— 仓里此前**从不读「这张卡是第几代」**（全仓 grep 不到任何计算能力判断）⇒ ⇒ 策略会放行一个「装得下、算不出来」的 bf16 档（Volta 没有 bf16 的 matmul，CUDA 的 bf16 从 sm80 起），而「FA 可用」在 sm70 上是假话（candle 的 FA 内核对 sm80 以下没有实现，FA1 也只到 sm75）。`HostCapabilities.compute_cap: Option<ComputeCapability>` ＋ `detect_compute_capability()`：走 `nvidia-smi --query-gpu=index,compute_cap`（**不编 `cuda` 也能问** —— 卡的代是机器的事实，与 build 编了什么无关；**多卡取最低** —— 物理序号 ≠ CUDA 序号，取第一张会读错卡，取最低只可能偏保守），`None` ＝ **没测到** ⇒ 两条门槛不生效（与显存同一条纪律：测不到就说测不到，不许猜）。`DtypePrereq::DeviceCapability` ＋ `dtype_prereq_for_arch` / `dtype_runnable_for_arch` 增加 `compute_cap` 形参：bf16 ＋ CUDA ＋ cc<8.0 ⇒ 跑不起来（策略层与 candle 腿 load 期读**同一个函数**；candle 腿的拒载文案改成按卡说：`dtype_prereq_why_for`）。`resolve_strategy` 的「2 字节那一档」从写死的 bf16 改成**按卡选**（`two_byte`：Ampere ⇒ bf16，Volta ⇒ f16），f32 装不下时的自动降级、建议、理由都跟着它（`half_fallback_note` 照实说 f16 不是 bf16 的逐位复制）；`flash_attn_available` 增加 `fa_cc_ok`（sm80 起），用户要 FA 时缺项里点「这张卡低于 8.0」。探针 `examples/accel_plan_probe.rs` 增印 `compute_cap`。文档：engines.md（en/zh 新增「GPU 代数」一节）、env-vars.md（en/zh 的 `NEURON_LLM_DTYPE` 各加一句 V100 用 f16）、accel.rs 模块文档第六条。真机读数（本机 2×V100-SXM2-16GB，未编 `cuda` 的默认 build）：`examples/accel_plan_probe` 打出 `machine_device = cuda` / `vram_bytes = 16.00 GiB`（nvidia-smi）/ **`compute_cap = 7.0`** —— 新那条检测腿在真机上真的读到了 Volta（探针整体 EXIT=2，因为 `~/.neuron/models/llm/qwen2.5-0.5b` 不在）。读数：`cargo check --lib` EXIT=0；`cargo test --lib` **1054 passed / 0 failed / 16 ignored**（默认 features）；`cargo test --lib -- accel::` 83 passed；新增 6 条判据（解析取最低、代数门槛 7.0/7.5/8.0/8.6/9.0、同一个 bf16 档换卡换答案、V100 上「f32 装不下」必须落 f16、V100 上 FA 永不可用且理由点名、显式要 bf16 被拒且理由点名卡）。既有判据 `test_explicit_flash_attn_request_names_the_missing_dtype_knob` 的期望从 `=bf16` 改成 `=f16`（F16 全卡通用；bf16 在 V100 上跑不了 —— 那句提示不许只给 bf16）。未做：本机编不了 `--features cuda`（无 nvcc／libcuda）⇒ ⇒ **真机 CUDA 路径没跑**（判据都是纯函数级）；`compute_cap` 的 CUDA-driver 直读没实现（只走 nvidia-smi）；混合代卡的保守性钉在解析层，没在真机上验。 Updated 2026-12-06 (**支持的模型变成一个枚举，下载地址跟着模型走** —— `src/models/supported.rs` 的 `SupportedModel`：一模型一变体、44 个变体（41 个可下载 ＋ 3 个仅运行时），从 crate 根导出（`neuron_lib::SupportedModel`），带 `id()` / `engine()` / `engine_impl()` / `sources()` / `families()` / `capabilities()` / `input_modalities()` / `parse()` / `ALL` / `DEFAULT`，`#[non_exhaustive]`（变体名跟着模型 id 走，组织前缀保留成第一段；`#[allow(non_camel_case_types)]` 是故意的）。下载地址从「同源就复制一行」（51 行 / 41 个模型）整理成「一模型一条 ＋ 有序 `ModelSource`」：`SOURCE_PRIORITY` = modelscope → hf-mirror → huggingface，`hf-mirror` **不再手写**，由 `Catalog::sources_of` 按每条 `huggingface` 地址派生（且只在该源已注册时派生）。`Catalog` 改为从枚举生成 —— `supported()` / `sources_of()` / `entries()`，`supported` 字段去掉。`/v1/models` 的地址集合**逐字节不变**：41 个条目 / 87 条地址，脚本三方核对（旧表原文按旧 `entries()` 规则推导 == 新测试里的 `EXPECTED` 对照表 == 枚举声明），并当场抓出两处手抄错误（`yolo11n.pt` 被抄成 `yolov11n.pt`）。新判据：枚举 ↔ `default_capabilities()` 双向一致（`test_capability_and_download_catalogs_agree`，两处都改才绿）、每模型地址同仓且一源一址按优先级、没地址的必须带 `runtime_only_reason`、地址里的源必须在默认 `SourceRegistry` 里注册、`/v1/models` 每条地址集合与旧表对照。文档：models.md（en/zh，新增「在 Rust 里引用模型」一节）、multi-source-registry、architecture、server-state、AGENTS.md 的事实性描述；顺手订正几处与代码矛盾的说法（Mage-VL 的模型卡写 image+video 而这条实现只吃文本＋图片、zh 页那行过期的 jina「运行时移植未完成」、`/v1/models` 的 id 前缀写法、源地址示例的字段名）。读数：`cargo check --lib` EXIT=0；`cargo test --lib` **1048 passed / 0 failed / 16 ignored**（39.48s，默认 features，Rust 1.100.1）。未做：`cargo check --all-targets` 在**改动前**就是红的（`examples/face_*_probe.rs` / `examples/_probe_raw_tokens.rs` 在默认 features 下引用 `tract_onnx` / `mistralrs`，Cargo.toml 没给它们 `required-features`——与这一刀无关，未修）；没跑其它 feature 组合（本机缺 `--features mistralrs`/`llamacpp` 需要的工具链依赖）；`/v1/models` 的逐字节对照是地址集合这一面的脚本核对，**没有起服务抓 HTTP**。). Updated 2026-11-20 (**the host-level half of the sharing invariant is now pinned** — the 2026-11-19 cut fixed imagegen's `resources` tracker, but its pin measured the *registry* level: a hand-made `registry.clone()` must share the quota. The real host does something else: `ServerState::new` clones the registry **once more** into the dynamic-registration lock (`imagegen_registry_lock`, `src/server/state.rs:943`) while the handlers read a different copy (`imagegen_registry`), and `register_model`'s imagegen arm (`:1247`) charges the lock's copy. If that line ever stops being a clone and starts being a fresh `ImageGenRuntimeRegistry::new(...)`, the two sides get independent budgets — the dynamic registration's charge lands on the lock's tracker, the handler's tracker never sees it — overselling again — while the registry-level pin stays **green**, because it only measures a hand-made clone: the failure that looks like success, one layer up. The new pin `test_server_state_imagegen_registration_charges_the_shared_budget` measures the host path itself: register 8 GB through `ServerState::register_model` (which lands on the lock's copy), then demand 9 GB from `state.imagegen_registry` — 8 + 9 > 16 must be refused with `InsufficientResources`, while two independent budgets would grant it. It uses the `mock` engine (`ImageGenImpl::parse` accepts it in test builds) ⇒ ⇒ it needs **no candle feature** ⇒ ⇒ every build that compiles pins it. Readings: `cargo test --offline --lib registry_sharing` **12/12** (default features) and **7/7** (`--no-default-features`; 515 tests in that build); mutation — turn the host's clone into a fresh registry — yields **exactly 2 reds** under default features (this pin + the pre-existing `test_dynamic_registration_reaches_the_handler_registry`, the `registered`-side twin) and **exactly 1 red** under `--no-default-features` (this pin alone), while the registry-level pin stays green in both — that is exactly the gap this cut closes; restore is sha256-identical (`416E0F03…`), re-run green **12/12**. Full `cargo test --offline --lib` **835 passed / 0 failed** (16 ignored, 48.64s). One earlier full run showed a single red that did not reproduce (the failing test's name was not captured — the command kept only the last four lines — so it is logged here as open, not attributed; the sibling's in-flight `tts/ming3` edits are the plausible but unproven cause). Also checked while here: all ten `*_registry_lock`s in `src/server/state.rs` are clones (chronos2/llm/tts/asr/rerank/embedding/vision/ocr/decision/imagegen), so this host-level gap is not repeated elsewhere. Judgement debt: the other nine registries still have neither a registry-level nor a host-level `resources` pin — their behavior is already correct and this cut does not widen into them; the live-server probe of dynamic-registration accounting was still not run — the invariant is pinned at the registry layer and at the host layer.Updated 2026-11-19 (**imagegen's resource tracker now shared across clones** — the family's last state still rebuilt on `Clone`: since the 2026-10-31 cut every registry shares `registered` via `Arc<Mutex<Vec<_>>>` and every registry's `resources` tracker is shared via `Arc<Mutex<ResourceTracker>>` — except `ImageGenRuntimeRegistry`'s — it stayed a plain `Mutex<ResourceTracker>` whose `Clone` impl built a fresh `Mutex::new(ResourceTracker::default())`, i.e. a full untouched budget on every clone, so a dynamically-registered engine's quota was charged against the clone's tracker while the original never saw it (registration visible, consumption invisible — failure looking like success; named as its own follow-up by the parent repo's U+380B ledger entry, the chronos2 cut). Fixed the family way in `src/imagegen/registry.rs`: the field is `Arc<Mutex<ResourceTracker>>` (:32), `Clone` does `self.resources.clone()` (:40), `new()` wraps once in `Arc::new` (:80); nothing else moved. All ten registries (the nine of 2026-10-31 plus `chronos2`, which was born shared) now share both lists. The new pin `test_imagegen_registry_clone_shares_its_resources` is behavioral, not `Arc::ptr_eq`, so a compiling mutation still trips it: the original consumes 8 GB of the default 16_000_000_000 CPU budget (`ImageGenImpl::Mock`, `#[cfg(test)]`, no candle feature needed), then the clone demands 9 GB — 17 GB > 16 GB must refuse with `InsufficientResources`, while a clone-local fresh tracker would grant it silently; the budget defaults themselves are pinned by `config.rs`'s test. Readings: `cargo check --offline --lib` EXIT=0; `registry_sharing` **11/11** (the new test is the 11th); mutation — revert the `Clone` impl to rebuild — yields **exactly 1 red** (this test alone), restore is sha256-identical, re-run green **2/2**; full `cargo test --offline --lib` **834 passed / 0 failed** (16 ignored, 101.69s — re-measured on the committed tree after the sibling's 5dc6d56 landed). Judgement debt registered, not widened in this cut: the other nine registries' sharing tests still pin only `registered`, not `resources` (behavior already correct there); the live-server probe of dynamic-registration accounting was not run — the invariant is pinned at the registry layer, and at the host layer since 2026-11-20. Updated 2026-11-18 (**local-model download repaired end-to-end** — four walls each fixed at its own layer: (1) **shared resumable download** — new `src/models/resumable.rs` (`fetch_file_resumable`: Range resume + streaming-to-disk + retry budget; treats `200 + Content-Range` as sliced — that is ModelScope's CDN shape, probed 2026-11-18; the ModelScope source stops one-shotting whole files via `resp.bytes()` and the HuggingFace source delegates to the shared implementation — one rule, one implementation); (2) **failure keeps partials** — the puller no longer `remove_dir_all`s the destination on failure (same discipline as cancel), so the byte-exact file skip + Range resume make retries continue instead of restarting; (3) **domestic source default** — catalog merge sorts sources `modelscope < hf-mirror < huggingface` and `default_repo` follows the primary source, so a client pulling `entry.default_repo` lands on ModelScope instead of a blocked hf.co (ModelScope API + Range both probed live); (4) **lazy registration** — `LlmRuntimeRegistry::runtime_for`'s miss path scans `model_dirs/llm/<id>/model.safetensors` and registers a candle engine in place (`try_register_downloaded`), so a pulled model is servable without an app restart; (5) **legacy library** — `LEGACY_MODEL_IDS` (qwen2.5 family, llama-3-8b, phi-3-mini, chatglm-3-6b, mistral-7b, yolov8n/s) marks superseded generations `recommended: false` (exposed on `/v1/models`), still downloadable; (6) **host-provided model dir** — `NeuronConfig::with_model_dirs` (**replaces** the whole list: `Registry::root()` takes the first root, appending would never win) for the embedded path where Android has no `$HOME` and cwd `/` is unwritable. Readings: `cargo test --lib models::` **76/76** (incl. two real-socket tests: 200+Content-Range must append, 200-without must truncate), `llm::registry` **10/10** (incl. miss-path no longer reporting ModelNotRegistered), `config::` **53/53**. Prior 2026-11-02 (**EmbeddingGemma 2 text-embedding capability landed** — the first non-BERT embedding family: `gemma2` engine + `NEURON_EMBEDDING_RUNTIME=gemma2` serves `google/embeddinggemma-2` (Apache-2.0, 768-d MRL) through a vendored bidirectional Gemma tower with per-layer embeddings, verified element-wise against the upstream transformers implementation at relative error 5.6e-7 (see the "EmbeddingGemma 2 (loadable)" section); prior 2026-10-31: **the capability registries now share their state across clones** — `ServerState` clones each registry twice (handler `Arc` + registration lock) and `registered` was a plain `Vec`, so a runtime-registered model never reached the handler ("ModelNotRegistered"); all nine registries fixed and pinned by `src/imagegen/registry_sharing_test.rs`; **764 lib tests** default / **859 with `tract,voxcpm,ocr`**). Updated 2026-10-30 (**MOSS-Image text-to-image capability landed** — the first image-generation capability: `imagegen` + `POST /v1/images/generations`, serving OpenMOSS MOSS-Image natively on candle with the DiT, the Qwen3.5 hybrid-GDN text encoder and the FLUX.2 decoder all vendored; prior 2026-10-26: **VoxCPM2 GPU backend landed** — `--features voxcpm-cuda` + `NEURON_DEVICE=nvidia` runs the 2B model on an NVIDIA GPU through burn's CubeCL CUDA backend in f16; five latent dtype assumptions the f32 path hid were fixed; the CPU stays the default because VoxCPM2's per-patch decode measured ~6× *slower* on an RTX 3090 than on a 12-core CPU; **701 lib tests** default / **734 with `--features voxcpm`** / **735 with `--features voxcpm-cuda`** / **761 with `--features tract`** / **741 with `--features ort`** (all re-measured 2026-10-27 after the RustSec dependency patches); prior 2026-10-25: **TTS model-level streaming landed** — `POST /v1/audio/speech/stream`, VoxCPM2 decodes each latent patch as the model emits it; verified bit-comparable against the full decode on the real `audiovae.pth`; four real-checkpoint load bugs fixed — pth wrapper, VAE module-tree paths, burn-store contiguous index remapping, RoPE head dim — plus the TTS default-shortcut startup panic; prior 2026-10-26: **llama.cpp backend landed** (commit `5318d3b` — 此前记成 2026-10-15 是错的) — `NEURON_LLM_RUNTIME=llamacpp`, gated by the `llamacpp` Cargo feature, see the "Llama.cpp (loadable)" section; **681 lib tests** default as of 2026-10-15; prior 2026-10-09 baseline: post-OCR capability (PP-OCR), **679 lib tests** default / **739 with `--features tract`** / **715 with `--features ort`** / **750 with `tract,ort`**; prior 2026-09-27 baseline: post-candle 0.11 upgrade per `huggingface/candle.git#aebc405`; post-`f643c1c` LLM auto-registration + USERPROFILE fallback on Windows GUI processes; **VoxCPM2 (2B/48 kHz) local inference landed** — `NEURON_TTS_RUNTIME=voxcpm2`, direct checkpoint load, see the "VoxCPM2 (loadable)" section; **model scheduler landed** — bounded-memory LLM swap queue behind `/v1/chat/completions` + `/v1/messages`, see the "Model scheduler" bullet and `docs/superpowers/specs/2026-09-29-model-scheduler.md`; GitHub Pages CI now base-URL-configured + adds a `lychee` link-check job; prior 2026-09-25 baseline: post-rename `neure → neuron` per commit `e3d2c41` (2026-09-21); `AppState::register_engine` capability per `bccef7c`; earlier 2026-07-19 baseline: license switch + Shadow decoupling).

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
