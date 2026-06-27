# Water IME — 用户指南

## 什么是 Water IME？

Water IME 是一个用 Rust 编写的输入法引擎库。它提供了一个跨平台的 IME 引擎，采用流水线架构——输入方案完全通过 TOML 文件配置，前端通过简单的 `process_key()` 接口进行通信。

当前处于**第一阶段**：框架、拼音输入方案和 CLI 测试工具已完成。

---

## 快速开始

```bash
# 构建所有 crate
cargo build

# 运行测试
cargo test

# 使用示例配置运行交互式 CLI
cargo run -p wim-cli -- ./wim-config
```

CLI 示例会话：

```
Water IME CLI (config: ./wim-config)
Type .help for help
ni
composing: ni  [ ▶你◀ 尼 妮 拟 ]
hao
composing: nihao  [ ▶你好◀ ]
1
▶ 你好
```

---

## CLI 使用说明 (`wim-cli`)

### 启动

```bash
cargo run -p wim-cli [配置目录]
```

如果未指定配置目录，默认使用 `~/.config/wim/`。

### 交互命令

| 输入 | 操作 |
|------|------|
| `a`–`z` | 追加到输入缓冲区（拼音输入）。大写字母自动转为小写。 |
| `<space>` | 选中高亮候选项，或直接上屏当前输入 |
| `<backspace>` | 删除输入缓冲区最后一个字符 |
| `<enter>` | 直接上屏当前输入 |
| `<number>` (1–9) | 按 1-based 索引选择候选项 |
| `.quit` / `.q` | 退出 CLI |
| `.help` | 显示帮助信息 |
| `.ascii` | 切换 ASCII 模式（模拟 F1 键——在中英文方案之间切换） |
| *(空行)* | 上屏当前输入（发送 Enter 键） |

---

## 配置目录结构

配置文件位于配置目录下（默认 `~/.config/wim/`）：

```
~/.config/wim/
├── default.toml                     # 全局配置
└── schemas/<方案ID>/
    ├── schema.toml                  # 方案定义
    └── <词典文件>.toml              # 词典数据
```

### `default.toml` 配置项

| 字段 | 类型 | 说明 |
|------|------|------|
| `default_schema` | 可选字符串 | 默认激活的方案 ID（例如 `"pinyin"`） |
| `toggle_key` | 可选字符串 | 切换默认方案和回显方案的按键。默认值：`"F1"` |
| `schema_list` | 可选数组 | 显式列出可用方案（替代目录扫描） |

**`toggle_key` 支持的值：**

- 功能键：`F1`–`F24`
- 命名键：`Shift`、`Control`/`Ctrl`、`Alt`、`Super`、`Enter`、`Escape`/`Esc`、
  `BackSpace`/`Backspace`、`Tab`、`Space`、`Left`、`Right`、`Up`、`Down`、
  `PageUp`/`PageDown`、`Home`、`End`、`Delete`
- 数字小键盘：`Number0`–`Number9`
- 单个可打印字符：`"a"`、`","`、`"1"` 等
- 原始扫描码（十进制数字，32–255）

示例：

```toml
default_schema = "pinyin"
toggle_key = "F2"
```

---

## 方案格式

方案文件位于 `schemas/<ID>/schema.toml`，定义一种输入方案：

```toml
[meta]
schema_id = "pinyin"           # 唯一 ID（必须与目录名一致）
name = "拼音输入"               # 人类可读的显示名称
version = "0.1.0"               # 可选的版本号

[engine]
processors = ["ascii_composer", "key_binder"]
segmentors = ["pinyin_segmentor"]
translators = ["pinyin_translator"]

[switches]
ascii_mode = { options = ["中文", "西文"], reset = 0 }

[translator.pinyin_translator]
dict = "pinyin.dict.toml"
initial_quality = 1.0
```

### 已注册的组件

**处理器**（先胜制——第一个返回非 PassThrough 的处理器获胜）：

| 名称 | 说明 |
|------|------|
| `ascii_composer` | 在方案内切换中/英文模式。ASCII 模式下可打印字符直接上屏。 |
| `echo` | 直接上屏所有可打印 ASCII 字符（内建回显方案使用）。 |
| `key_binder` | 处理 Space（选择/上屏）、BackSpace（删除字符）、Enter（上屏）、Escape（清除）、数字 1-9（选择候选项）。 |

**分词器**（所有结果聚合）：

| 名称 | 说明 |
|------|------|
| `pinyin_segmentor` | 贪心最长匹配的拼音音节切分（约 410 个有效音节，每音节最长 6 字符）。 |

**翻译器**（所有结果聚合）：

| 名称 | 说明 |
|------|------|
| `pinyin_translator` | 在 TrieDict 词典中查询拼音对应的汉字，可通过 `[translator.pinyin_translator]` 配置。 |

---

## 词典格式

词典支持 TOML `[[entry]]` 格式（也支持 TSV 格式）：

```toml
[[entry]]
code = "ni"
text = "你"
weight = 100.0

[[entry]]
code = "ni"
text = "尼"
weight = 80.0

[[entry]]
code = "hao"
text = "好"
weight = 100.0
```

### TSV 格式

字段以制表符分隔（`code<tab>text<tab>weight`）。以 `#` 开头的行是注释。

```
ni	你	100.0
ni	尼	80.0
```

### 候选项排序

候选项按以下规则排序：
1. 质量值（权重高的优先）
2. 权重相同时用户词条优先

当候选项被上屏时，翻译器会将其记录到内存中的用户词典（权重 0.5，额外 +1.0 质量加成）。

---

## 创建自定义方案

1. 在 `schemas/` 下创建一个以你的方案 ID 命名的目录：

```
~/.config/wim/schemas/my_schema/schema.toml
```

2. 编写 `schema.toml`，配置所需的组件。

3. 创建翻译器配置中引用的词典文件。

4. 在 `default.toml` 中设置 `default_schema = "my_schema"`。

5. 运行 CLI 测试：

```bash
cargo run -p wim-cli
```

---

## 架构概述

```
KeyEvent
   │
   ├─ 引擎级别切换检查（F1 切换方案）
   │
   ├─ 处理器链（先胜制）
   │   ├─ AsciiComposer
   │   └─ KeyBinder
   │
   ├─ 如果 PassThrough 且按键是 ASCII 字母：
   │   └─ 转为小写后追加到输入缓冲区
   │
   ├─ 分词器链（所有结果聚合）
   │   └─ PinyinSegmentor
   │
   ├─ 翻译器链（所有结果聚合）
   │   └─ PinyinTranslator（TrieDict 查询）
   │
   ├─ sort_candidates() 排序
   │
   └─ EngineOutput: Composing / Committed / Passthrough
```

### 内建回显方案

引擎始终包含一个内建的回显方案（`builtin_echo`），它会将所有可打印的 ASCII 字符直接上屏。当用户没有配置任何方案时，此方案作为回退方案；它也是切换键切换到的"英文模式"。

---

## 项目结构

```
crates/
├── wim-core/      # 引擎库（流水线、组件、配置、词典）
├── wim-sys/       # C API 存根（尚未实现）
└── wim-cli/       # 交互式 CLI 测试工具
```

详见 [DESIGN.md](DESIGN.md)（架构设计理念）和 [STRUCTURE.md](STRUCTURE.md)（详细模块结构）。
