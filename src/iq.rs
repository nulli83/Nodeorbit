use std::f64::consts::PI;

/// One complex IQ sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    fn add(self, o: Complex) -> Complex {
        Complex { re: self.re + o.re, im: self.im + o.im }
    }
    fn sub(self, o: Complex) -> Complex {
        Complex { re: self.re - o.re, im: self.im - o.im }
    }
    fn mul(self, o: Complex) -> Complex {
        Complex {
            re: self.re * o.re - self.im * o.im,
            im: self.re * o.im + self.im * o.re,
        }
    }
    pub fn power(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
}

/// Reads interleaved little-endian 32-bit float IQ pairs, the layout GNU Radio
/// and most SDR tools write as `.cf32` or `.fc32`.
pub fn read_cf32(bytes: &[u8]) -> Result<Vec<Complex>, String> {
    if !bytes.len().is_multiple_of(8) {
        return Err("file length is not a multiple of 8 bytes".to_string());
    }
    let (pairs, _) = bytes.as_chunks::<8>();
    Ok(pairs
        .iter()
        .map(|c| {
            let re = f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64;
            let im = f32::from_le_bytes([c[4], c[5], c[6], c[7]]) as f64;
            Complex { re, im }
        })
        .collect())
}

/// Reads interleaved unsigned 8-bit IQ pairs, the layout `rtl_sdr` writes.
/// Each byte is centred on 127.5 and scaled to roughly -1.0 to 1.0.
pub fn read_u8(bytes: &[u8]) -> Result<Vec<Complex>, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err("file length is not a multiple of 2 bytes".to_string());
    }
    let scale = |b: u8| (f64::from(b) - 127.5) / 127.5;
    let (pairs, _) = bytes.as_chunks::<2>();
    Ok(pairs
        .iter()
        .map(|c| Complex { re: scale(c[0]), im: scale(c[1]) })
        .collect())
}

/// Sample layouts that `for_each_block` understands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    Cf32,
    U8,
}

impl Format {
    pub fn parse(text: &str) -> Result<Format, String> {
        match text {
            "cf32" => Ok(Format::Cf32),
            "u8" => Ok(Format::U8),
            other => Err(format!("unknown format {other}, use cf32 or u8")),
        }
    }

    fn bytes_per_sample(self) -> usize {
        match self {
            Format::Cf32 => 8,
            Format::U8 => 2,
        }
    }
}

/// Reads `block` samples at a time from `reader` and calls `visit` with each
/// full block, so memory use stays at one block however long the recording.
/// A final partial block is dropped. Returns the number of blocks visited.
pub fn for_each_block<R: std::io::Read>(
    mut reader: R,
    format: Format,
    block: usize,
    mut visit: impl FnMut(usize, &[Complex]) -> Result<(), String>,
) -> Result<usize, String> {
    if block == 0 {
        return Err("block size must be positive".to_string());
    }
    let mut buf = vec![0u8; block * format.bytes_per_sample()];
    let mut index = 0usize;
    loop {
        match reader.read_exact(&mut buf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("read failed: {e}")),
        }
        let samples = match format {
            Format::Cf32 => read_cf32(&buf)?,
            Format::U8 => read_u8(&buf)?,
        };
        visit(index, &samples)?;
        index += 1;
    }
    Ok(index)
}

/// In-place iterative radix-2 FFT. `data.len()` must be a power of two.
pub fn fft(data: &mut [Complex]) -> Result<(), String> {
    let n = data.len();
    if n == 0 || !n.is_power_of_two() {
        return Err("FFT length must be a power of two".to_string());
    }

    // Bit-reversal permutation.
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            data.swap(i, j);
        }
    }

    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f64;
        let w_len = Complex { re: angle.cos(), im: angle.sin() };
        for start in (0..n).step_by(len) {
            let mut w = Complex { re: 1.0, im: 0.0 };
            for k in 0..len / 2 {
                let even = data[start + k];
                let odd = data[start + k + len / 2].mul(w);
                data[start + k] = even.add(odd);
                data[start + k + len / 2] = even.sub(odd);
                w = w.mul(w_len);
            }
        }
        len <<= 1;
    }
    Ok(())
}

