//! DEFLATE（RFC 1951）解码器 ＋ gzip（RFC 1952）容器 ＋ CRC-32。
//!
//! 为什么自带实现：运行物里绝大多数是 zip（nupkg 也是 zip）与 tar.gz，
//! 而 flate2 / zip / tar 这些 crate 在 Cargo.lock 里只是传递依赖
//! （本刀不许新增第三方依赖）⇒ ⇒ 这里手写一份可单测的解码器。
//!
//! 解码算法照 zlib 参考实现 "puff" 的规范位（canonical Huffman）写法，
//! 逐块喂字节、流式输出，不把整个输出留在栈上。

use std::fmt;

/// 解码错误。
#[derive(Debug)]
pub struct InflateError(pub String);

impl fmt::Display for InflateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "inflate: {}", self.0)
    }
}

impl std::error::Error for InflateError {}

fn err<T>(msg: impl Into<String>) -> Result<T, InflateError> {
    Err(InflateError(msg.into()))
}

// ------------------------------------------------------------------ bit reader

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit_buf: u32,
    bit_cnt: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        BitReader { data, pos: 0, bit_buf: 0, bit_cnt: 0 }
    }

    fn read_bit(&mut self) -> Result<u32, InflateError> {
        if self.bit_cnt == 0 {
            if self.pos >= self.data.len() {
                return err("数据在块边界前意外结束");
            }
            self.bit_buf = self.data[self.pos] as u32;
            self.pos += 1;
            self.bit_cnt = 8;
        }
        let bit = self.bit_buf & 1;
        self.bit_buf >>= 1;
        self.bit_cnt -= 1;
        Ok(bit)
    }

    fn read_bits(&mut self, need: u32) -> Result<u32, InflateError> {
        let mut val = 0u32;
        for i in 0..need {
            val |= self.read_bit()? << i;
        }
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        self.bit_buf = 0;
        self.bit_cnt = 0;
    }
}

// ------------------------------------------------------------ canonical huffman

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self, InflateError> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            if l as usize > 15 {
                return err("Huffman 码长越界");
            }
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        // 过完备 / 完备性检查
        let mut left = 1i32;
        for len in 1..16 {
            left <<= 1;
            left -= counts[len] as i32;
            if left < 0 {
                return err("Huffman 码表过完备");
            }
        }
        let mut offs = [0u16; 16];
        for len in 1..15 {
            offs[len + 1] = offs[len] + counts[len];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offs[l as usize] as usize] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Huffman { counts, symbols })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, InflateError> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..16 {
            code |= br.read_bit()? as i32;
            let count = self.counts[len] as i32;
            if code - first < count {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        err("Huffman 码字无效")
    }
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
];
const CLEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// 原始 DEFLATE 流解码（不含 gzip / zlib 头）。
pub fn inflate(data: &[u8]) -> Result<Vec<u8>, InflateError> {
    let mut br = BitReader::new(data);
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = br.read_bit()?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                br.align_to_byte();
                if br.pos + 4 > br.data.len() {
                    return err("stored 块头越界");
                }
                let len = u16::from_le_bytes([br.data[br.pos], br.data[br.pos + 1]]) as usize;
                let nlen = u16::from_le_bytes([br.data[br.pos + 2], br.data[br.pos + 3]]) as usize;
                if len ^ 0xffff != nlen {
                    return err("stored 块长度校验失败");
                }
                br.pos += 4;
                if br.pos + len > br.data.len() {
                    return err("stored 块数据越界");
                }
                out.extend_from_slice(&br.data[br.pos..br.pos + len]);
                br.pos += len;
            }
            1 => {
                let (lit, dist) = fixed_tables()?;
                inflate_block(&mut br, &lit, &dist, &mut out)?;
            }
            2 => {
                let hlit = br.read_bits(5)? as usize + 257;
                let hdist = br.read_bits(5)? as usize + 1;
                let hclen = br.read_bits(4)? as usize + 4;
                let mut clen = [0u8; 19];
                for i in 0..hclen {
                    clen[CLEN_ORDER[i]] = br.read_bits(3)? as u8;
                }
                let clen_tree = Huffman::new(&clen)?;
                let mut lengths = vec![0u8; hlit + hdist];
                let mut i = 0usize;
                while i < lengths.len() {
                    let sym = clen_tree.decode(&mut br)?;
                    match sym {
                        0..=15 => {
                            lengths[i] = sym as u8;
                            i += 1;
                        }
                        16 => {
                            if i == 0 {
                                return err("码长重复符号出现在起点");
                            }
                            let prev = lengths[i - 1];
                            let rep = 3 + br.read_bits(2)? as usize;
                            for _ in 0..rep {
                                if i >= lengths.len() {
                                    return err("码长重复越界");
                                }
                                lengths[i] = prev;
                                i += 1;
                            }
                        }
                        17 => {
                            let rep = 3 + br.read_bits(3)? as usize;
                            i += rep;
                            if i > lengths.len() {
                                return err("码长零串越界");
                            }
                        }
                        18 => {
                            let rep = 11 + br.read_bits(7)? as usize;
                            i += rep;
                            if i > lengths.len() {
                                return err("码长零串越界");
                            }
                        }
                        _ => return err("非法码长符号"),
                    }
                }
                let lit = Huffman::new(&lengths[..hlit])?;
                let dist = Huffman::new(&lengths[hlit..])?;
                inflate_block(&mut br, &lit, &dist, &mut out)?;
            }
            _ => return err("非法块类型"),
        }
        if last == 1 {
            break;
        }
    }
    Ok(out)
}

