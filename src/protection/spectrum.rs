// Sample one Hann window per half-second on the first channel. Never modify
// the decoded stream used for the archive hash.
const N: usize = 1024;
pub(super) struct Spectrum {
    rate: usize,
    stride: usize,
    skip: usize,
    data: Vec<u8>,
    windows: usize,
    total: f64,
    high: f64,
}
impl Spectrum {
    pub fn new(rate: u64, channels: u64) -> Self {
        Self {
            rate: rate as usize,
            stride: channels as usize * 4,
            skip: 0,
            data: vec![],
            windows: 0,
            total: 0.,
            high: 0.,
        }
    }
    pub fn observe(&mut self, mut bytes: &[u8]) {
        if self.rate < 44100 || self.stride > 128 {
            return;
        }
        while !bytes.is_empty() {
            let skip = self.skip.min(bytes.len());
            bytes = &bytes[skip..];
            self.skip -= skip;
            let take = bytes.len().min(N * self.stride - self.data.len());
            self.data.extend_from_slice(&bytes[..take]);
            bytes = &bytes[take..];
            if self.data.len() == N * self.stride {
                self.window();
                self.data.clear();
                self.skip = (self.rate / 2 - N) * self.stride;
            }
        }
    }
    fn window(&mut self) {
        use std::f64::consts::TAU;
        let mut v = [(0., 0.); N];
        for (i, frame) in self.data.chunks_exact(self.stride).enumerate() {
            let sample = i32::from_le_bytes(frame[..4].try_into().unwrap()) as f64 / 2147483648.;
            let j = i.reverse_bits() >> (usize::BITS - N.ilog2());
            v[j].0 = sample * (0.5 - 0.5 * (TAU * i as f64 / N as f64).cos());
        }
        for power in 1..=N.ilog2() {
            let width = 1 << power;
            let (s, c) = (-TAU / width as f64).sin_cos();
            for block in v.chunks_exact_mut(width) {
                let (mut x, mut y) = (1., 0.);
                for k in 0..width / 2 {
                    let (a, b) = block[k];
                    let (r, i) = block[k + width / 2];
                    let (u, w) = (x * r - y * i, x * i + y * r);
                    block[k] = (a + u, b + w);
                    block[k + width / 2] = (a - u, b - w);
                    (x, y) = (x * c - y * s, y * c + x * s);
                }
            }
        }
        let mut energy = 0.;
        let mut upper = 0.;
        for (i, (x, y)) in v[..=N / 2].iter().enumerate().skip(1) {
            let e = x * x + y * y;
            energy += e;
            if i * self.rate >= N * 16000 {
                upper += e;
            }
        }
        if energy > 0.001 {
            self.windows += 1;
            self.total += energy;
            self.high += upper;
        }
    }
    pub fn warning(&self) -> Option<String> {
        (self.windows>=10 && self.high<self.total*1e-6).then(||format!("Very little energy above 16 kHz in {} sampled windows • first channel only. Mastering or instrumentation can explain this. No proof of transcoding.",self.windows))
    }
}
#[test]
fn low_band_is_advisory() {
    for (hz, warn) in [(0., false), (1100., true), (18300., false)] {
        let mut s = Spectrum::new(44100, 2);
        let mut audio = vec![];
        for i in 0..44100 * 6 {
            audio.extend_from_slice(
                &(((std::f64::consts::TAU * hz * i as f64 / 44100.).sin() * 1e9) as i32)
                    .to_le_bytes(),
            );
            audio.extend_from_slice(&[0; 4]);
        }
        for chunk in audio.chunks(337) {
            s.observe(chunk)
        }
        assert_eq!(s.warning().is_some(), warn);
    }
}
