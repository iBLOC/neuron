# -*- coding: utf-8 -*-
"""
生成 ACE-Step 歌词链路的数据文件（**不联网**，全部由本机已装的 pypinyin + 上游官方文件生成）。

产出（写到 <repo>/src/music/acestep/data/）：
  1. pinyin_phrase.txt   —— 词组 -> 拼音（pypinyin 词组库口径，TONE3 + 轻声记 5）
  2. pinyin_char.txt     —— 单字 -> 拼音（pypinyin 单字库口径，TONE3 + 轻声记 5）
  3. lyric_bpe.txt       —— 歌词 BPE 词表 + merge 排名（由上游官方 vocab.json 转写）

用法：
    python scripts/gen-acestep-lyric-data.py

口径来源（逐字）：
  * 上游官方 tokenizer：ace_step/models/lyrics_utils/lyric_tokenizer.py
        chinese_transliterate() = pypinyin.pinyin(text, style=Style.TONE3,
                                                    heteronym=False,
                                                    neutral_tone_with_five=True)
        再把每个结果取第 0 项、**直接拼接**（不加分隔符）。
  * pypinyin 分词：pypinyin/seg/simpleseg.py:seg() -> pypinyin/seg/mmseg.py:Seg.cut()
        （strict 模式 no_non_phrases=True：**只吐词库里真有的词**，否则退化成单字）
  * pypinyin 转换：pypinyin/converter.py:DefaultConverter._phrase_pinyin()
        词组命中 PHRASES_DICT -> 用词库给的读音；否则逐字查 PINYIN_DICT。
  * TONE3 + 轻声记 5：pypinyin/contrib/neutral_tone.py:NeutralToneWith5Mixin
        （TONE3 落在 NUMBER_AT_END -> 无数字时直接补 "5"）

本脚本同时做**自校验**：用上面复刻的分词 + 查表算法，
与 pypinyin 官方 chinese_transliterate 在大样本上逐字比对，不一致就退出码非 0。
"""
import hashlib
import json
import os
import random
import sys

import pypinyin
from pypinyin import Style, pinyin
from pypinyin.constants import PHRASES_DICT, PINYIN_DICT, RE_HANS
from pypinyin.converter import UltimateConverter

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
OUT_DIR = os.path.join(REPO, "src", "music", "acestep", "data")

# 上游官方文件（ace_step 仓内的歌词工具目录）
UPSTREAM_LYRICS_DIR = r"C:\t\acestep-probe\src\repo\acestep\models\lyrics_utils"
UPSTREAM_VOCAB_JSON = os.path.join(UPSTREAM_LYRICS_DIR, "vocab.json")

CONV = UltimateConverter(v_to_u=False, neutral_tone_with_five=True)


# --------------------------------------------------------------------------- #
# 1. 拼音表
# --------------------------------------------------------------------------- #
def _tone3_of(piece):
    """按上游口径把一个词组/单字转成 TONE3（轻声记 5），返回**拼接后**的字符串。

    对齐上游 chinese_transliterate 的 "".join([p[0] for p in pinyin(...)]):
    每个字一个读音，读音之间**没有分隔符**。
    """
    res = CONV.convert(piece, Style.TONE3, False, "default", True)
    out = []
    for item in res:
        if not item:
            continue
        out.append(item[0])
    return "".join(out)


def build_pinyin_tables():
    """返回 (phrases, chars)：dict[str, str]。"""
    phrases = {}
    for phrase in PHRASES_DICT:
        py = _tone3_of(phrase)
        if py:
            phrases[phrase] = py
    chars = {}
    for code in PINYIN_DICT:
        ch = chr(code)
        py = _tone3_of(ch)
        if py:
            chars[ch] = py
    return phrases, chars


# --------------------------------------------------------------------------- #
# 2. 分词复刻（pypinyin/seg/simpleseg.py + seg/mmseg.py，strict 模式）
# --------------------------------------------------------------------------- #
class PrefixSet(object):
    """pypinyin.seg.mmseg.PrefixSet 的等价实现。"""

    def __init__(self, words):
        self._set = set()
        for word in words:
            for index in range(len(word)):
                self._set.add(word[: index + 1])

    def __contains__(self, key):
        return key in self._set


