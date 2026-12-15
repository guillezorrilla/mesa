//! uqr 0.1.3's renderSVG and renderUnicodeCompact as phone/qr.ts `linkQr` calls them: a link as a QR
//! code in byte mode, error correction L with no boost, the mask by the least penalty (Nayuki's
//! generator, which uqr ports), and a border of 2.

/// ECC_CODEWORDS_PER_BLOCK and NUM_ERROR_CORRECTION_BLOCKS, level L, by version.
const ECC_L: [usize; 41] = [
    0, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30,
    30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
];
const BLOCKS_L: [usize; 41] = [
    0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14,
    15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25,
];
const BORDER: usize = 2;

fn raw_modules(ver: usize) -> usize {
    let mut result = (16 * ver + 128) * ver + 64;
    if ver >= 2 {
        let align = ver / 7 + 2;
        result -= (25 * align - 10) * align - 55;
        if ver >= 7 {
            result -= 36;
        }
    }
    result
}

fn data_codewords(ver: usize) -> usize {
    raw_modules(ver) / 8 - ECC_L[ver] * BLOCKS_L[ver]
}

fn rs_multiply(x: u8, y: u8) -> u8 {
    let mut z: u32 = 0;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x11d);
        z ^= ((u32::from(y) >> i) & 1) * u32::from(x);
    }
    z as u8
}

fn rs_divisor(degree: usize) -> Vec<u8> {
    let mut result = vec![0u8; degree];
    result[degree - 1] = 1;
    let mut root = 1u8;
    for _ in 0..degree {
        for j in 0..degree {
            result[j] = rs_multiply(result[j], root);
            if j + 1 < degree {
                result[j] ^= result[j + 1];
            }
        }
        root = rs_multiply(root, 2);
    }
    result
}

fn rs_remainder(data: &[u8], divisor: &[u8]) -> Vec<u8> {
    let mut result = vec![0u8; divisor.len()];
    for b in data {
        let factor = b ^ result.remove(0);
        result.push(0);
        for (r, coef) in result.iter_mut().zip(divisor) {
            *r ^= rs_multiply(*coef, factor);
        }
    }
    result
}

struct Code {
    size: usize,
    version: usize,
    dark: Vec<Vec<bool>>,
    function: Vec<Vec<bool>>,
}

impl Code {
    fn set(&mut self, x: usize, y: usize, dark: bool) {
        self.dark[y][x] = dark;
        self.function[y][x] = true;
    }

    fn format_bits(&mut self, mask: u32) {
        // Level L's format bits are 1.
        let data = (1 << 3) | mask;
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = ((data << 10) | rem) ^ 0x5412;
        let bit = |i: usize| (bits >> i) & 1 != 0;
        for i in 0..=5 {
            self.set(8, i, bit(i));
        }
        self.set(8, 7, bit(6));
        self.set(8, 8, bit(7));
        self.set(7, 8, bit(8));
        for i in 9..15 {
            self.set(14 - i, 8, bit(i));
        }
        let size = self.size;
        for i in 0..8 {
            self.set(size - 1 - i, 8, bit(i));
        }
        for i in 8..15 {
            self.set(8, size - 15 + i, bit(i));
        }
        self.set(8, size - 8, true);
    }

