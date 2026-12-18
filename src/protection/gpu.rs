use anyhow::{ensure, Context, Result};
use std::sync::{Arc, Mutex};
use wgpu::{util::DeviceExt, *};
#[derive(Clone, Default)]
pub(super) struct Engine(Arc<Mutex<State>>);
#[derive(Default)]
enum State {
    #[default]
    Off,
    Pending,
    Ready(Box<Gpu>),
    Failed(String),
}
impl Engine {
    pub fn new(enabled: bool) -> Self {
        Self(Arc::new(Mutex::new(if enabled {
            State::Pending
        } else {
            State::Off
        })))
    }
    pub fn status(&self) -> String {
        let Ok(state) = self.0.try_lock() else {
            return "Processing spectral batch…".into();
        };
        match &*state{
 State::Failed(e)=>format!("CPU fallback • {e}. Check Vulkan drivers and /dev/dri permissions, then retry the scan or select CPU only."),
 State::Ready(g)=>format!("Vulkan • {}",g.name),
 State::Pending=>"Waiting for spectral samples".into(),
 State::Off=>String::new()
 }
    }
    pub fn compute(&self, input: &[f32], reference: &[f64]) -> Option<Vec<f32>> {
        let mut state = self.0.lock().unwrap();
        if matches!(*state, State::Off | State::Failed(_)) {
            return None;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<_> {
            if matches!(*state, State::Pending) {
                *state = State::Ready(Box::new(Gpu::new(false)?))
            }
            let State::Ready(g) = &*state else {
                unreachable!()
            };
            let values = g.run(input)?;
            validate(&values, reference)?;
            Ok(values)
        }))
        .unwrap_or_else(|p| {
            Err(anyhow::anyhow!(
                "Vulkan failure: {}",
                p.downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| p.downcast_ref::<&str>().copied())
                    .unwrap_or("driver panic")
            ))
        });
        match result {
            Ok(v) => Some(v),
            Err(e) => {
                *state = State::Failed(format!("{e:#}"));
                None
            }
        }
    }
}
fn validate(out: &[f32], reference: &[f64]) -> Result<()> {
    ensure!(
        out.len() >= 513 && out.iter().all(|x| x.is_finite() && *x >= 0.),
        "Invalid Vulkan output"
    );
    let delta: f64 = out
        .iter()
        .zip(reference)
        .map(|(x, y)| (*x as f64 - y).abs())
        .sum();
    ensure!(
        delta <= reference.iter().sum::<f64>() * 0.001 + 1e-8,
        "Vulkan spectrum disagrees with CPU"
    );
    Ok(())
}
struct Gpu {
    name: String,
    d: Device,
    q: Queue,
    p: ComputePipeline,
}
impl Gpu {
    fn new(software: bool) -> Result<Self> {
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::VULKAN,
            ..Default::default()
        });
        let a = instance
            .enumerate_adapters(Backends::VULKAN)
            .into_iter()
            .find(|a| software || a.get_info().device_type != DeviceType::Cpu)
            .context("No hardware Vulkan adapter detected")?;
        let (d, q) = pollster::block_on(a.request_device(&DeviceDescriptor::default(), None))?;
        let module = d.create_shader_module(include_wgsl!("fft.wgsl"));
        let p = d.create_compute_pipeline(&ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        Ok(Self {
            name: a.get_info().name,
            d,
            q,
            p,
        })
    }
    fn run(&self, input: &[f32]) -> Result<Vec<f32>> {
        let n = input.len() / 1024;
        let size = (n * 513 * 4) as u64;
        let d = &self.d;
        let src = d.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(input),
            usage: BufferUsages::STORAGE,
        });
        let buf = |usage| {
            d.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let dst = buf(BufferUsages::STORAGE | BufferUsages::COPY_SRC);
        let read = buf(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.p.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: src.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: dst.as_entire_binding(),
                },
            ],
        });
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.p);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(n as u32, 1, 1);
        }
        enc.copy_buffer_to_buffer(&dst, 0, &read, 0, size);
        self.q.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        read.slice(..).map_async(MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        d.poll(Maintain::Wait);
        rx.recv()??;
        let data = read.slice(..).get_mapped_range();
        Ok(bytemuck::cast_slice(&data).to_vec())
    }
}
#[test]
#[ignore = "requires Vulkan ICD"]
fn vulkan_fft() {
    let g = Gpu::new(true).unwrap();
    let data: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.123).sin()).collect();
    let out = g.run(&data).unwrap();
    for (a, b) in out.chunks(513).zip(data.chunks(1024)) {
        validate(a, &super::spectrum::Spectrum::cpu(b)).unwrap()
    }
}
#[test]
fn invalid_output() {
    assert!(validate(&[f32::NAN; 513], &[0.; 513]).is_err());
    assert!(validate(&[0.; 513], &[1.; 513]).is_err());
}
