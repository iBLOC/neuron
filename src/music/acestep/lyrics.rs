//! ACE-Step 歌词链路：**分词（中文拼音转写 → 清洗 → BPE）＋ Conformer 歌词编码器**。
//!
//! 本文件是上游 ace_step 仓这两段代码的 Rust（candle）逐字移植：
//!   * models/lyrics_utils/lyric_tokenizer.py
//!       VoiceBpeTokenizer.encode / preprocess_text / multilingual_cleaners /
//!       chinese_transliterate / expand_symbols_multilingual /
//!       expand_abbreviations_multilingual / expand_numbers_multilingual
//!   * models/lyrics_utils/zh_num2words.py
//!       TextNorm（= multilingual_cleaners 在 zh 下的数字展开）
//!   * models/lyrics_utils/lyric_encoder.py
//!       ConformerEncoder / ConformerEncoderLayer /
//!       RelPositionMultiHeadedAttention / EspnetRelPositionalEncoding
//!
//! ## 数据来源（全部离线生成，脚本见 scripts/gen-acestep-lyric-data.py）
//!   * data/pinyin_phrase.txt / data/pinyin_char.txt
//!       pypinyin 0.55.0 的 phrases_dict.json / pinyin_dict.json，
//!       逐条用上游同款调用（Style.TONE3, heteronym=False,
//!       neutral_tone_with_five=True）转成**拼接好的**TONE3 串。
//!   * data/lyric_bpe.txt
//!       上游官方 vocab.json（tokenizers 库格式）的词表 + merge 排名 + added tokens。
//!
//! ## 与上游的**有记录偏离**（只有这一条）
//!   * 语种判定：上游 pipeline_ace_step.py:426-436 用 py3langid 判每行的语种；
//!     本仓**不引入 langid 模型**，改用确定性启发式
//!     「行内含 CJK 汉字 ⇒ zh，否则 en」（见 tokenize_lyrics）。
//!     其余口径（结构标签行按 en 编码、空行加 [2]、整首以 [261] 开头）与上游逐字一致。
//!
//! ## 数值口径
//!   * 全链路 **F32**（权重用 Weights::tf32 取）。
//!   * 上游 PyTorch 与 candle 的算子次序不同 ⇒ hidden states 有 1e-5 量级的浮点漂移，
//!     判据口径是**相对误差**。

use std::collections::HashMap;

use candle::{DType, Device, Result, Tensor};

use super::ops;
use super::weights::Weights;

// =========================================================================== //
// 迷你正则引擎（**手写**，不许引入 regex crate）
// =========================================================================== //
//
// 为什么需要：上游 zh_num2words.py 与 lyric_tokenizer.py 的清洗口径是**正则**
// （\D+(...年)?(...月)?、\b%s\.、([0-9]+)(st|nd|rd|th) …）。
// 要逐字复刻就必须有一个语义一致的正则引擎；而本仓**不许新增第三方 crate**
// ⇒ 这里手写一个**回溯式**引擎，语义对齐 Python re：
//
//   * 贪婪/懒惰量词、捕获组编号、leftmost-first（不是 POSIX leftmost-longest）
//   * 点号 **不**匹配换行（无 DOTALL）
//   * ^ 只匹配位置 0；$ 匹配串尾**或**串尾前的一个换行（Python 语义）
//   * \d = Unicode 十进制数字，\w = 字母数字 + 下划线，\s = Python re 的空白集
//   * 重复体匹配空串时立即退出（避免死循环，与 Python 一致）
//
// 只支持上游真正用到的语法：字面量、点号、字符类、组（捕获/非捕获）、竖线、
// 星/加/问/花括号重复（含懒惰写法）、^ $、\b \B，以及 \d \D \w \W \s \S 等。

#[derive(Debug, Clone)]
enum ClassItem {
    Ch(char),
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

#[derive(Debug, Clone)]
struct CharClass {
    neg: bool,
    items: Vec<ClassItem>,
}

impl CharClass {
    fn matches(&self, c: char) -> bool {
        let mut hit = false;
        for it in &self.items {
            let m = match it {
                ClassItem::Ch(x) => *x == c,
                ClassItem::Range(a, b) => *a <= c && c <= *b,
                ClassItem::Digit(pos) => is_py_digit(c) == *pos,
                ClassItem::Word(pos) => is_py_word(c) == *pos,
                ClassItem::Space(pos) => is_py_space(c) == *pos,
            };
            if m {
                hit = true;
                break;
            }
        }
        hit != self.neg
    }
}

/// Python re 的 \d（Unicode 十进制数字）。
fn is_py_digit(c: char) -> bool {
    c.is_ascii_digit() || (!c.is_ascii() && c.is_numeric())
}

/// Python re 的 \w（Unicode 字母数字 + 下划线）。
fn is_py_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// Python re 的 \s（= str.isspace() 那套：含 \x1c-\x1f）。
fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

#[derive(Debug, Clone)]
enum Inst {
    Char(char),
    Class(usize),
    Any,
    Split(usize, usize),
    Jmp(usize),
    Save(usize),
    Mark(usize),
    /// 若 marks[slot] == 当前 pos（重复体没吃掉字符）⇒ 跳到 target，否则顺序执行。
    Prog(usize, usize),
    /// 0 = ^，1 = $，2 = \b，3 = \B
    Assert(usize),
    Match,
}

/// 正则的语法树（重复体在**语法树层**展开 ⇒ 有界重复不需要复制指令）。
#[derive(Debug, Clone)]
enum Node {
    Empty,
    Char(char),
    Class(usize),
    Any,
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    /// 无界重复（星 / 加 / {n,}）——编译成回跳指令。
    Loop {
        min: u32,
        body: Box<Node>,
        greedy: bool,
    },
    Group(Option<usize>, Box<Node>),
    Bol,
    Eol,
    WordB(bool),
}

pub struct Regex {
    insts: Vec<Inst>,
    classes: Vec<CharClass>,
    nslots: usize,
    ngroups: usize,
    nmarks: usize,
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    classes: Vec<CharClass>,
    ngroups: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn next(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    /// 解析到 ALT 层：解析竖线分隔的分支。
    fn parse_alt(&mut self) -> std::result::Result<Node, String> {
        let mut branches = vec![self.parse_concat()?];
        while self.eat('|') {
            branches.push(self.parse_concat()?);
        }
        if branches.len() == 1 {
            Ok(branches.pop().unwrap())
        } else {
            Ok(Node::Alt(branches))
        }
    }

    fn parse_concat(&mut self) -> std::result::Result<Node, String> {
        let mut items: Vec<Node> = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.parse_atom()?;
            let atom = self.parse_quantifier(atom)?;
            items.push(atom);
        }
        match items.len() {
            0 => Ok(Node::Empty),
            1 => Ok(items.pop().unwrap()),
            _ => Ok(Node::Concat(items)),
        }
    }

    fn parse_quantifier(&mut self, atom: Node) -> std::result::Result<Node, String> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0u32, None)
            }
            Some('+') => {
                self.pos += 1;
                (1u32, None)
            }
            Some('?') => {
                self.pos += 1;
                (0u32, Some(1u32))
            }
            Some('{') => {
                // {n} / {n,} / {n,m}；不合法时按字面量花括号处理（Python 也是）。
                let save = self.pos;
                self.pos += 1;
                let mut n = String::new();
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() {
                        n.push(c);
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                if n.is_empty() {
                    self.pos = save;
                    return Ok(atom);
                }
                let lo: u32 = n.parse().map_err(|_| "bad repeat".to_string())?;
                let hi = if self.eat(',') {
                    let mut m = String::new();
                    while let Some(c) = self.peek() {
                        if c.is_ascii_digit() {
                            m.push(c);
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                    if m.is_empty() {
                        None
                    } else {
                        Some(m.parse::<u32>().map_err(|_| "bad repeat".to_string())?)
                    }
                } else {
                    Some(lo)
                };
                if !self.eat('}') {
                    self.pos = save;
                    return Ok(atom);
                }
                (lo, hi)
            }
            _ => return Ok(atom),
        };
        let greedy = !self.eat('?');
        match max {
            // 有界重复：在语法树层展开（min 份必需 + (max-min) 份可选）
            Some(hi) => {
                let mut items: Vec<Node> = Vec::new();
                for _ in 0..min {
                    items.push(atom.clone());
                }
                for _ in min..hi {
                    items.push(Node::Alt(vec![atom.clone(), Node::Empty]));
                }
                match items.len() {
                    0 => Ok(Node::Empty),
                    1 => Ok(items.pop().unwrap()),
                    _ => Ok(Node::Concat(items)),
                }
            }
            // 无界重复：编译期回跳
            None => Ok(Node::Loop {
                min,
                body: Box::new(atom),
                greedy,
            }),
        }
    }

    fn parse_atom(&mut self) -> std::result::Result<Node, String> {
        let c = self.next().ok_or_else(|| "unexpected end".to_string())?;
        match c {
            '(' => {
                let capture = if self.peek() == Some('?') {
                    // (?: … ) 非捕获；其余形态上游没用到。
                    self.pos += 1;
                    match self.peek() {
                        Some(':') => {
                            self.pos += 1;
                            None
                        }
                        _ => return Err("unsupported group".to_string()),
                    }
                } else {
                    self.ngroups += 1;
                    Some(self.ngroups)
                };
                let inner = self.parse_alt()?;
                if !self.eat(')') {
                    return Err("unbalanced (".to_string());
                }
                Ok(Node::Group(capture, Box::new(inner)))
            }
            '[' => {
                let mut items: Vec<ClassItem> = Vec::new();
                let neg = self.eat('^');
                let mut first = true;
                loop {
                    let c = self.next().ok_or_else(|| "unbalanced [".to_string())?;
                    if c == ']' && !first {
                        break;
                    }
                    first = false;
                    let lo = if c == '\\' {
                        let e = self.next().ok_or_else(|| "bad escape".to_string())?;
                        match e {
                            'd' => {
                                items.push(ClassItem::Digit(true));
                                continue;
                            }
                            'D' => {
                                items.push(ClassItem::Digit(false));
                                continue;
                            }
                            'w' => {
                                items.push(ClassItem::Word(true));
                                continue;
                            }
                            'W' => {
                                items.push(ClassItem::Word(false));
                                continue;
                            }
                            's' => {
                                items.push(ClassItem::Space(true));
                                continue;
                            }
                            'S' => {
                                items.push(ClassItem::Space(false));
                                continue;
                            }
                            other => self.escape_char(other)?,
                        }
                    } else {
                        c
                    };
                    // 区间？
                    if self.peek() == Some('-')
                        && self.chars.get(self.pos + 1).copied().is_some_and(|n| n != ']')
                    {
                        self.pos += 1;
                        let hc = self.next().ok_or_else(|| "bad range".to_string())?;
                        let hi = if hc == '\\' {
                            let e = self.next().ok_or_else(|| "bad escape".to_string())?;
                            self.escape_char(e)?
                        } else {
                            hc
                        };
                        items.push(ClassItem::Range(lo, hi));
                    } else {
                        items.push(ClassItem::Ch(lo));
                    }
                }
                self.classes.push(CharClass { neg, items });
                Ok(Node::Class(self.classes.len() - 1))
            }
            '.' => Ok(Node::Any),
            '^' => Ok(Node::Bol),
            '$' => Ok(Node::Eol),
            '\\' => {
                let e = self.next().ok_or_else(|| "bad escape".to_string())?;
                match e {
                    'd' => self.push_class(ClassItem::Digit(true)),
                    'D' => self.push_class(ClassItem::Digit(false)),
                    'w' => self.push_class(ClassItem::Word(true)),
                    'W' => self.push_class(ClassItem::Word(false)),
                    's' => self.push_class(ClassItem::Space(true)),
                    'S' => self.push_class(ClassItem::Space(false)),
                    'b' => Ok(Node::WordB(true)),
                    'B' => Ok(Node::WordB(false)),
                    other => {
                        let ch = self.escape_char(other)?;
                        Ok(Node::Char(ch))
                    }
                }
            }
            other => Ok(Node::Char(other)),
        }
    }

    fn push_class(&mut self, item: ClassItem) -> std::result::Result<Node, String> {
        self.classes.push(CharClass {
            neg: false,
            items: vec![item],
        });
        Ok(Node::Class(self.classes.len() - 1))
    }

    /// 反斜杠转义成一个**字面字符**。
    fn escape_char(&self, e: char) -> std::result::Result<char, String> {
        Ok(match e {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' => '\0',
            'a' => '\u{7}',
            'b' => '\u{8}',
            other => other,
        })
    }
}