/// Frequency in hertz of the strongest component of `block`, using a Hann
/// window and an FFT zero-padded to the next power of two. The result is
/// signed, in the range (-rate/2, rate/2]. Resolution is `rate / padded_len`.
pub fn peak_frequency_hz(block: &[Complex], rate_hz: f64) -> Result<f64, String> {
    if block.is_empty() {
        return Err("empty block".to_string());
    }
    if rate_hz <= 0.0 {
        return Err("sample rate must be positive".to_string());
    }
    let n = block.len();
    let padded = n.next_power_of_two();
    let mut data = vec![Complex { re: 0.0, im: 0.0 }; padded];
    for (i, s) in block.iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / (n as f64 - 1.0).max(1.0)).cos();
        data[i] = Complex { re: s.re * w, im: s.im * w };
    }
    fft(&mut data)?;

    let (mut best, mut best_power) = (0usize, -1.0f64);
    for (k, bin) in data.iter().enumerate() {
        let p = bin.power();
        if p > best_power {
            best_power = p;
            best = k;
        }
    }
    let signed = if best < padded / 2 { best as f64 } else { best as f64 - padded as f64 };
    Ok(signed * rate_hz / padded as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq_hz: f64, rate_hz: f64, n: usize) -> Vec<Complex> {
        (0..n)
            .map(|i| {
                let phase = 2.0 * PI * freq_hz * i as f64 / rate_hz;
                Complex { re: phase.cos(), im: phase.sin() }
            })
            .collect()
    }

    #[test]
    fn fft_of_impulse_is_flat() {
        let mut data = vec![Complex { re: 0.0, im: 0.0 }; 8];
        data[0] = Complex { re: 1.0, im: 0.0 };
        fft(&mut data).unwrap();
        for bin in data {
            assert!((bin.re - 1.0).abs() < 1e-12 && bin.im.abs() < 1e-12);
        }
    }

    #[test]
    fn fft_rejects_non_power_of_two() {
        let mut data = vec![Complex { re: 0.0, im: 0.0 }; 6];
        assert!(fft(&mut data).is_err());
    }

    #[test]
    fn finds_positive_tone() {
        let rate = 48_000.0;
        let block = tone(1234.5, rate, 4096);
        let f = peak_frequency_hz(&block, rate).unwrap();
        assert!((f - 1234.5).abs() < rate / 4096.0 * 1.5, "got {f}");
    }

    #[test]
    fn finds_negative_tone() {
        let rate = 48_000.0;
        let block = tone(-5000.0, rate, 4096);
        let f = peak_frequency_hz(&block, rate).unwrap();
        assert!((f + 5000.0).abs() < rate / 4096.0 * 1.5, "got {f}");
    }

    #[test]
    fn reads_cf32_pairs() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1.0f32.to_le_bytes());
        bytes.extend_from_slice(&(-2.0f32).to_le_bytes());
        let samples = read_cf32(&bytes).unwrap();
        assert_eq!(samples, vec![Complex { re: 1.0, im: -2.0 }]);
    }

    #[test]
    fn reads_u8_pairs_centred_on_zero() {
        let samples = read_u8(&[0, 255, 128, 128]).unwrap();
        assert!((samples[0].re + 1.0).abs() < 1e-9);
        assert!((samples[0].im - 1.0).abs() < 1e-2);
        assert!(samples[1].re.abs() < 1e-2 && samples[1].im.abs() < 1e-2);
    }

    #[test]
    fn streams_blocks_and_drops_partial_tail() {
        let rate = 48_000.0;
        let mut bytes = Vec::new();
        for i in 0..(4096 * 2 + 100) {
            let phase = 2.0 * PI * 1234.5 * i as f64 / rate;
            bytes.extend_from_slice(&(phase.cos() as f32).to_le_bytes());
            bytes.extend_from_slice(&(phase.sin() as f32).to_le_bytes());
        }
        let mut freqs = Vec::new();
        let blocks = for_each_block(&bytes[..], Format::Cf32, 4096, |_, samples| {
            freqs.push(peak_frequency_hz(samples, rate)?);
            Ok(())
        })
        .unwrap();
        assert_eq!(blocks, 2);
        assert_eq!(freqs.len(), 2);
        assert!(freqs.iter().all(|f| (f - 1230.5).abs() < 1.0));
    }

    #[test]
    fn rejects_unknown_format_name() {
        assert!(Format::parse("wav").is_err());
        assert_eq!(Format::parse("u8").unwrap(), Format::U8);
    }

    #[test]
    fn rejects_odd_length_u8() {
        assert!(read_u8(&[0u8; 3]).is_err());
    }

    #[test]
    fn rejects_truncated_cf32() {
        assert!(read_cf32(&[0u8; 5]).is_err());
    }
}
