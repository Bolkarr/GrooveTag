// Sample one Hann window per half-second on the first channel. Never modify
// the decoded stream used for the archive hash.
const N: usize = 1024;
pub(super) struct Spectrum {
    pub engine: super::gpu::Engine,
    batch: Vec<f32>,
    rate: usize,
    stride: usize,
    skip: usize,
    data: Vec<u8>,
    windows: usize,
    total: f64,
    high: f64,
    hot: usize,
    ultrasonic: f64,
    pub chart: Vec<[u8; 32]>,
    step: usize,
    count: usize,
}
impl Spectrum {
    pub fn new(rate: u64, channels: u64) -> Self {
        Self {
            engine: Default::default(),
            batch: vec![],
            rate: rate as usize,
            stride: channels as usize * 4,
            skip: 0,
            data: vec![],
            windows: 0,
            total: 0.,
            high: 0.,
            hot: 0,
            ultrasonic: 0.,
            chart: vec![],
            step: 1,
            count: 0,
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
                self.batch.extend(
                    self.data.chunks_exact(self.stride).map(|f| {
                        i32::from_le_bytes(f[..4].try_into().unwrap()) as f32 / 2147483648.
                    }),
                );
                if self.batch.len() == 64 * N {
                    self.flush()
                }
                self.data.clear();
                self.skip = (self.rate / 2 - N) * self.stride;
            }
        }
    }
    pub(super) fn cpu(input: &[f32]) -> Vec<f64> {
        use std::f64::consts::TAU;
        let mut v = [(0., 0.); N];
        for (i, &value) in input.iter().enumerate() {
            let sample = value as f64;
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
        v[..=N / 2].iter().map(|(x, y)| x * x + y * y).collect()
    }
    fn flush(&mut self) {
        if self.batch.is_empty() {
            return;
        }
        let mut batch = std::mem::take(&mut self.batch);
        self.hot += batch
            .chunks_exact(N)
            .filter(|frame| {
                frame
                    .windows(3)
                    .any(|w| w.iter().all(|x| *x >= 0.99997) || w.iter().all(|x| *x <= -0.99997))
            })
            .count();
        let first = Self::cpu(&batch[..N]);
        if let Some(data) = self.engine.compute(&batch, &first) {
            for frame in data.chunks_exact(513) {
                self.record(frame.iter().map(|x| *x as f64))
            }
        } else {
            self.record(first.into_iter());
            for frame in batch[N..].chunks_exact(N) {
                self.record(Self::cpu(frame).into_iter())
            }
        }
        batch.clear();
        self.batch = batch;
    }
    fn record(&mut self, values: impl Iterator<Item = f64>) {
        let mut bands = [0f64; 32];
        let mut ultra = 0.;
        let mut energy = 0.;
        let mut upper = 0.;
        for (i, e) in values.enumerate().skip(1) {
            bands[(i - 1) / 16] += e;
            if i * self.rate >= 22050 * N {
                ultra += e;
            }
            energy += e;
            if i * self.rate >= N * 16000 {
                upper += e;
            }
        }
        if self.count.is_multiple_of(self.step) {
            if self.chart.len() == 128 {
                self.chart = self.chart.iter().step_by(2).copied().collect();
                self.step *= 2;
            }
            self.chart.push(
                bands.map(|e| {
                    ((10. * (e / 65536.).log10() + 90.) * 255. / 90.).clamp(0., 255.) as u8
                }),
            );
        }
        self.count += 1;
        if energy > 0.001 {
            self.ultrasonic += ultra;
            self.windows += 1;
            self.total += energy;
            self.high += upper;
        }
    }
    pub fn warning(&mut self) -> Option<String> {
        self.flush();
        let band = self.band();
        if self.hot == 0 {
            return band;
        }
        Some(format!(
            "Possible clipping in {} first-channel sample windows • check full-scale peaks. {}",
            self.hot,
            band.unwrap_or_default()
        ))
    }
    fn band(&self) -> Option<String> {
        if self.windows >= 10 && self.rate >= 88200 && self.ultrasonic < self.total * 1e-8 {
            return Some("Little energy above 22.05 kHz at high sample rate • possible upsampling or filtered master. First channel only, inconclusive.".into());
        }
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
#[test]
#[ignore = "run with VK_DRIVER_FILES pointing to a missing ICD"]
fn missing_driver_fallback() {
    let mut s = Spectrum::new(44100, 1);
    s.engine = super::gpu::Engine::new(true);
    let mut cpu = Spectrum::new(44100, 1);
    for i in 0..2 {
        let data: Vec<_> = (0..N * 8).map(|j| ((j + i) as f32 * 0.08).sin()).collect();
        s.batch = data.clone();
        cpu.batch = data;
        s.flush();
        cpu.flush();
        assert_eq!((s.total, s.high), (cpu.total, cpu.high));
        assert!(s.engine.status().contains("CPU fallback"));
        assert!(s.engine.status().contains("Vulkan"));
    }
}
#[test]
fn high_rate_chart() {
    let mut s = Spectrum::new(96000, 1);
    for _ in 0..512 {
        s.record((0..513).map(|i| if i == 40 { 100. } else { 0. }))
    }
    assert!(s.warning().unwrap().contains("upsampling"));
    assert_eq!(s.chart.len(), 128);
    assert!(s.chart[0][2] > 0);
    assert_eq!(s.chart[0][31], 0);
}
#[test]
fn peak_runs() {
    let mut s = Spectrum::new(44100, 1);
    s.batch = vec![0.; N];
    s.batch[10..13].fill(-1.);
    assert!(s.warning().unwrap().contains("clipping"));
}