impl Regex {
    /// 编译一个正则（语义对齐 Python re）。
    pub fn new(pattern: &str) -> std::result::Result<Self, String> {
        let mut p = Parser {
            chars: pattern.chars().collect(),
            pos: 0,
            classes: Vec::new(),
            ngroups: 0,
        };
        let ast = p.parse_alt()?;
        if p.pos != p.chars.len() {
            return Err(format!("unparsed tail at {}", p.pos));
        }
        let ngroups = p.ngroups;
        let classes = p.classes;
        let mut c = Compiler {
            insts: Vec::new(),
            nmarks: 0,
        };
        c.emit(&ast);
        c.insts.push(Inst::Match);
        let nslots = 2 * (ngroups + 1);
        Ok(Regex {
            insts: c.insts,
            classes,
            nslots,
            ngroups,
            nmarks: c.nmarks,
        })
    }

    pub fn ngroups(&self) -> usize {
        self.ngroups
    }

    /// 从 start 开始找第一个匹配 ⇒ (起点, 终点, 各捕获组的 [起,止])。
    pub fn find_at(&self, text: &[char], start: usize) -> Option<(usize, usize, Vec<(usize, usize)>)> {
        for pos in start..=text.len() {
            let mut caps: Vec<Option<usize>> = vec![None; self.nslots];
            let mut marks: Vec<usize> = vec![0; self.nmarks.max(1)];
            if let Some(end) = self.run(0, pos, text, &mut caps, &mut marks) {
                let mut groups = Vec::with_capacity(self.ngroups);
                for g in 1..=self.ngroups {
                    let s = caps[2 * g];
                    let e = caps[2 * g + 1];
                    groups.push(match (s, e) {
                        (Some(s), Some(e)) => (s, e),
                        _ => (0, 0),
                    });
                }
                return Some((pos, end, groups));
            }
        }
        None
    }

    /// re.findall 语义：非重叠扫描；每次返回**各捕获组**的文本（第 0 个是整段匹配）。
    pub fn find_all_groups(&self, text: &[char]) -> Vec<Vec<Option<String>>> {
        let mut out = Vec::new();
        let mut pos = 0usize;
        while pos <= text.len() {
            match self.find_at(text, pos) {
                Some((s, e, groups)) => {
                    let whole = text[s..e].iter().collect::<String>();
                    let mut row = vec![Some(whole)];
                    for (gs, ge) in groups {
                        row.push(Some(text[gs..ge].iter().collect::<String>()));
                    }
                    out.push(row);
                    pos = if e > s { e } else { e + 1 };
                }
                None => break,
            }
        }
        out
    }

    /// 全文替换（re.sub 语义：左most-first，全局替换）。
    pub fn replace_all(&self, text: &str, replacement: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut pos = 0usize;
        while pos <= chars.len() {
            match self.find_at(&chars, pos) {
                Some((s, e, _)) => {
                    out.extend(chars[pos..s].iter());
                    out.push_str(replacement);
                    pos = if e > s { e } else { e + 1 };
                }
                None => break,
            }
        }
        if pos < chars.len() {
            out.extend(chars[pos..].iter());
        }
        out
    }

    /// 回溯式执行（递归实现；上游的输入都是短文本，栈深度可控）。
    fn run(
        &self,
        pc: usize,
        pos: usize,
        text: &[char],
        caps: &mut Vec<Option<usize>>,
        marks: &mut Vec<usize>,
    ) -> Option<usize> {
        match &self.insts[pc] {
            Inst::Char(c) => {
                if pos < text.len() && text[pos] == *c {
                    self.run(pc + 1, pos + 1, text, caps, marks)
                } else {
                    None
                }
            }
            Inst::Class(idx) => {
                if pos < text.len() && self.classes[*idx].matches(text[pos]) {
                    self.run(pc + 1, pos + 1, text, caps, marks)
                } else {
                    None
                }
            }
            Inst::Any => {
                if pos < text.len() && text[pos] != '\n' {
                    self.run(pc + 1, pos + 1, text, caps, marks)
                } else {
                    None
                }
            }
            Inst::Split(a, b) => {
                let mut c1 = caps.clone();
                if let Some(r) = self.run(*a, pos, text, &mut c1, marks) {
                    *caps = c1;
                    return Some(r);
                }
                self.run(*b, pos, text, caps, marks)
            }
            Inst::Jmp(a) => self.run(*a, pos, text, caps, marks),
            Inst::Save(slot) => {
                let old = caps[*slot];
                caps[*slot] = Some(pos);
                let r = self.run(pc + 1, pos, text, caps, marks);
                if r.is_none() {
                    caps[*slot] = old;
                }
                r
            }
            Inst::Mark(slot) => {
                marks[*slot] = pos;
                self.run(pc + 1, pos, text, caps, marks)
            }
            Inst::Prog(slot, target) => {
                if marks[*slot] == pos {
                    self.run(*target, pos, text, caps, marks)
                } else {
                    self.run(pc + 1, pos, text, caps, marks)
                }
            }
            Inst::Assert(kind) => {
                let ok = match kind {
                    0 => pos == 0,
                    1 => pos == text.len() || (pos + 1 == text.len() && text[pos] == '\n'),
                    2 => {
                        let before = pos > 0 && is_py_word(text[pos - 1]);
                        let after = pos < text.len() && is_py_word(text[pos]);
                        before != after
                    }
                    _ => {
                        let before = pos > 0 && is_py_word(text[pos - 1]);
                        let after = pos < text.len() && is_py_word(text[pos]);
                        before == after
                    }
                };
                if ok {
                    self.run(pc + 1, pos, text, caps, marks)
                } else {
                    None
                }
            }
            Inst::Match => Some(pos),
        }
    }
}

struct Compiler {
    insts: Vec<Inst>,
    nmarks: usize,
}

impl Compiler {
    fn emit(&mut self, node: &Node) {
        match node {
            Node::Empty => {}
            Node::Char(c) => self.insts.push(Inst::Char(*c)),
            Node::Class(i) => self.insts.push(Inst::Class(*i)),
            Node::Any => self.insts.push(Inst::Any),
            Node::Bol => self.insts.push(Inst::Assert(0)),
            Node::Eol => self.insts.push(Inst::Assert(1)),
            Node::WordB(p) => self.insts.push(Inst::Assert(if *p { 2 } else { 3 })),
            Node::Concat(items) => {
                for it in items {
                    self.emit(it);
                }
            }
            Node::Alt(branches) => {
                // Split 链：最后一个分支顺序执行。
                let mut jmp_slots = Vec::new();
                for (i, br) in branches.iter().enumerate() {
                    if i + 1 == branches.len() {
                        self.emit(br);
                    } else {
                        let split_pc = self.insts.len();
                        self.insts.push(Inst::Split(0, 0));
                        let body_pc = self.insts.len();
                        self.emit(br);
                        jmp_slots.push(self.insts.len());
                        self.insts.push(Inst::Jmp(0));
                        let next_pc = self.insts.len();
                        if let Inst::Split(a, b) = &mut self.insts[split_pc] {
                            *a = body_pc;
                            *b = next_pc;
                        }
                    }
                }
                let end_pc = self.insts.len();
                for s in jmp_slots {
                    if let Inst::Jmp(t) = &mut self.insts[s] {
                        *t = end_pc;
                    }
                }
            }
            Node::Group(idx, inner) => match idx {
                None => self.emit(inner),
                Some(g) => {
                    self.insts.push(Inst::Save(2 * g));
                    self.emit(inner);
                    self.insts.push(Inst::Save(2 * g + 1));
                }
            },
            Node::Loop {
                min,
                body,
                greedy,
            } => {
                // min 份必需（语法树层复制）
                for _ in 0..*min {
                    self.emit(body);
                }
                // 无界部分：Split -> body -> Mark/Prog -> Jmp
                let slot = self.nmarks;
                self.nmarks += 1;
                let split_pc = self.insts.len();
                self.insts.push(Inst::Split(0, 0));
                let body_pc = self.insts.len();
                self.insts.push(Inst::Mark(slot));
                self.emit(body);
                let prog_pc = self.insts.len();
                self.insts.push(Inst::Prog(slot, 0));
                let jmp_pc = self.insts.len();
                self.insts.push(Inst::Jmp(split_pc));
                let exit_pc = self.insts.len();
                if let Inst::Split(a, b) = &mut self.insts[split_pc] {
                    if *greedy {
                        *a = body_pc;
                        *b = exit_pc;
                    } else {
                        *a = exit_pc;
                        *b = body_pc;
                    }
                }
                if let Inst::Prog(_, t) = &mut self.insts[prog_pc] {
                    *t = exit_pc;
                }
                if let Inst::Jmp(t) = &mut self.insts[jmp_pc] {
                    *t = split_pc;
                }
            }
        }
    }
}
// =========================================================================== //
// 拼音转写（上游 chinese_transliterate 的逐字移植）
// =========================================================================== //