    fn version_bits(&mut self) {
        if self.version < 7 {
            return;
        }
        let mut rem = self.version as u32;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1f25);
        }
        let bits = ((self.version as u32) << 12) | rem;
        for i in 0..18 {
            let dark = (bits >> i) & 1 != 0;
            let (a, b) = (self.size - 11 + i % 3, i / 3);
            self.set(a, b, dark);
            self.set(b, a, dark);
        }
    }

    fn finder(&mut self, x: i64, y: i64) {
        for dy in -4i64..=4 {
            for dx in -4i64..=4 {
                let dist = dx.abs().max(dy.abs());
                let (xx, yy) = (x + dx, y + dy);
                if (0..self.size as i64).contains(&xx) && (0..self.size as i64).contains(&yy) {
                    self.set(xx as usize, yy as usize, dist != 2 && dist != 4);
                }
            }
        }
    }

    fn alignment(&mut self, x: usize, y: usize) {
        for dy in -2i64..=2 {
            for dx in -2i64..=2 {
                let dark = dx.abs().max(dy.abs()) != 1;
                self.set((x as i64 + dx) as usize, (y as i64 + dy) as usize, dark);
            }
        }
    }

    fn alignment_positions(&self) -> Vec<usize> {
        if self.version == 1 {
            return vec![];
        }
        let count = self.version / 7 + 2;
        let step = if self.version == 32 {
            26
        } else {
            (self.version * 4 + 4).div_ceil(count * 2 - 2) * 2
        };
        let mut result = vec![6];
        let mut pos = self.size - 7;
        while result.len() < count {
            result.insert(1, pos);
            pos -= step;
        }
        result
    }

    fn function_patterns(&mut self) {
        for i in 0..self.size {
            self.set(6, i, i % 2 == 0);
            self.set(i, 6, i % 2 == 0);
        }
        let far = self.size as i64 - 4;
        self.finder(3, 3);
        self.finder(far, 3);
        self.finder(3, far);
        let positions = self.alignment_positions();
        let n = positions.len();
        for i in 0..n {
            for j in 0..n {
                if !(i == 0 && j == 0 || i == 0 && j == n - 1 || i == n - 1 && j == 0) {
                    self.alignment(positions[i], positions[j]);
                }
            }
        }
        self.format_bits(0);
        self.version_bits();
    }

    fn interleave(&self, data: &[u8]) -> Vec<u8> {
        let (blocks, ecc) = (BLOCKS_L[self.version], ECC_L[self.version]);
        let raw = raw_modules(self.version) / 8;
        let short = blocks - raw % blocks;
        let short_len = raw / blocks;
        let divisor = rs_divisor(ecc);
        let mut all = Vec::new();
        let mut k = 0;
        for i in 0..blocks {
            let len = short_len - ecc + usize::from(i >= short);
            let mut block = data[k..k + len].to_vec();
            k += len;
            let rem = rs_remainder(&block, &divisor);
            if i < short {
                block.push(0);
            }
            block.extend(rem);
            all.push(block);
        }
        let mut result = Vec::new();
        for i in 0..all[0].len() {
            for (j, block) in all.iter().enumerate() {
                if i != short_len - ecc || j >= short {
                    result.push(block[i]);
                }
            }
        }
        result
    }

    fn codewords(&mut self, data: &[u8]) {
        let mut i = 0;
        let mut right = self.size as i64 - 1;
        while right >= 1 {
            if right == 6 {
                right = 5;
            }
            for vert in 0..self.size {
                for j in 0..2 {
                    let x = (right - j) as usize;
                    let upward = (right + 1) & 2 == 0;
                    let y = if upward { self.size - 1 - vert } else { vert };
                    if !self.function[y][x] && i < data.len() * 8 {
                        self.dark[y][x] = (data[i >> 3] >> (7 - (i & 7))) & 1 != 0;
                        i += 1;
                    }
                }
            }
            right -= 2;
        }
    }

    fn mask(&mut self, mask: u32) {
        for y in 0..self.size {
            for x in 0..self.size {
                let invert = match mask {
                    0 => (x + y) % 2 == 0,
                    1 => y % 2 == 0,
                    2 => x % 3 == 0,
                    3 => (x + y) % 3 == 0,
                    4 => (x / 3 + y / 2) % 2 == 0,
                    5 => x * y % 2 + x * y % 3 == 0,
                    6 => (x * y % 2 + x * y % 3) % 2 == 0,
                    _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
                };
                if !self.function[y][x] && invert {
                    self.dark[y][x] = !self.dark[y][x];
                }
            }
        }
    }

    fn add_history(&self, mut run: usize, history: &mut [usize; 7]) {
        if history[0] == 0 {
            run += self.size;
        }
        history.copy_within(0..6, 1);
        history[0] = run;
    }

    fn count_patterns(history: &[usize; 7]) -> usize {
        let n = history[1];
        let core =
            n > 0 && history[2] == n && history[3] == n * 3 && history[4] == n && history[5] == n;
        usize::from(core && history[0] >= n * 4 && history[6] >= n)
            + usize::from(core && history[6] >= n * 4 && history[0] >= n)
    }

    fn terminate(&self, color: bool, mut run: usize, history: &mut [usize; 7]) -> usize {
        if color {
            self.add_history(run, history);
            run = 0;
        }
        run += self.size;
        self.add_history(run, history);
        Self::count_patterns(history)
    }

    fn line_penalty(&self, at: impl Fn(usize) -> bool) -> usize {
        let mut result = 0;
        let mut color = false;
        let mut run = 0;
        let mut history = [0usize; 7];
        for i in 0..self.size {
            if at(i) == color {
                run += 1;
                if run == 5 {
                    result += 3;
                } else if run > 5 {
                    result += 1;
                }
            } else {
                self.add_history(run, &mut history);
                if !color {
                    result += Self::count_patterns(&history) * 40;
                }
                color = at(i);
                run = 1;
            }
        }
        result + self.terminate(color, run, &mut history) * 40
    }

    fn penalty(&self) -> usize {
        let mut result = 0;
        for y in 0..self.size {
            result += self.line_penalty(|x| self.dark[y][x]);
        }
        for x in 0..self.size {
            result += self.line_penalty(|y| self.dark[y][x]);
        }
        for y in 0..self.size - 1 {
            for x in 0..self.size - 1 {
                let c = self.dark[y][x];
                if c == self.dark[y][x + 1]
                    && c == self.dark[y + 1][x]
                    && c == self.dark[y + 1][x + 1]
                {
                    result += 3;
                }
            }
        }
        let dark: usize = self.dark.iter().flatten().filter(|d| **d).count();
        let total = self.size * self.size;
        let k = (dark * 20).abs_diff(total * 10).div_ceil(total) - 1;
        result + k * 10
    }
}