def mmseg_cut(text, prefix_set):
    """pypinyin.seg.mmseg.Seg.cut（no_non_phrases=True）的等价实现。"""
    remain = text
    while remain:
        matched = ""
        last_valid_word = ""
        last_valid_index = 0
        broke = False
        for index in range(len(remain)):
            word = remain[: index + 1]
            if word in prefix_set:
                matched = word
                if word in PHRASES_DICT:
                    last_valid_word = word
                    last_valid_index = index + 1
            else:
                broke = True
                break
        if broke:
            if last_valid_word:
                yield last_valid_word
                remain = remain[last_valid_index:]
            else:
                yield remain[0]
                remain = remain[1:]
        else:
            if last_valid_word:
                yield last_valid_word
                remain = remain[last_valid_index:]
            else:
                if remain not in PHRASES_DICT:
                    for x in remain:
                        yield x
                else:
                    yield remain
                break


def simple_seg(chars):
    """pypinyin.seg.simpleseg._seg：按「是不是汉字」切成连续段。"""
    s = ""
    ret = []
    flag = 0
    for n, c in enumerate(chars):
        if RE_HANS.match(c):
            if n == 0:
                flag = 0
            if flag == 0:
                s += c
            else:
                ret.append(s)
                flag = 0
                s = c
        else:
            if n == 0:
                flag = 1
            if flag == 1:
                s += c
            else:
                ret.append(s)
                flag = 1
                s = c
    ret.append(s)
    return ret


def seg_pieces(hans, prefix_set):
    """pypinyin.seg.simpleseg.seg 的等价实现。"""
    ret = []
    for x in simple_seg(hans):
        if not RE_HANS.match(x):
            ret.append(x)
        else:
            ret.extend(list(mmseg_cut(x, prefix_set)))
    return ret


def transliterate(text, phrases, chars, prefix_set):
    """本脚本侧对 chinese_transliterate 的复刻（Rust 侧实现的是同一套口径）。"""
    out = []
    for piece in seg_pieces(text, prefix_set):
        if not RE_HANS.match(piece):
            out.append(piece)
            continue
        if piece in phrases:
            out.append(phrases[piece])
            continue
        for ch in piece:
            out.append(chars.get(ch, ""))
    return "".join(out)


def official_transliterate(text):
    """上游 chinese_transliterate 的逐字等价（官方调用口径）。"""
    return "".join(
        [p[0] for p in pinyin(text, style=Style.TONE3, heteronym=False,
                              neutral_tone_with_five=True)]
    )


# --------------------------------------------------------------------------- #
# 3. BPE 数据（上游官方 vocab.json -> 紧凑文本）
# --------------------------------------------------------------------------- #
def _escape(tok):
    """转义制表/换行/控制字符（词表里真有 2 个控制字符 token）。"""
    out = []
    for ch in tok:
        o = ord(ch)
        if ch == "\\":
            out.append("\\\\")
        elif ch == "\t":
            out.append("\\t")
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif o < 0x20 or o == 0x7F:
            out.append("\\x%02x" % o)
        else:
            out.append(ch)
    return "".join(out)


def build_bpe_lines(vocab_json_path):
    with open(vocab_json_path, "r", encoding="utf-8") as f:
        doc = json.load(f)
    model = doc["model"]
    assert model["type"] == "BPE", model["type"]
    vocab = model["vocab"]
    merges = model["merges"]
    added = doc["added_tokens"]

    lines = []
    lines.append("# lyric_bpe.txt —— ACE-Step 歌词 BPE 数据（由上游官方 vocab.json 转写）")
    lines.append("# 来源: %s" % vocab_json_path.replace("\\", "/"))
    with open(vocab_json_path, "rb") as f:
        lines.append("# 来源 sha256: %s" % hashlib.sha256(f.read()).hexdigest())
    lines.append("# 生成脚本: scripts/gen-acestep-lyric-data.py（可复现）")
    lines.append("#")
    lines.append("# 行格式:")
    lines.append("#   [VOCAB]   <id>\\t<token>        token 已转义（\\t \\n \\r \\\\ \\xNN）")
    lines.append("#   [MERGES]  <rank>\\t<a>\\t<b>     merge 的排名 = 行内 rank（0 起，贪心用）")
    lines.append("#   [ADDED]   <id>\\t<token>        added_tokens（tokenizers 库的 added vocabulary）")
    lines.append("#")
    lines.append("# 说明: tokenizers 库格式的 vocab.json 里 merges 是空格分隔字符串（\"t h\"），")
    lines.append("#       这里拆成两列；本仓 Rust 侧手写 BPE，不引入 tokenizers crate。")
    lines.append("#")
    lines.append("[VOCAB]")
    for tok, tid in sorted(vocab.items(), key=lambda kv: kv[1]):
        lines.append("%d\t%s" % (tid, _escape(tok)))
    lines.append("[MERGES]")
    for rank, m in enumerate(merges):
        assert m.count(" ") == 1, repr(m)
        a, b = m.split(" ")
        lines.append("%d\t%s\t%s" % (rank, _escape(a), _escape(b)))
    lines.append("[ADDED]")
    for a in added:
        lines.append("%d\t%s" % (a["id"], _escape(a["content"])))
    return lines