/// 上游 pypinyin 的 RE_HANS 字符集（pypinyin/constants.py）。
/// （Python 3 ⇒ 走 SUPPORT_UCS4 分支 ⇒ 含 CJK 扩展 A..G。）
fn is_han(c: char) -> bool {
    let u = c as u32;
    u == 0x3007
        || (0xE815..=0xE864).contains(&u)
        || u == 0xFA18
        || (0x3400..=0x4DBF).contains(&u)
        || (0x4E00..=0x9FFF).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0x20000..=0x2A6DF).contains(&u)
        || (0x2A703..=0x2B73F).contains(&u)
        || (0x2B740..=0x2B81D).contains(&u)
        || (0x2B825..=0x2BF6E).contains(&u)
        || (0x2C029..=0x2CE93).contains(&u)
        || u == 0x2D016
        || (0x2D11B..=0x2EBD9).contains(&u)
        || (0x2F80A..=0x2FA1F).contains(&u)
        || (0x30000..=0x3134A).contains(&u)
        || (0x300F7..=0x31288).contains(&u)
        || u == 0x30EDD
        || u == 0x30EDE
        || (0x31350..=0x32389).contains(&u)
}

/// pypinyin 词组库 + 单字库（TONE3，轻声记 5）。
struct Pinyin {
    /// 词组 -> 拼接好的拼音
    phrases: HashMap<String, String>,
    /// 单字 -> 拼音
    chars: HashMap<char, String>,
    /// 词组库的全部前缀（pypinyin 的 PrefixSet）
    prefixes: std::collections::HashSet<String>,
}

impl Pinyin {
    fn load(dir: &std::path::Path) -> Result<Self> {
        let mut phrases = HashMap::new();
        for (key, val) in read_tsv(&dir.join("pinyin_phrase.txt"))? {
            phrases.insert(key, val);
        }
        let mut chars = HashMap::new();
        for (key, val) in read_tsv(&dir.join("pinyin_char.txt"))? {
            let mut it = key.chars();
            if let (Some(c), None) = (it.next(), it.next()) {
                chars.insert(c, val);
            }
        }
        let mut prefixes = std::collections::HashSet::new();
        for phrase in phrases.keys() {
            let mut acc = String::new();
            for c in phrase.chars() {
                acc.push(c);
                prefixes.insert(acc.clone());
            }
        }
        Ok(Self {
            phrases,
            chars,
            prefixes,
        })
    }

    /// 上游 chinese_transliterate：
    ///   pypinyin.pinyin(text, style=TONE3, heteronym=False, neutral_tone_with_five=True)
    ///   再把每个结果取第 0 项、**直接拼接**（不分隔）。
    ///
    /// 逐字对齐 pypinyin 的两步：
    ///   1. seg/simpleseg.py:_seg —— 按「是不是汉字」把文本切成连续段；
    ///      汉字段再走 seg/mmseg.py:Seg.cut（strict：**只吐词库里真有的词**）。
    ///   2. converter.py:_phrase_pinyin —— 命中词组库就用词库读音，否则逐字查单字库。
    fn transliterate(&self, text: &str) -> String {
        let mut out = String::new();
        for piece in self.seg_pieces(text) {
            if !piece.chars().all(is_han) {
                // 非汉字段：pypinyin 的 errors='default' ⇒ 原样保留（整段一个元素）。
                out.push_str(&piece);
                continue;
            }
            if let Some(py) = self.phrases.get(&piece) {
                out.push_str(py);
                continue;
            }
            for ch in piece.chars() {
                if let Some(py) = self.chars.get(&ch) {
                    out.push_str(py);
                }
            }
        }
        out
    }

    /// pypinyin 的 seg：汉字段走最大正向匹配，其余整段保留。
    fn seg_pieces(&self, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        for run in split_han_runs(text) {
            if !run.chars().all(is_han) {
                out.push(run);
            } else {
                self.mmseg_cut(&run, &mut out);
            }
        }
        out
    }

    /// pypinyin.seg.mmseg.Seg.cut（no_non_phrases=True）的逐字移植。
    fn mmseg_cut(&self, remain: &str, out: &mut Vec<String>) {
        let mut remain = remain.to_string();
        while !remain.is_empty() {
            let chars: Vec<char> = remain.chars().collect();
            let mut best_len = 0usize;
            let mut best_phrase: Option<&String> = None;
            let mut j = 0usize;
            loop {
                j += 1;
                let cand: String = chars[..j].iter().collect();
                if self.prefixes.contains(&cand) {
                    if let Some(p) = self.phrases.get(&cand) {
                        best_len = j;
                        best_phrase = Some(p);
                    }
                } else {
                    break;
                }
                if j == chars.len() {
                    break;
                }
            }
            match best_phrase {
                Some(p) => {
                    out.push(p.clone());
                    remain = chars[best_len..].iter().collect();
                }
                None => {
                    // strict 模式：没有有效词 ⇒ 吐第一个字。
                    let first: String = chars[0].to_string();
                    out.push(first);
                    remain = chars[1..].iter().collect();
                }
            }
        }
    }
}

/// 按「是不是汉字」把文本切成连续段（pypinyin.seg.simpleseg._seg）。
fn split_han_runs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut cur_han: Option<bool> = None;
    for c in text.chars() {
        let h = is_han(c);
        match cur_han {
            Some(prev) if prev == h => cur.push(c),
            Some(_) => {
                out.push(std::mem::take(&mut cur));
                cur.push(c);
                cur_han = Some(h);
            }
            None => {
                cur.push(c);
                cur_han = Some(h);
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// 读「键<TAB>值」的数据文件（跳过 # 注释行与空行）。
fn read_tsv(path: &std::path::Path) -> Result<Vec<(String, String)>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| candle::Error::Msg(format!("读 {} 失败: {e}", path.display())))?;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.splitn(2, '\t');
        let k = it.next().unwrap_or("");
        let v = it.next().unwrap_or("");
        out.push((k.to_string(), v.to_string()));
    }
    Ok(out)
}

// =========================================================================== //
// BPE（**手写**，按 merge 排名做贪心合并；不引入 tokenizers crate）
// =========================================================================== //

struct Bpe {
    /// token -> id
    vocab: HashMap<String, u32>,
    /// (a, b) -> merge 排名（越小越先合并）
    merges: HashMap<(String, String), u32>,
    /// added tokens（内容 -> id）；按长度降序做 leftmost-longest 匹配
    added: Vec<(String, u32)>,
    unk_id: u32,
}

impl Bpe {
    fn load(path: &std::path::Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| candle::Error::Msg(format!("读 {} 失败: {e}", path.display())))?;
        let mut vocab: HashMap<String, u32> = HashMap::new();
        let mut merges: HashMap<(String, String), u32> = HashMap::new();
        let mut added: Vec<(String, u32)> = Vec::new();
        let mut section = 0; // 0=vocab 1=merges 2=added
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                section = match line {
                    "[VOCAB]" => 0,
                    "[MERGES]" => 1,
                    "[ADDED]" => 2,
                    _ => 3,
                };
                continue;
            }
            let mut it = line.splitn(3, '\t');
            let first = it.next().unwrap_or("");
            match section {
                0 => {
                    let id: u32 = first
                        .parse()
                        .map_err(|e| candle::Error::Msg(format!("vocab id 解析失败: {e}")))?;
                    let tok = unescape(first_line_rest(&line));
                    vocab.insert(tok, id);
                }
                1 => {
                    let rank: u32 = first
                        .parse()
                        .map_err(|e| candle::Error::Msg(format!("merge rank 解析失败: {e}")))?;
                    let a = unescape(it.next().unwrap_or(""));
                    let b = unescape(it.next().unwrap_or(""));
                    merges.insert((a, b), rank);
                }
                2 => {
                    let id: u32 = first
                        .parse()
                        .map_err(|e| candle::Error::Msg(format!("added id 解析失败: {e}")))?;
                    added.push((unescape(first_line_rest(&line)), id));
                }
                _ => {}
            }
        }
        // added tokens：长的先匹配（leftmost-longest）
        added.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()));
        let unk_id = vocab.get("[UNK]").copied().unwrap_or(1);
        Ok(Self {
            vocab,
            merges,
            added,
            unk_id,
        })
    }

    /// 上游 tokenizer.encode 的等价实现：
    ///   1. added vocabulary 先切（leftmost-longest）⇒ 命中的直接给它的 id；
    ///   2. 剩下的片段按 **Whitespace** 预分词器切成词（空白被丢掉）；
    ///   3. 每个词做 BPE（贪心按 merge 排名合并）；词表里没有的符号 -> [UNK]。
    fn encode(&self, text: &str) -> Vec<u32> {
        let chars: Vec<char> = text.chars().collect();
        let mut ids = Vec::new();
        let mut gap = String::new();
        let mut i = 0usize;
        while i < chars.len() {
            let mut matched: Option<(usize, u32)> = None;
            for (tok, id) in &self.added {
                let tc: Vec<char> = tok.chars().collect();
                if tc.is_empty() || i + tc.len() > chars.len() {
                    continue;
                }
                if chars[i..i + tc.len()] == tc[..] {
                    matched = Some((tc.len(), *id));
                    break; // added 已按长度降序 ⇒ 第一个命中就是最长的
                }
            }
            match matched {
                Some((len, id)) => {
                    self.encode_gap(&gap, &mut ids);
                    gap.clear();
                    ids.push(id);
                    i += len;
                }
                None => {
                    gap.push(chars[i]);
                    i += 1;
                }
            }
        }
        self.encode_gap(&gap, &mut ids);
        ids
    }

    /// 一个「非 added」片段：按空白切开 ⇒ 逐词 BPE。
    fn encode_gap(&self, gap: &str, ids: &mut Vec<u32>) {
        for word in gap.split(is_py_space) {
            if word.is_empty() {
                continue;
            }
            self.encode_word(word, ids);
        }
    }

    /// 单个词的 BPE（HF tokenizers 的 BPE 语义）。
    fn encode_word(&self, word: &str, ids: &mut Vec<u32>) {
        let mut symbols: Vec<String> = word.chars().map(|c| c.to_string()).collect();
        if symbols.is_empty() {
            return;
        }
        loop {
            // 找排名最小的相邻对
            let mut best: Option<(usize, u32)> = None;
            for i in 0..symbols.len().saturating_sub(1) {
                if let Some(rank) = self.merges.get(&(symbols[i].clone(), symbols[i + 1].clone())) {
                    match best {
                        Some((_, br)) if br <= *rank => {}
                        _ => best = Some((i, *rank)),
                    }
                }
            }
            let Some((i, _)) = best else { break };
            let a = symbols[i].clone();
            let b = symbols[i + 1].clone();
            // 合并该对的所有（不重叠）出现
            let mut merged: Vec<String> = Vec::with_capacity(symbols.len());
            let mut j = 0usize;
            while j < symbols.len() {
                if j + 1 < symbols.len() && symbols[j] == a && symbols[j + 1] == b {
                    merged.push(format!("{a}{b}"));
                    j += 2;
                } else {
                    merged.push(symbols[j].clone());
                    j += 1;
                }
            }
            symbols = merged;
        }
        for s in &symbols {
            ids.push(self.vocab.get(s).copied().unwrap_or(self.unk_id));
        }
    }
}

/// 取一行里第一个制表符之后的全部内容。
fn first_line_rest(line: &str) -> &str {
    match line.find('\t') {
        Some(i) => &line[i + 1..],
        None => "",
    }
}