/// encode(link, {ecc: 'L', border: 2}).data: the modules with their border, dark true; `None`
/// for a link longer than version 40 holds.
fn modules(link: &str) -> Option<Vec<Vec<bool>>> {
    // makeSegments: a link holds lower-case letters, so it is never numeric or alphanumeric.
    let bytes = link.as_bytes();
    let mut version = 1;
    loop {
        let count_bits = if version < 10 { 8 } else { 16 };
        let fits = bytes.len() < 1 << count_bits;
        if fits && 4 + count_bits + bytes.len() * 8 <= data_codewords(version) * 8 {
            break;
        }
        if version >= 40 {
            return None;
        }
        version += 1;
    }
    let mut bits: Vec<u8> = Vec::new();
    let append = |val: usize, len: usize, bits: &mut Vec<u8>| {
        for i in (0..len).rev() {
            bits.push(((val >> i) & 1) as u8);
        }
    };
    append(4, 4, &mut bits);
    append(bytes.len(), if version < 10 { 8 } else { 16 }, &mut bits);
    for b in bytes {
        append(usize::from(*b), 8, &mut bits);
    }
    let capacity = data_codewords(version) * 8;
    append(0, 4.min(capacity - bits.len()), &mut bits);
    append(0, (8 - bits.len() % 8) % 8, &mut bits);
    let mut pad = 0xec;
    while bits.len() < capacity {
        append(pad, 8, &mut bits);
        pad ^= 0xec ^ 0x11;
    }
    let mut data = vec![0u8; bits.len().div_ceil(8)];
    for (i, b) in bits.iter().enumerate() {
        data[i >> 3] |= b << (7 - (i & 7));
    }
    let size = version * 4 + 17;
    let mut code = Code {
        size,
        version,
        dark: vec![vec![false; size]; size],
        function: vec![vec![false; size]; size],
    };
    code.function_patterns();
    let all = code.interleave(&data);
    code.codewords(&all);
    let mut best = (usize::MAX, 0);
    for mask in 0..8 {
        code.mask(mask);
        code.format_bits(mask);
        let penalty = code.penalty();
        if penalty < best.0 {
            best = (penalty, mask);
        }
        code.mask(mask);
    }
    code.mask(best.1);
    code.format_bits(best.1);
    let wide = size + BORDER * 2;
    let mut out = vec![vec![false; wide]; wide];
    for (y, row) in code.dark.iter().enumerate() {
        out[y + BORDER][BORDER..BORDER + size].copy_from_slice(row);
    }
    Some(out)
}

/// `linkQr`: the SVG and the terminal's block characters.
pub fn link_qr(link: &str) -> Option<(String, String)> {
    let data = modules(link)?;
    let size = data.len();
    let px = size * 10;
    let mut paths = String::new();
    for (row, line) in data.iter().enumerate() {
        for (col, dark) in line.iter().enumerate() {
            if *dark {
                paths += &format!("M{},{}h10v10h-10z", col * 10, row * 10);
            }
        }
    }
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {px} {px}\"><rect fill=\"white\" width=\"{px}\" height=\"{px}\"/><path fill=\"black\" d=\"{paths}\"/></svg>"
    );
    // Past the last row counts as dark, as getDataAt's default does.
    let at = |x: usize, y: usize| data.get(y).is_none_or(|r| r[x]);
    let lines: Vec<String> = (0..size)
        .step_by(2)
        .map(|row| {
            (0..size)
                .map(|col| match (at(col, row), at(col, row + 1)) {
                    (false, false) => '\u{2588}',
                    (false, true) => '\u{2580}',
                    (true, false) => '\u{2584}',
                    (true, true) => ' ',
                })
                .collect()
        })
        .collect();
    Some((svg, lines.join("\n")))
}