fn fixed_tables() -> Result<(Huffman, Huffman), InflateError> {
    let mut lit_lengths = [0u8; 288];
    for (i, slot) in lit_lengths.iter_mut().enumerate() {
        *slot = if i < 144 {
            8
        } else if i < 256 {
            9
        } else if i < 280 {
            7
        } else {
            8
        };
    }
    let dist_lengths = [5u8; 30];
    Ok((Huffman::new(&lit_lengths)?, Huffman::new(&dist_lengths)?))
}

fn inflate_block(
    br: &mut BitReader<'_>,
    lit: &Huffman,
    dist: &Huffman,
    out: &mut Vec<u8>,
) -> Result<(), InflateError> {
    loop {
        let sym = lit.decode(br)?;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Ok(()),
            257..=285 => {
                let idx = (sym - 257) as usize;
                let length = LENGTH_BASE[idx] as usize + br.read_bits(LENGTH_EXTRA[idx] as u32)? as usize;
                let dsym = dist.decode(br)? as usize;
                if dsym >= DIST_BASE.len() {
                    return err("距离符号越界");
                }
                let d = DIST_BASE[dsym] as usize + br.read_bits(DIST_EXTRA[dsym] as u32)? as usize;
                if d > out.len() {
                    return err("回溯距离超出已解出的数据");
                }
                let start = out.len() - d;
                for k in 0..length {
                    let byte = out[start + k];
                    out.push(byte);
                }
            }
            _ => return err("非法字面量/长度符号"),
        }
    }
}

// ------------------------------------------------------------------- gzip

/// gzip 容器解码（含 CRC-32 与长度校验）。
pub fn gunzip(data: &[u8]) -> Result<Vec<u8>, InflateError> {
    if data.len() < 18 {
        return err("gzip 数据过短");
    }
    if data[0] != 0x1f || data[1] != 0x8b {
        return err("gzip 魔数不对");
    }
    if data[2] != 8 {
        return err("gzip 只支持 deflate 方法");
    }
    let flg = data[3];
    let mut pos = 10usize;
    if flg & 0x04 != 0 {
        if pos + 2 > data.len() {
            return err("gzip FEXTRA 越界");
        }
        let xlen = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 2 + xlen;
    }
    if flg & 0x08 != 0 {
        while pos < data.len() && data[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if flg & 0x10 != 0 {
        while pos < data.len() && data[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if flg & 0x02 != 0 {
        pos += 2;
    }
    if pos + 8 > data.len() {
        return err("gzip 载荷越界");
    }
    let out = inflate(&data[pos..data.len() - 8])?;
    let crc_expected = u32::from_le_bytes([
        data[data.len() - 8],
        data[data.len() - 7],
        data[data.len() - 6],
        data[data.len() - 5],
    ]);
    let isize_expected =
        u32::from_le_bytes([
            data[data.len() - 4],
            data[data.len() - 3],
            data[data.len() - 2],
            data[data.len() - 1],
        ]) as usize;
    if crc32(&out) != crc_expected {
        return err("gzip CRC-32 校验失败");
    }
    if out.len() != isize_expected {
        return err("gzip 解出长度与头部声明不一致");
    }
    Ok(out)
}

// ------------------------------------------------------------------ crc-32

/// CRC-32（IEEE 802.3，多项式 0xEDB88320）。
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_known_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn inflate_handles_stored_block() {
        // BFINAL=1, BTYPE=00, LEN=3, NLEN=~3, "abc"
        let raw = [0x01, 0x03, 0x00, 0xFC, 0xFF, b'a', b'b', b'c'];
        assert_eq!(inflate(&raw).unwrap(), b"abc");
    }

    #[test]
    fn inflate_handles_fixed_huffman_block() {
        // zlib 压缩 "hello" 的固定 Huffman 块（手写位流）：
        // BFINAL=1 BTYPE=01，随后是字面量 h,e,l,l,o 与结束码 256。
        let raw = [0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00];
        assert_eq!(inflate(&raw).unwrap(), b"hello");
    }

    #[test]
    fn gunzip_rejects_bad_magic() {
        let bad = vec![0u8; 20];
        assert!(gunzip(&bad).is_err());
    }
}