/// 数据文件里的转义还原（\t \n \r \\ \xNN）。
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < cs.len() {
        if cs[i] == '\\' && i + 1 < cs.len() {
            match cs[i + 1] {
                '\\' => {
                    out.push('\\');
                    i += 2;
                    continue;
                }
                't' => {
                    out.push('\t');
                    i += 2;
                    continue;
                }
                'n' => {
                    out.push('\n');
                    i += 2;
                    continue;
                }
                'r' => {
                    out.push('\r');
                    i += 2;
                    continue;
                }
                'x' if i + 3 < cs.len() => {
                    let hex: String = cs[i + 2..i + 4].iter().collect();
                    if let Ok(v) = u8::from_str_radix(&hex, 16) {
                        out.push(v as char);
                        i += 4;
                        continue;
                    }
                }
                _ => {}
            }
        }
        out.push(cs[i]);
        i += 1;
    }
    out
}
// =========================================================================== //
// 清洗（上游 multilingual_cleaners 一族）
// =========================================================================== //

/// Python 的 str.strip()（= str.isspace() 那套空白）。
fn py_strip(s: &str) -> &str {
    s.trim_matches(|c: char| is_py_space(c))
}

/// 上游 multilingual_cleaners(text, lang)。
pub fn multilingual_cleaners(text: &str, lang: &str) -> String {
    let mut t = text.replace('"', "");
    t = t.to_lowercase();
    t = expand_numbers_multilingual(&t, lang);
    t = expand_abbreviations_multilingual(&t, lang);
    t = expand_symbols_multilingual(&t, lang);
    collapse_whitespace(&t)
}

/// 上游 collapse_whitespace：re.sub(r"\s+", " ", text)。
fn collapse_whitespace(text: &str) -> String {
    match Regex::new(r"\s+") {
        Ok(re) => re.replace_all(text, " "),
        Err(_) => text.to_string(),
    }
}

/// 上游 expand_symbols_multilingual。
pub fn expand_symbols_multilingual(text: &str, lang: &str) -> String {
    let table: &[(&str, &str)] = match lang {
        "en" => &[
            ("&", " and "),
            ("@", " at "),
            ("%", " percent "),
            ("#", " hash "),
            ("$", " dollar "),
            ("£", " pound "),
            ("°", " degree "),
        ],
        "zh" => &[
            ("&", " 和 "),
            ("@", " 在 "),
            ("%", " 百分之 "),
            ("#", " 号 "),
            ("$", " 美元 "),
            ("£", " 英镑 "),
            ("°", " 度 "),
        ],
        _ => &[],
    };
    let mut t = text.to_string();
    for (sym, rep) in table {
        t = t.replace(sym, rep);
        // 上游每替换一轮就做一次 "  " -> " "
        t = t.replace("  ", " ");
    }
    py_strip(&t).to_string()
}

/// 上游 expand_abbreviations_multilingual（只有 en 有表；zh 的表是空的）。
pub fn expand_abbreviations_multilingual(text: &str, lang: &str) -> String {
    let table: &[(&str, &str)] = match lang {
        "en" => &[
            ("mrs", "misess"),
            ("mr", "mister"),
            ("dr", "doctor"),
            ("st", "saint"),
            ("co", "company"),
            ("jr", "junior"),
            ("maj", "major"),
            ("gen", "general"),
            ("drs", "doctors"),
            ("rev", "reverend"),
            ("lt", "lieutenant"),
            ("hon", "honorable"),
            ("sgt", "sergeant"),
            ("capt", "captain"),
            ("esq", "esquire"),
            ("ltd", "limited"),
            ("col", "colonel"),
            ("ft", "fort"),
        ],
        _ => &[],
    };
    let mut t = text.to_string();
    for (abbr, rep) in table {
        // 上游：re.compile(r"\b%s\." % abbr, re.IGNORECASE)
        let pattern = format!(r"\b{}\.", ci_pattern(abbr));
        if let Ok(re) = Regex::new(&pattern) {
            t = re.replace_all(&t, rep);
        }
    }
    t
}

/// 把 ASCII 字母变成 [xX] 字符类（等价 Python 的 IGNORECASE）。
fn ci_pattern(literal: &str) -> String {
    let mut out = String::new();
    for c in literal.chars() {
        if c.is_ascii_alphabetic() {
            let lo = c.to_ascii_lowercase();
            let up = c.to_ascii_uppercase();
            out.push('[');
            out.push(lo);
            out.push(up);
            out.push(']');
        } else {
            out.push(c);
        }
    }
    out
}

/// 上游 _currency_re（GBP / USD / EUR，**顺序也是上游的顺序**）。
///
/// 这三条必须与上游逐字相同：上游的 expand_numbers_multilingual 按 GBP -> USD -> EUR
/// 依次 re.sub，谁先吃掉那段数字决定最终形态。
const CURRENCY_PATTERNS: [(&str, &str); 3] = [
    (r"((\£[0-9\.\,]*[0-9]+)|([0-9\.\,]*[0-9]+\£))", "GBP"),
    (r"((\$[0-9\.\,]*[0-9]+)|([0-9\.\,]*[0-9]+\$))", "USD"),
    (r"(([0-9\.\,]*[0-9]+€)|((€[0-9\.\,]*[0-9]+)))", "EUR"),
];

/// 上游 expand_numbers_multilingual。
pub fn expand_numbers_multilingual(text: &str, lang: &str) -> String {
    if lang == "zh" {
        return zhnum::text_norm(text);
    }
    if lang != "en" {
        // 其余语种上游走 num2words 的其它语种实现；本仓只实现 en / zh。
        return text.to_string();
    }
    let mut t = text.to_string();

    // 1) 千分位逗号：re.sub(_comma_number_re, _remove_commas, text)
    if let Ok(re) = Regex::new(r"\b\d{1,3}(,\d{3})*(\.\d+)?\b") {
        t = re.replace_all_with(&t, |m| m.replace(',', ""));
    }

    // 2) 货币（GBP -> USD -> EUR）
    for (pat, cur) in CURRENCY_PATTERNS {
        if let Ok(re) = Regex::new(pat) {
            t = re.replace_all_with(&t, |m| expand_currency(m, cur));
        }
    }

    // 3) 小数：re.sub(_decimal_number_re, ...)
    if let Ok(re) = Regex::new(r"([0-9]+[.,][0-9]+)") {
        t = re.replace_all_with(&t, |m| {
            let amount: f64 = m.replace(',', ".").parse().unwrap_or(0.0);
            n2w::decimal(amount)
        });
    }

    // 4) 序数：re.sub(_ordinal_re["en"], ...)
    if let Ok(re) = Regex::new(r"([0-9]+)(st|nd|rd|th)") {
        t = re.replace_all_with(&t, |m| {
            let digits: String = m.chars().take_while(|c| c.is_ascii_digit()).collect();
            match digits.parse::<u64>() {
                Ok(n) => n2w::ordinal(n),
                Err(_) => m.to_string(),
            }
        });
    }

    // 5) 整数：re.sub(_number_re, ...)
    if let Ok(re) = Regex::new(r"[0-9]+") {
        t = re.replace_all_with(&t, |m| match m.parse::<u64>() {
            Ok(n) => n2w::cardinal(n),
            Err(_) => m.to_string(),
        });
    }
    t
}

/// 上游 _expand_currency（en）。
fn expand_currency(m: &str, currency: &str) -> String {
    // amount = float(re.sub(r"[^\d.]", "", m.group(0).replace(",", ".")))
    let cleaned: String = m
        .replace(',', ".")
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let amount: f64 = cleaned.parse().unwrap_or(0.0);
    let mut full = n2w::currency(amount, currency);
    if amount.fract() == 0.0 {
        if let Some(i) = full.rfind(", ") {
            full.truncate(i);
        }
    }
    full
}

// =========================================================================== //
// num2words（英文）—— **本地重建**，见报告的诚实边界
// =========================================================================== //
//
// 上游 lyric_tokenizer.py 的英文数字展开走 PyPI 的 num2words 包；本机离线
// （装不上）=> 这里按 num2words 0.5.x 的英文口径**重建**：
//   * 个位/十位：twelve / twenty / twenty-one（连字符）
//   * 百位：one hundred；百位以下有余数时插 " and "（英式）
//   * 千/百万/...：one thousand / one million ...
//   * 序数：把最后一个词换成序数词（twenty-one -> twenty-first）
//   * 小数：three point one four（逐位读）
//   * 货币：twenty dollars / twenty dollars, fifteen cents
mod n2w {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    const SCALES: [&str; 7] = [
        "",
        "thousand",
        "million",
        "billion",
        "trillion",
        "quadrillion",
        "quintillion",
    ];

    fn group_words(g: u64) -> String {
        let mut parts: Vec<String> = Vec::new();
        let hundreds = g / 100;
        let rest = g % 100;
        if hundreds > 0 {
            parts.push(format!("{} hundred", ONES[hundreds as usize]));
        }
        if rest > 0 {
            if rest < 20 {
                parts.push(ONES[rest as usize].to_string());
            } else {
                let t = rest / 10;
                let o = rest % 10;
                if o == 0 {
                    parts.push(TENS[t as usize].to_string());
                } else {
                    parts.push(format!("{}-{}", TENS[t as usize], ONES[o as usize]));
                }
            }
        }
        parts.join(" ")
    }

    /// 英文基数（cardinal）。
    pub fn cardinal(n: u64) -> String {
        if n == 0 {
            return "zero".to_string();
        }
        let mut groups: Vec<u64> = Vec::new();
        let mut rest = n;
        while rest > 0 {
            groups.push(rest % 1000);
            rest /= 1000;
        }
        let mut phrases: Vec<String> = Vec::new();
        for (i, g) in groups.iter().enumerate().rev() {
            if *g == 0 {
                continue;
            }
            let gs = group_words(*g);
            if i == 0 {
                phrases.push(gs);
            } else {
                phrases.push(format!("{gs} {}", SCALES[i]));
            }
        }
        let low = groups[0];
        let mut out = String::new();
        for (i, p) in phrases.iter().enumerate() {
            if i > 0 {
                // 英式：最后一组是 1..99 且前面还有组时插 " and "
                if i + 1 == phrases.len() && low > 0 && low < 100 {
                    out.push_str(" and ");
                } else {
                    out.push(' ');
                }
            }
            out.push_str(p);
        }
        out
    }

    fn ordinal_word(w: &str) -> String {
        let map: &[(&str, &str)] = &[
            ("one", "first"),
            ("two", "second"),
            ("three", "third"),
            ("four", "fourth"),
            ("five", "fifth"),
            ("six", "sixth"),
            ("seven", "seventh"),
            ("eight", "eighth"),
            ("nine", "ninth"),
            ("ten", "tenth"),
            ("eleven", "eleventh"),
            ("twelve", "twelfth"),
            ("thirteen", "thirteenth"),
            ("fourteen", "fourteenth"),
            ("fifteen", "fifteenth"),
            ("sixteen", "sixteenth"),
            ("seventeen", "seventeenth"),
            ("eighteen", "eighteenth"),
            ("nineteen", "nineteenth"),
            ("twenty", "twentieth"),
            ("thirty", "thirtieth"),
            ("forty", "fortieth"),
            ("fifty", "fiftieth"),
            ("sixty", "sixtieth"),
            ("seventy", "seventieth"),
            ("eighty", "eightieth"),
            ("ninety", "ninetieth"),
            ("hundred", "hundredth"),
            ("thousand", "thousandth"),
            ("million", "millionth"),
            ("billion", "billionth"),
            ("trillion", "trillionth"),
        ];
        for (a, b) in map {
            if *a == w {
                return b.to_string();
            }
        }
        w.to_string()
    }