# --------------------------------------------------------------------------- #
# 4. 自校验
# --------------------------------------------------------------------------- #
def self_check(phrases, chars, prefix_set):
    random.seed(20261212)
    samples = []

    # (a) 词组本身
    samples.extend(list(PHRASES_DICT.keys())[:8000])
    # (b) 随机汉字串
    han_pool = list(chars.keys())
    for _ in range(4000):
        n = random.randint(1, 12)
        samples.append("".join(random.choice(han_pool) for _ in range(n)))
    # (c) 混合串（汉字 + 拉丁 + 标点 + 数字）
    latin = list("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 ,.!?-'、，")
    for _ in range(2000):
        parts = []
        for _ in range(random.randint(1, 8)):
            if random.random() < 0.5:
                parts.append("".join(random.choice(han_pool) for _ in range(random.randint(1, 4))))
            else:
                parts.append("".join(random.choice(latin) for _ in range(random.randint(1, 6))))
        samples.append("".join(parts))

    bad = 0
    for s in samples:
        mine = transliterate(s, phrases, chars, prefix_set)
        gold = official_transliterate(s)
        if mine != gold:
            bad += 1
            if bad <= 10:
                print("MISMATCH: %r\n  mine=%r\n  gold=%r" % (s, mine, gold), file=sys.stderr)
    print("self_check: %d samples, %d mismatches" % (len(samples), bad))
    return bad


def main():
    os.makedirs(OUT_DIR, exist_ok=True)

    phrases, chars = build_pinyin_tables()
    prefix_set = PrefixSet(phrases.keys())

    bad = self_check(phrases, chars, prefix_set)
    if bad:
        print("FATAL: pinyin 复刻与 pypinyin 不一致（%d 处）" % bad, file=sys.stderr)
        return 2

    phrase_path = os.path.join(OUT_DIR, "pinyin_phrase.txt")
    with open(phrase_path, "w", encoding="utf-8", newline="\n") as f:
        f.write("# pinyin_phrase.txt —— pypinyin 词组库 -> 拼音（TONE3，轻声记 5）\n")
        f.write("# 来源: pypinyin %s 的 phrases_dict.json（PHRASES_DICT，%d 条）\n"
                % (pypinyin.__version__, len(phrases)))
        f.write("# 生成脚本: scripts/gen-acestep-lyric-data.py（可复现）\n")
        f.write("#\n")
        f.write("# 行格式: <词组>\\t<拼音>\n")
        f.write("#   词组：1..N 个汉字（pypinyin 词组库原键）\n")
        f.write("#   拼音：逐字读音**直接拼接**（无分隔符），TONE3 风格（zhong1），轻声记 5（ma5）\n")
        f.write("#   取值口径 = 上游 chinese_transliterate 的 \"\".join([p[0] for p in pinyin(...)])\n")
        for phrase in sorted(phrases.keys()):
            f.write("%s\t%s\n" % (phrase, phrases[phrase]))

    char_path = os.path.join(OUT_DIR, "pinyin_char.txt")
    with open(char_path, "w", encoding="utf-8", newline="\n") as f:
        f.write("# pinyin_char.txt —— pypinyin 单字库 -> 拼音（TONE3，轻声记 5）\n")
        f.write("# 来源: pypinyin %s 的 pinyin_dict.json（PINYIN_DICT，%d 条）\n"
                % (pypinyin.__version__, len(chars)))
        f.write("# 生成脚本: scripts/gen-acestep-lyric-data.py（可复现）\n")
        f.write("#\n")
        f.write("# 行格式: <单字>\\t<拼音>\n")
        f.write("#   单字：一个汉字（pypinyin 单字库原键）\n")
        f.write("#   拼音：该字的读音（TONE3：zhong1；轻声记 5：ma5；ü 记 v：lv4）\n")
        for ch in sorted(chars.keys()):
            f.write("%s\t%s\n" % (ch, chars[ch]))

    bpe_lines = build_bpe_lines(UPSTREAM_VOCAB_JSON)
    bpe_path = os.path.join(OUT_DIR, "lyric_bpe.txt")
    with open(bpe_path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(bpe_lines) + "\n")

    for path in (phrase_path, char_path, bpe_path):
        print("wrote %s (%d bytes)" % (path, os.path.getsize(path)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