    /// 英文序数（ordinal）。
    pub fn ordinal(n: u64) -> String {
        let card = cardinal(n);
        let mut words: Vec<String> = card.split(' ').map(|s| s.to_string()).collect();
        if let Some(last) = words.pop() {
            let ord = match last.rfind('-') {
                Some(i) => format!("{}-{}", &last[..i], ordinal_word(&last[i + 1..])),
                None => ordinal_word(&last),
            };
            words.push(ord);
        }
        words.join(" ")
    }

    /// 英文小数（decimal）：three point one four。
    pub fn decimal(v: f64) -> String {
        let s = format!("{v}");
        let mut it = s.splitn(2, '.');
        let int_part = it.next().unwrap_or("0");
        let frac = it.next();
        let mut out = cardinal(int_part.parse::<u64>().unwrap_or(0));
        if let Some(f) = frac {
            out.push_str(" point");
            for c in f.chars() {
                if let Some(d) = c.to_digit(10) {
                    out.push(' ');
                    out.push_str(ONES[d as usize]);
                }
            }
        }
        out
    }

    /// 英文货币（to='currency'）。
    pub fn currency(v: f64, currency: &str) -> String {
        let int_part = v.trunc() as u64;
        let cents = ((v - int_part as f64) * 100.0).round() as u64;
        // 货币名的单复数按**上游官方期望值**（lyric_tokenizer.py 的
        // test_expand_numbers_multilingual）取：
        //   USD 20 -> "twenty dollars"（复数）
        //   EUR 20 -> "twenty euro"（单数）
        //   EUR 20.15 -> "twenty euro, fifteen cents"（欧**恒单数**、分按 1 分单数）
        // ⚠ 真 num2words 包本机离线装不上 ⇒ 与真包的逐字一致性属「未测到」。
        let (sing, plur, always_singular) = match currency {
            "GBP" => ("pound", "pounds", false),
            "EUR" => ("euro", "euros", true),
            _ => ("dollar", "dollars", false),
        };
        let mut out = format!(
            "{} {}",
            cardinal(int_part),
            if always_singular || int_part == 1 {
                sing
            } else {
                plur
            }
        );
        if cents > 0 {
            out.push_str(&format!(
                ", {} {}",
                cardinal(cents),
                if cents == 1 { "cent" } else { "cents" }
            ));
        }
        out
    }
}
// =========================================================================== //
// re.sub 语义（替换串由回调给出）
// =========================================================================== //

impl Regex {
    pub fn replace_all_with<F: Fn(&str) -> String>(&self, text: &str, f: F) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut pos = 0usize;
        while pos <= chars.len() {
            match self.find_at(&chars, pos) {
                Some((s, e, _)) => {
                    out.extend(chars[pos..s].iter());
                    let matched: String = chars[s..e].iter().collect();
                    out.push_str(&f(&matched));
                    pos = if e > s { e } else { e + 1 };
                }
                None => break,
            }
        }
        if pos < chars.len() {
            out.extend(chars[pos..].iter());
        }
        out
    }
}

// =========================================================================== //
// 中文数字规范化（上游 zh_num2words.py 的 TextNorm 逐字移植）
// =========================================================================== //

mod zhnum {
    use super::Regex;

    const DIGITS: [&str; 10] = ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九"];

    /// 数位单位（numbering_type = 'mid'，上游默认）：
    ///   小单位 十/百/千/万 = 10^1/2/3/4；大单位 亿/兆/... = 10^8/12/16/...
    const UNITS: [(&str, u32); 14] = [
        ("十", 1),
        ("百", 2),
        ("千", 3),
        ("万", 4),
        ("亿", 8),
        ("兆", 12),
        ("京", 16),
        ("垓", 20),
        ("秭", 24),
        ("穰", 28),
        ("沟", 32),
        ("涧", 36),
        ("正", 40),
        ("载", 44),
    ];

    /// 上游 CURRENCY_UNITS
    const CURRENCY_UNITS: &str =
        "((亿|千万|百万|万|千|百)|(亿|千万|百万|万|千|百|)元|(亿|千万|百万|万|千|百|)块|角|毛|分)";

    /// 上游 COM_QUANTIFIERS
    const COM_QUANTIFIERS: &str = concat!(
        "(匹|张|座|回|场|尾|条|个|首|阙|阵|网|炮|顶|丘|棵|只|支|袭|辆|挑|担|颗|壳|窠|曲|墙|群|腔|",
        "砣|座|客|贯|扎|捆|刀|令|打|手|罗|坡|山|岭|江|溪|钟|队|单|双|对|出|口|头|脚|板|跳|枝|件|贴|",
        "针|线|管|名|位|身|堂|课|本|页|家|户|层|丝|毫|厘|分|钱|两|斤|担|铢|石|钧|锱|忽|(千|毫|微)克|",
        "毫|厘|分|寸|尺|丈|里|寻|常|铺|程|(千|分|厘|毫|微)米|撮|勺|合|升|斗|石|盘|碗|碟|叠|桶|笼|盆|",
        "盒|杯|钟|斛|锅|簋|篮|盘|桶|罐|瓶|壶|卮|盏|箩|箱|煲|啖|袋|钵|年|月|日|季|刻|时|周|天|秒|分|旬|",
        "纪|岁|世|更|夜|春|夏|秋|冬|代|伏|辈|丸|泡|粒|颗|幢|堆|条|根|支|道|面|片|张|颗|块)"
    );

    const DATE_RE: &str = r"\D+((([089]\d|(19|20)\d{2})年)?(\d{1,2}月(\d{1,2}[日号])?)?)";
    /// 上游 zh_num2words.py:940 的金额正则（上游就是用 CURRENCY_UNITS 拼出来的）。
    fn money_re() -> String {
        format!(
            r"\D+((\d+(\.\d+)?)[多余几]?{cu}(\d{cu}?)?)",
            cu = CURRENCY_UNITS
        )
    }
    const MOBILE_RE: &str = r"\D((\+?86 ?)?1([38]\d|5[0-35-9]|7[678]|9[89])\d{8})\D";
    const FIXED_RE: &str = r"\D((0(10|2[1-3]|[3-9]\d{2})-?)?[1-9]\d{6,7})\D";
    const FRACTION_RE: &str = r"(\d+/\d+)";
    const PERCENT_RE: &str = r"(\d+(\.\d+)?%)";
    const DIGIT_RE: &str = r"(\d{4,32})";
    const CARDINAL_RE: &str = r"(\d+(\.\d+)?)";
    const P2P_RE: &str = r"(([a-zA-Z]+)二([a-zA-Z]+))";

    /// 上游 PUNCS = CN_PUNCS + string.punctuation（全部映射成 ","）。
    const PUNCS: &str = concat!(
        "！？｡。",
        "＂＃＄％＆＇（）＊＋，－／：；＜＝＞＠［＼］＾＿｀｛｜｝～｟｠｢｣､、〃《》「」『』【】〔〕〖〗〘〙〚〛〜",
        "〝〞〟〰〾〿–—‘’‛“”„‟…‧﹏·〈〉-",
        "\x22!#$%&'()*+,-./:;<=>?@[\\]^_",
        "`{|}~"
    );

    #[derive(Clone, Debug)]
    enum Symbol {
        Digit(usize),
        Liang,
        Unit(&'static str, u32),
        Point,
    }

    impl Symbol {
        fn text(&self) -> &'static str {
            match self {
                Symbol::Digit(i) => DIGITS[*i],
                Symbol::Liang => "两",
                Symbol::Unit(s, _) => s,
                Symbol::Point => "点",
            }
        }
    }

    fn digit_index(c: char) -> Result<usize, String> {
        match c.to_digit(10) {
            Some(d) if c.is_ascii_digit() => Ok(d as usize),
            _ => Err(format!("不是数字: {c}")),
        }
    }

    /// 上游 num2chn 的 get_value（递归）。
    fn get_value(value_string: &str, use_zeros: bool) -> Result<Vec<Symbol>, String> {
        let striped = value_string.trim_start_matches('0');
        if striped.is_empty() {
            return Ok(Vec::new());
        }
        let sl: Vec<char> = striped.chars().collect();
        let vc: Vec<char> = value_string.chars().collect();
        if sl.len() == 1 {
            if use_zeros && vc.len() != sl.len() {
                return Ok(vec![
                    Symbol::Digit(0),
                    Symbol::Digit(digit_index(sl[0])?),
                ]);
            }
            return Ok(vec![Symbol::Digit(digit_index(sl[0])?)]);
        }
        let unit = UNITS
            .iter()
            .rev()
            .find(|u| u.1 < sl.len() as u32)
            .ok_or_else(|| format!("找不到数位单位: {value_string}"))?;
        let head_len = vc.len().saturating_sub(unit.1 as usize);
        let head: String = vc[..head_len].iter().collect();
        let tail: String = sl[sl.len() - unit.1 as usize..].iter().collect();
        let mut out = get_value(&head, use_zeros)?;
        out.push(Symbol::Unit(unit.0, unit.1));
        out.extend(get_value(&tail, use_zeros)?);
        Ok(out)
    }

    /// 上游 num2chn（简体；traditional=False / big=False / alt_zero=False / alt_one=False）。
    pub fn num2chn(number_string: &str, alt_two: bool, use_units: bool) -> Result<String, String> {
        let parts: Vec<&str> = number_string.split('.').collect();
        let (int_string, dec_string) = match parts.len() {
            1 => (parts[0], ""),
            2 => (parts[0], parts[1]),
            _ => return Err(format!("非法数字串: {number_string}")),
        };
        let mut symbols: Vec<Symbol> = Vec::new();
        if use_units && int_string.chars().count() > 1 {
            symbols = get_value(int_string, true)?;
        } else {
            for c in int_string.chars() {
                symbols.push(Symbol::Digit(digit_index(c)?));
            }
        }
        if !dec_string.is_empty() {
            symbols.push(Symbol::Point);
            for c in dec_string.chars() {
                symbols.push(Symbol::Digit(digit_index(c)?));
            }
        }
        if alt_two {
            for i in 0..symbols.len() {
                if !matches!(symbols[i], Symbol::Digit(2)) {
                    continue;
                }
                let next = symbols.get(i + 1);
                let prev = if i > 0 { Some(&symbols[i - 1]) } else { None };
                let next_ok = matches!(next, Some(Symbol::Unit(_, p)) if *p != 1);
                let prev_ok = match prev {
                    None => true,
                    Some(Symbol::Unit(_, p)) => *p != 1,
                    Some(_) => false,
                };
                if next_ok && prev_ok {
                    symbols[i] = Symbol::Liang;
                }
            }
        }
        let result: String = symbols.iter().map(|s| s.text()).collect();
        // 上游：结果以「点」开头 ⇒ 前置「零」
        if result.starts_with('点') {
            return Ok(format!("零{result}"));
        }
        // 上游：^10..19 ⇒ 去掉开头的「一」
        let chars: Vec<char> = result.chars().collect();
        if chars.len() >= 2
            && (chars[1] == '十' || chars[1] == '拾')
            && (chars[0] == '一' || chars[0] == '壹')
        {
            return Ok(chars[1..].iter().collect());
        }
        Ok(result)
    }

    /// 上游 Cardinal.cardinal2chntext
    fn cardinal2chntext(cardinal: &str) -> Result<String, String> {
        num2chn(cardinal, true, true)
    }

    /// 上游 Digit.digit2chntext
    fn digit2chntext(digit: &str) -> Result<String, String> {
        num2chn(digit, false, false)
    }

    /// 上游 Date.date2chntext
    fn date2chntext(date: &str) -> Result<String, String> {
        let trimmed = date.trim();
        let (year, other) = match trimmed.split_once('年') {
            Some((y, o)) => (format!("{}年", digit2chntext(y)?), o.to_string()),
            None => (String::new(), date.to_string()),
        };
        if other.is_empty() {
            return Ok(year);
        }
        let (month, day) = match other.trim().split_once('月') {
            Some((m, d)) => (format!("{}月", cardinal2chntext(m)?), d.to_string()),
            None => (String::new(), date.to_string()),
        };
        if day.is_empty() {
            return Ok(format!("{year}{month}"));
        }
        let dchars: Vec<char> = day.chars().collect();
        let head: String = dchars[..dchars.len() - 1].iter().collect();
        let last = dchars[dchars.len() - 1];
        Ok(format!(
            "{year}{month}{}{last}",
            cardinal2chntext(&head)?
        ))
    }

    /// 上游 Money.money2chntext
    fn money2chntext(money: &str) -> Result<String, String> {
        let re = Regex::new(CARDINAL_RE).map_err(|e| e.to_string())?;
        let matches = re.find_all_groups(&money.chars().collect::<Vec<char>>());
        let mut m = money.to_string();
        for row in matches {
            let num = row.get(1).cloned().flatten().unwrap_or_default();
            if num.is_empty() {
                continue;
            }
            let replaced = cardinal2chntext(&num)?;
            m = replace_first(&m, &num, &replaced);
        }
        Ok(m)
    }

    /// 上游 TelePhone.telephone2chntext
    fn telephone2chntext(telephone: &str, fixed: bool) -> Result<String, String> {
        let joined: String = if fixed {
            telephone
                .split('-')
                .map(|p| num2chn(p, false, false).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("<SIL>")
        } else {
            telephone
                .trim_matches('+')
                .split_whitespace()
                .map(|p| num2chn(p, false, false).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("<SP>")
        };
        Ok(joined.replace("<SIL>", "").replace("<SP>", ""))
    }

    /// 上游 Fraction.fraction2chntext
    fn fraction2chntext(fraction: &str) -> Result<String, String> {
        let parts: Vec<&str> = fraction.split('/').collect();
        if parts.len() != 2 {
            return Err(format!("非法分数: {fraction}"));
        }
        Ok(format!(
            "{}分之{}",
            num2chn(parts[1], true, true)?,
            num2chn(parts[0], true, true)?
        ))
    }

    /// 上游 Percentage.percentage2chntext
    fn percentage2chntext(percentage: &str) -> Result<String, String> {
        let p = percentage.trim().trim_matches('%');
        Ok(format!("百分之{}", num2chn(p, true, true)?))
    }

    /// Python 的 str.replace(old, new, 1)：替换**第一处**出现。
    fn replace_first(text: &str, old: &str, new: &str) -> String {
        if old.is_empty() {
            return text.to_string();
        }
        match text.find(old) {
            Some(i) => {
                let mut out = String::with_capacity(text.len() + new.len());
                out.push_str(&text[..i]);
                out.push_str(new);
                out.push_str(&text[i + old.len()..]);
                out
            }
            None => text.to_string(),
        }
    }

    /// 按上游的「逐个 match ⇒ text.replace(matcher[0], 新值, 1)」跑一遍正则。
    fn replace_group1(text: &str, pattern: &str, f: impl Fn(&str) -> Result<String, String>) -> String {
        let re = match Regex::new(pattern) {
            Ok(r) => r,
            Err(_) => return text.to_string(),
        };
        let chars: Vec<char> = text.chars().collect();
        let rows = re.find_all_groups(&chars);
        let mut t = text.to_string();
        for row in rows {
            let g1 = match row.get(1) {
                Some(Some(s)) => s.clone(),
                _ => String::new(),
            };
            if g1.is_empty() {
                continue;
            }
            match f(&g1) {
                Ok(rep) => t = replace_first(&t, &g1, &rep),
                // 上游在这里抛异常 ⇒ 整个 normalize_nsw 失败 ⇒ multilingual_cleaners 吞掉
                Err(_) => return text.to_string(),
            }
        }
        t
    }

    /// 上游 normalize_nsw
    fn normalize_nsw(raw_text: &str) -> String {
        let mut text = format!("^{raw_text}$");
        text = replace_group1(&text, DATE_RE, |g| date2chntext(g));
        text = replace_group1(&text, &money_re(), |g| money2chntext(g));
        text = replace_group1(&text, MOBILE_RE, |g| telephone2chntext(g, false));
        text = replace_group1(&text, FIXED_RE, |g| telephone2chntext(g, true));
        text = replace_group1(&text, FRACTION_RE, |g| fraction2chntext(g));
        text = replace_group1(&text, PERCENT_RE, |g| percentage2chntext(g));
        let quant_re = format!(r"(\d+(\.\d+)?)[多余几]?{}", COM_QUANTIFIERS);
        text = replace_group1(&text, &quant_re, |g| cardinal2chntext(g));
        text = replace_group1(&text, DIGIT_RE, |g| digit2chntext(g));
        text = replace_group1(&text, CARDINAL_RE, |g| cardinal2chntext(g));
        // 还原 P2P / O2O / B2C 之类：(([a-zA-Z]+)二([a-zA-Z]+)) -> a2b
        {
            let re = match Regex::new(P2P_RE) {
                Ok(r) => r,
                Err(_) => return text,
            };
            let chars: Vec<char> = text.chars().collect();
            let rows = re.find_all_groups(&chars);
            let mut t = text.clone();
            for row in rows {
                let g1 = row.get(1).cloned().flatten().unwrap_or_default();
                let g2 = row.get(2).cloned().flatten().unwrap_or_default();
                let g3 = row.get(3).cloned().flatten().unwrap_or_default();
                if g1.is_empty() || g2.is_empty() || g3.is_empty() {
                    continue;
                }
                let rep = format!("{g2}2{g3}");
                t = replace_first(&t, &g1, &rep);
            }
            text = t;
        }
        // 上游 normalize_nsw 末尾：text.lstrip("^").rstrip("$")
        let trimmed = text.trim_start_matches('^');
        trimmed.trim_end_matches('$').to_string()
    }

    /// 上游 TextNorm.__call__（默认参数：全部 False）。
    pub fn text_norm(text: &str) -> String {
        let t = normalize_nsw(text);
        t.chars()
            .map(|c| if PUNCS.contains(c) { ',' } else { c })
            .collect()
    }
}
// =========================================================================== //
// 公开 API：LyricTokenizer
// =========================================================================== //

/// 歌词分词器（上游 VoiceBpeTokenizer 的逐字移植）。
pub struct LyricTokenizer {
    bpe: Bpe,
    pinyin: Pinyin,
}

/// 数据目录的定位顺序：
///   1. 环境变量 NEURON_ACESTEP_DATA_DIR
///   2. 可执行文件旁边的 data/acestep（或 ../data/acestep）
///   3. 编译期的仓库内路径（<manifest>/src/music/acestep/data）
pub fn builtin_data_dir() -> std::path::PathBuf {
    if let Ok(p) = std::env::var("NEURON_ACESTEP_DATA_DIR") {
        if !p.is_empty() {
            return std::path::PathBuf::from(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let cands = [
                dir.join("data").join("acestep"),
                dir.join("..").join("data").join("acestep"),
                dir.join("..").join("..").join("src").join("music").join("acestep").join("data"),
            ];
            for c in cands {
                if c.join("lyric_bpe.txt").exists() {
                    return c;
                }
            }
        }
    }
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("music")
        .join("acestep")
        .join("data")
}

impl LyricTokenizer {
    /// 从 src/music/acestep/data/ 下的数据文件装载。
    pub fn from_builtin() -> Result<Self> {
        Self::from_dir(&builtin_data_dir())
    }

    /// 从指定目录装载（测试/探针用）。
    pub fn from_dir(dir: &std::path::Path) -> Result<Self> {
        let bpe = Bpe::load(&dir.join("lyric_bpe.txt"))?;
        let pinyin = Pinyin::load(dir)?;
        Ok(Self { bpe, pinyin })
    }

    /// 对齐官方 VoiceBpeTokenizer.encode(text, lang)。
    ///
    /// 口径：
    ///   * lang 先按 "-" 切 region（"zh-cn" -> "zh"）
    ///   * preprocess_text：清洗（multilingual_cleaners）+ 中文再走拼音转写
    ///   * 前缀 "[lang]"（zh 变 "zh-cn"）
    ///   * 空格全换成 "[SPACE]"
    ///   * BPE
    pub fn encode(&self, text: &str, lang: &str) -> Result<Vec<u32>> {
        let lang = lang.split('-').next().unwrap_or(lang);
        let txt = self.preprocess_text(text, lang)?;
        let lang = if lang == "zh" { "zh-cn" } else { lang };
        let txt = format!("[{lang}]{txt}");
        let txt = txt.replace(' ', "[SPACE]");
        Ok(self.bpe.encode(&txt))
    }

    /// 上游 preprocess_text（本仓实现 en / zh 两族）。
    fn preprocess_text(&self, txt: &str, lang: &str) -> Result<String> {
        match lang {
            "en" | "zh" => {
                let mut t = multilingual_cleaners(txt, lang);
                if lang == "zh" {
                    t = self.pinyin.transliterate(&t);
                }
                Ok(t)
            }
            other => Err(candle::Error::Msg(format!(
                "语种 '{other}' 未实现（上游对未实现语种抛 NotImplementedError）"
            ))),
        }
    }

    /// 上游 preprocess_text（公开：给对账探针看清洗后的中间结果）。
    pub fn preprocess(&self, text: &str, lang: &str) -> Result<String> {
        self.preprocess_text(text, lang)
    }

    /// 上游 chinese_transliterate（公开给需要单独转写的调用方）。
    pub fn transliterate_chinese(&self, text: &str) -> String {
        self.pinyin.transliterate(text)
    }

    /// 逐字对齐官方 pipeline.tokenize_lyrics（**整首**歌词的 token 序列）。
    ///
    /// 口径（上游 pipeline_ace_step.py:438-469）：
    ///   * 逐行 strip；空行 ⇒ 只加 [2]
    ///   * 命中 structure_pattern（正则 \[.*?\]，**行首**匹配）的行 ⇒ 按 "en" 编码
    ///   * 其余行 ⇒ 按该行语种编码
    ///   * 每行编码后追加 [2]
    ///   * 整首以 [261] 开头
    ///
    /// **有记录偏离**：上游的语种判定用 py3langid（pipeline 的 get_lang）；
    /// 本仓**不引入 langid 模型**，改用确定性启发式
    /// 「行内含 CJK 汉字 ⇒ zh，否则 en」（见 line_language）。
    pub fn tokenize_lyrics(&self, lines: &[&str]) -> Result<Vec<u32>> {
        let mut ids: Vec<u32> = vec![261];
        for raw in lines {
            let line = raw.trim();
            if line.is_empty() {
                ids.push(2);
                continue;
            }
            let lang = if is_structure_line(line) {
                "en"
            } else {
                line_language(line)
            };
            let toks = self.encode(line, lang)?;
            ids.extend(toks);
            ids.push(2);
        }
        Ok(ids)
    }
}

/// 上游 structure_pattern = re.compile(r"\[.*?\]")，用的是 match（**行首**匹配）。
fn is_structure_line(line: &str) -> bool {
    line.starts_with('[') && line[1..].contains(']')
}

/// 语种启发式（有记录偏离，见 LyricTokenizer::tokenize_lyrics 的文档注释）。
fn line_language(line: &str) -> &'static str {
    if line.chars().any(is_han) {
        "zh"
    } else {
        "en"
    }
}

/// 自由函数形态的 tokenize_lyrics（用**内置**数据目录的一次性分词器）。
///
/// 与 LyricTokenizer::tokenize_lyrics 等价；给「不想自己管实例」的调用方用。
pub fn tokenize_lyrics(lines: &[&str]) -> Result<Vec<u32>> {
    static TOK: std::sync::OnceLock<std::result::Result<LyricTokenizer, String>> =
        std::sync::OnceLock::new();
    let res = TOK.get_or_init(|| LyricTokenizer::from_builtin().map_err(|e| e.to_string()));
    match res {
        Ok(t) => t.tokenize_lyrics(lines),
        Err(e) => Err(candle::Error::Msg(format!("装载内置歌词分词器失败: {e}"))),
    }
}

// =========================================================================== //
// 公开 API：LyricEncoder（Conformer 歌词编码器）
// =========================================================================== //

/// Conformer 歌词编码器（上游 ConformerEncoder 的 candle 移植）。
///
/// ACE-Step 的实例化参数（ace_step_transformer.py:290-292）：
///   LyricEncoder(input_size=lyric_hidden_size=1024, static_chunk_size=0)
/// 其余取 ConformerEncoder 默认值：
///   output_size=1024, attention_heads=16, linear_units=4096, num_blocks=6,
///   activation=swish(SiLU), normalize_before=True, use_cnn_module=False,
///   macaron_style=False, key_bias=True, pos_enc=rel_pos_espnet。
/// ⇒ **没有卷积模块**（权重表里也没有 conv_module.*）。
pub struct LyricEncoder {
    w: Weights,
    device: Device,
}

const LYRIC_HIDDEN: usize = 1024;
const LYRIC_HEADS: usize = 16;
const LYRIC_HEAD_DIM: usize = 64;
const LYRIC_BLOCKS: usize = 6;
/// EspnetRelPositionalEncoding 的 max_len（上游默认 5000）。
const REL_POS_MAX_LEN: usize = 5000;

impl LyricEncoder {
    pub fn new(w: Weights) -> Result<Self> {
        let device = w.device().clone();
        Ok(Self { w, device })
    }

    /// ids -> hidden states [L, 1024]
    pub fn forward(&self, ids: &[u32]) -> Result<Tensor> {
        let emb = self.w.tf32("lyric_embs.weight")?;
        let idx = Tensor::new(ids.to_vec(), &self.device)?;
        let x = emb.index_select(&idx, 0)?; // (T, D)
        self.encode(&x)
    }

    /// Conformer 主干（输入 [L, 1024]）。
    fn encode(&self, x: &Tensor) -> Result<Tensor> {
        let mut h = self.embed(x)?;
        // pos_enc：x * sqrt(d_model)；相对位置编码单独传给注意力
        let l = h.dim(0)?;
        let pos_emb = rel_pos_emb(l, LYRIC_HIDDEN, &self.device)?;
        h = h.affine(32.0f64, 0.0f64)?;
        // 6 层 Conformer
        for i in 0..LYRIC_BLOCKS {
            h = self.layer(i, &h, &pos_emb)?;
        }
        // after_norm（normalize_before=True）
        ops::layer_norm(
            &h,
            Some(&self.w.tf32("lyric_encoder.after_norm.weight")?),
            Some(&self.w.tf32("lyric_encoder.after_norm.bias")?),
            1e-5,
        )
    }

    /// embed.out = Sequential(Linear(1024,1024), LayerNorm(1024, eps=1e-5), Dropout)
    fn embed(&self, x: &Tensor) -> Result<Tensor> {
        let h = ops::linear(
            x,
            &self.w.tf32("lyric_encoder.embed.out.0.weight")?,
            Some(&self.w.tf32("lyric_encoder.embed.out.0.bias")?),
        )?;
        ops::layer_norm(
            &h,
            Some(&self.w.tf32("lyric_encoder.embed.out.1.weight")?),
            Some(&self.w.tf32("lyric_encoder.embed.out.1.bias")?),
            1e-5,
        )
    }

    /// 对账用：逐层中间态（名字 → 张量）
    pub fn forward_trace(&self, ids: &[u32]) -> Result<Vec<(String, Tensor)>> {
        let emb = self.w.tf32("lyric_embs.weight")?;
        let idx = Tensor::new(ids.to_vec(), &self.device)?;
        let x = emb.index_select(&idx, 0)?;
        let mut trace: Vec<(String, Tensor)> = Vec::new();
        let mut h = self.embed(&x)?;
        trace.push(("embed".to_string(), h.clone()));
        let l = h.dim(0)?;
        let pos_emb = rel_pos_emb(l, LYRIC_HIDDEN, &self.device)?;
        h = h.affine(32.0f64, 0.0f64)?;
        trace.push(("embed_scaled".to_string(), h.clone()));
        for i in 0..LYRIC_BLOCKS {
            let (attn, ff, out) = self.layer_trace(i, &h, &pos_emb)?;
            trace.push((format!("layer{i}.attn"), attn));
            trace.push((format!("layer{i}.ff"), ff));
            h = out;
            trace.push((format!("layer{i}"), h.clone()));
        }
        let out = ops::layer_norm(
            &h,
            Some(&self.w.tf32("lyric_encoder.after_norm.weight")?),
            Some(&self.w.tf32("lyric_encoder.after_norm.bias")?),
            1e-5,
        )?;
        trace.push(("after_norm".to_string(), out));
        Ok(trace)
    }

    /// 上游 ConformerEncoderLayer.forward（normalize_before=True，无 macaron、无 conv）。
    fn layer(&self, i: usize, x: &Tensor, pos_emb: &Tensor) -> Result<Tensor> {
        Ok(self.layer_trace(i, x, pos_emb)?.2)
    }

    /// 同 layer()，但额外返回层内中间态（对账用）：
    /// (attn 输出, ff 输出, 层输出)
    fn layer_trace(&self, i: usize, x: &Tensor, pos_emb: &Tensor) -> Result<(Tensor, Tensor, Tensor)> {
        let p = format!("lyric_encoder.encoders.{i}.");
        // self attention
        let residual = x.clone();
        let xn = ops::layer_norm(
            x,
            Some(&self.w.tf32(&format!("{p}norm_mha.weight"))?),
            Some(&self.w.tf32(&format!("{p}norm_mha.bias"))?),
            1e-5,
        )?;
        let attn = self.self_attn(&xn, pos_emb, &p)?;
        let mut h = residual.broadcast_add(&attn)?;
        // feed forward（ff_scale = 1.0）
        let residual = h.clone();
        let xn = ops::layer_norm(
            &h,
            Some(&self.w.tf32(&format!("{p}norm_ff.weight"))?),
            Some(&self.w.tf32(&format!("{p}norm_ff.bias"))?),
            1e-5,
        )?;
        let ff = self.feed_forward(&xn, &p)?;
        h = residual.broadcast_add(&ff)?;
        Ok((attn, ff, h))
    }

    /// 上游 RelPositionMultiHeadedAttention。
    fn self_attn(&self, x: &Tensor, pos_emb: &Tensor, p: &str) -> Result<Tensor> {
        // x 是 (T, D)（batch 恒为 1；上游的 pad_mask 全 1 ⇒ 注意力无 mask）
        let (t, _) = x.dims2()?;
        let b = 1usize;
        let h = LYRIC_HEADS;
        let dk = LYRIC_HEAD_DIM;
        let q = ops::linear(
            x,
            &self.w.tf32(&format!("{p}self_attn.linear_q.weight"))?,
            Some(&self.w.tf32(&format!("{p}self_attn.linear_q.bias"))?),
        )?
        .reshape((b, t, h, dk))?
        .transpose(1, 2)?;
        let k = ops::linear(
            x,
            &self.w.tf32(&format!("{p}self_attn.linear_k.weight"))?,
            Some(&self.w.tf32(&format!("{p}self_attn.linear_k.bias"))?),
        )?
        .reshape((b, t, h, dk))?
        .transpose(1, 2)?;
        let v = ops::linear(
            x,
            &self.w.tf32(&format!("{p}self_attn.linear_v.weight"))?,
            Some(&self.w.tf32(&format!("{p}self_attn.linear_v.bias"))?),
        )?
        .reshape((b, t, h, dk))?
        .transpose(1, 2)?
        .contiguous()?;
        // linear_pos：**无 bias**
        let p_len = pos_emb.dim(1)?;
        let pos = ops::linear(
            &pos_emb.reshape((p_len, LYRIC_HIDDEN))?,
            &self.w.tf32(&format!("{p}self_attn.linear_pos.weight"))?,
            None,
        )?
        .reshape((b, p_len, h, dk))?
        .transpose(1, 2)?;
        // q + pos_bias_u / pos_bias_v（(h, dk) 广播到 (b, t, h, dk)）
        let q2 = q.transpose(1, 2)?;
        let qu = q2
            .broadcast_add(&self.w.tf32(&format!("{p}self_attn.pos_bias_u"))?)?
            .transpose(1, 2)?
            .contiguous()?;
        let qv = q2
            .broadcast_add(&self.w.tf32(&format!("{p}self_attn.pos_bias_v"))?)?
            .transpose(1, 2)?
            .contiguous()?;
        let matrix_ac = qu.matmul(&k.transpose(2, 3)?.contiguous()?)?;
        let matrix_bd = qv.matmul(&pos.transpose(2, 3)?.contiguous()?)?;
        let matrix_bd = if matrix_ac.dims() != matrix_bd.dims() {
            rel_shift(&matrix_bd)?
        } else {
            matrix_bd
        };
        let scores = matrix_ac.broadcast_add(&matrix_bd)?.affine(1.0 / (dk as f64).sqrt(), 0.0)?;
        let attn = candle_nn::ops::softmax(&scores, 3)?;
        let ctx = attn.matmul(&v)?;
        let ctx = ctx.transpose(1, 2)?.reshape((t, h * dk))?;
        ops::linear(
            &ctx,
            &self.w.tf32(&format!("{p}self_attn.linear_out.weight"))?,
            Some(&self.w.tf32(&format!("{p}self_attn.linear_out.bias"))?),
        )
    }

    /// 上游 PositionwiseFeedForward（SiLU 激活）。
    fn feed_forward(&self, x: &Tensor, p: &str) -> Result<Tensor> {
        let h = ops::linear(
            x,
            &self.w.tf32(&format!("{p}feed_forward.w_1.weight"))?,
            Some(&self.w.tf32(&format!("{p}feed_forward.w_1.bias"))?),
        )?;
        let h = candle_nn::ops::silu(&h)?;
        ops::linear(
            &h,
            &self.w.tf32(&format!("{p}feed_forward.w_2.weight"))?,
            Some(&self.w.tf32(&format!("{p}feed_forward.w_2.bias"))?),
        )
    }
}

/// 上游 RelPositionMultiHeadedAttention.rel_shift（**按索引逐字复刻**）。
///
/// 输入 (b, h, t, 2t-1) ⇒ 输出 (b, h, t, t)。
/// 上游是 zero-pad + reshape + slice 的组合；这里直接算下标映射，语义逐字相同。
fn rel_shift(x: &Tensor) -> Result<Tensor> {
    let (b, h, t, p) = x.dims4()?;
    debug_assert_eq!(p, 2 * t - 1, "rel_shift 的输入宽度应是 2t-1");
    let src = x.to_dtype(DType::F32)?.contiguous()?.flatten_all()?.to_vec1::<f32>()?;
    let mut out = vec![0f32; b * h * t * t];
    for bi in 0..b {
        for hi in 0..h {
            for i in 0..t {
                for j in 0..t {
                    // x_padded2 -> x3 -> view_as 的下标映射
                    let mp = (i * p + j) / t;
                    let n = (i * p + j) % t;
                    let k = (mp + 1) * t + n;
                    let i_row = k / (2 * t);
                    let col = k % (2 * t);
                    let v = if col == 0 {
                        0.0
                    } else {
                        src[((bi * h + hi) * t + i_row) * p + (col - 1)]
                    };
                    out[((bi * h + hi) * t + i) * t + j] = v;
                }
            }
        }
    }
    Tensor::from_vec(out, (b, h, t, t), x.device())
}

/// 上游 EspnetRelPositionalEncoding 的相对位置编码（切片后的那一段）。
///
/// 上游：pe 是在 max_len=5000 上算好的（长 2*5000-1），
/// 然后 pos_emb = pe[:, 4999-size+1 : 4999+size]（长度 2*size-1）。
fn rel_pos_emb(size: usize, d_model: usize, device: &Device) -> Result<Tensor> {
    let p = 2 * size - 1;
    let mut div_term = Vec::with_capacity(d_model / 2);
    // 上游：div_term = exp(arange(0, d_model, 2) * -(log(10000)/d_model))
    //        ⇒ 频率是 **2i**（不是 i）✓
    for i in 0..(d_model / 2) {
        div_term.push((-(10000f64).ln() / d_model as f64 * (2 * i) as f64).exp() as f32);
    }
    let mut data = vec![0f32; p * d_model];
    for j in 0..p {
        // 上游 pos_emb = pe[:, pe.size(1)//2 - size + 1 : pe.size(1)//2 + size]
        //   ⇒ pe.size(1)//2 == REL_POS_MAX_LEN - 1（pe 长 2*max_len-1）
        //   ⇒ 切片**起点**是全局下标 (REL_POS_MAX_LEN - size)，不是 0。
        // j 是切片内下标 ⇒ 对应的全局下标 g = REL_POS_MAX_LEN - size + j。
        // pe = cat([flip(pe_positive), pe_negative[1:]])：
        //   g <  max_len ⇒ 正半轴，位置 = (max_len-1) - g = size-1-j
        //   g >= max_len ⇒ 负半轴，幅度 = g - (max_len-1) = j-size+1（sin 取负）
        let g = REL_POS_MAX_LEN - size + j;
        let (magnitude, negative) = if g < REL_POS_MAX_LEN {
            ((REL_POS_MAX_LEN - 1 - g) as f32, false)
        } else {
            ((g - (REL_POS_MAX_LEN - 1)) as f32, true)
        };
        for d in 0..d_model {
            let ang = magnitude * div_term[d / 2];
            // 上游：pe_negative[:, 0::2] = sin(-1 * position * div_term)
            //       pe_negative[:, 1::2] = cos(-1 * position * div_term)
            // ⇒ **只有 sin 取负**（cos 是偶函数）✓
            let mut v = if d % 2 == 0 { ang.sin() } else { ang.cos() };
            if negative && d % 2 == 0 {
                v = -v;
            }
            data[j * d_model + d] = v;
        }
    }
    Tensor::from_vec(data, (1, p, d_model), device)
}
// =========================================================================== //
// 判据：上游 lyric_tokenizer.py **自带的官方测试期望值**（逐字抄自上游源码）
// =========================================================================== //

#[cfg(test)]
mod tests {
    use super::*;

    /// 上游 test_expand_numbers_multilingual 里 en / zh 的九条（其余语种本仓未实现）。
    const OFFICIAL_NUMBERS: &[(&str, &str, &str)] = &[
        ("In 12.5 seconds.", "In twelve point five seconds.", "en"),
        ("There were 50 soldiers.", "There were fifty soldiers.", "en"),
        ("This is a 1st test", "This is a first test", "en"),
        ("That will be $20 sir.", "That will be twenty dollars sir.", "en"),
        ("That will be 20€ sir.", "That will be twenty euro sir.", "en"),
        (
            "That will be 20.15€ sir.",
            "That will be twenty euro, fifteen cents sir.",
            "en",
        ),
        ("That's 100,000.5.", "That's one hundred thousand point five.", "en"),
        ("在12.5秒内", "在十二点五秒内", "zh"),
        ("有50名士兵", "有五十名士兵", "zh"),
    ];

    /// 上游 test_abbreviations_multilingual 里的 en 两条。
    const OFFICIAL_ABBREVIATIONS: &[(&str, &str, &str)] = &[
        ("Hello Mr. Smith.", "Hello mister Smith.", "en"),
        ("Dr. Jones is here.", "doctor Jones is here.", "en"),
    ];

    /// 上游 test_symbols_multilingual 里的 en / zh 两条。
    const OFFICIAL_SYMBOLS: &[(&str, &str, &str)] = &[
        ("I have 14% battery", "I have 14 percent battery", "en"),
        ("我的电量为 14%", "我的电量为 14 百分之", "zh"),
    ];

    #[test]
    fn official_numbers_multilingual() {
        for (input, want, lang) in OFFICIAL_NUMBERS {
            let got = expand_numbers_multilingual(input, lang);
            assert_eq!(&got, want, "numbers[{lang}] {input:?}");
        }
    }

    #[test]
    fn official_abbreviations_multilingual() {
        for (input, want, lang) in OFFICIAL_ABBREVIATIONS {
            let got = expand_abbreviations_multilingual(input, lang);
            assert_eq!(&got, want, "abbrev[{lang}] {input:?}");
        }
    }

    #[test]
    fn official_symbols_multilingual() {
        for (input, want, lang) in OFFICIAL_SYMBOLS {
            let got = expand_symbols_multilingual(input, lang);
            assert_eq!(&got, want, "symbols[{lang}] {input:?}");
        }
    }

    /// 三条货币正则都必须**可编译且能命中**。
    /// （曾经 EUR 那条静默失配：「编译失败就跳过」的写法会把 20€ 变成 twenty€。）
    #[test]
    fn currency_patterns_compile_and_hit() {
        let samples = ["20£", "20$", "20€"];
        for ((pat, _), text) in CURRENCY_PATTERNS.iter().zip(samples) {
            let re = Regex::new(pat);
            assert!(re.is_ok(), "货币正则应可编译: {pat} -> {:?}", re.err());
            let chars: Vec<char> = text.chars().collect();
            let hits = re.unwrap().find_all_groups(&chars);
            assert_eq!(hits.len(), 1, "货币正则应命中一次: {pat} on {text:?}");
            assert_eq!(hits[0][0].as_deref(), Some(text));
        }
    }

    /// 上游 EspnetRelPositionalEncoding 的 pe 构造（小维度复刻）：
    /// 上游 pe 长 2*max_len-1，pos_emb = pe[:, pe.size(1)//2 - size + 1 : pe.size(1)//2 + size]。
    /// 这条判据钉住**切片下标映射**（曾经把切片内下标当成 pe 的全局下标 ⇒ 全错）。
    #[test]
    fn rel_pos_emb_matches_upstream_construction() {
        let d_model = 8usize;
        let max_len = 5000usize;
        let size = 5usize;
        let mut div_term = vec![0f32; d_model / 2];
        for i in 0..(d_model / 2) {
            div_term[i] =
                (-(10000f64).ln() / d_model as f64 * (2 * i) as f64).exp() as f32;
        }
        let enc = |pos: f32, neg: bool| -> Vec<f32> {
            let mut v = vec![0f32; d_model];
            for d in 0..d_model {
                let ang = pos * div_term[d / 2];
                v[d] = if d % 2 == 0 {
                    if neg {
                        -ang.sin()
                    } else {
                        ang.sin()
                    }
                } else {
                    ang.cos()
                };
            }
            v
        };
        // pe = cat([flip(pe_positive), pe_negative[1:]])
        let mut pe: Vec<Vec<f32>> = Vec::with_capacity(2 * max_len - 1);
        for j in 0..max_len {
            pe.push(enc((max_len - 1 - j) as f32, false));
        }
        for j in 1..max_len {
            pe.push(enc(j as f32, true));
        }
        let start = pe.len() / 2 - size + 1;
        let end = pe.len() / 2 + size;
        let expect: Vec<f32> = pe[start..end].iter().flatten().copied().collect();

        let got = rel_pos_emb(size, d_model, &candle::Device::Cpu)
            .unwrap()
            .to_dtype(candle::DType::F32)
            .unwrap()
            .contiguous()
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();
        assert_eq!(got.len(), expect.len());
        for (i, (a, b)) in got.iter().zip(expect.iter()).enumerate() {
            assert!((a - b).abs() <= 1e-6, "rel_pos 第 {i} 个：{a} vs {b}");
        }
    }
}
