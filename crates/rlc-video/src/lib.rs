//! wgpu YUV plane presentation; the window stays on the event-loop thread.
#![forbid(unsafe_code)]
use rlc_core::{ColorMatrix, MediaError, Result, VideoFrame};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    textures: Option<[wgpu::Texture; 3]>,
    bind_group: Option<wgpu::BindGroup>,
    dimensions: (u32, u32),
    aspect: f64,
}
fn backend(e: impl std::fmt::Display) -> MediaError {
    MediaError::Backend(e.to_string())
}
impl Renderer {
    pub fn new(window: Arc<Window>) -> Result<Self> {
        pollster::block_on(Self::init(window))
    }
    async fn init(window: Arc<Window>) -> Result<Self> {
        let size = window.inner_size();
        let descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        let backends = descriptor.backends;
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(window).map_err(backend)?;
        let preferred = std::env::var("RLC_GPU_NAME").ok();
        let mut candidates: Vec<_> = instance
            .enumerate_adapters(backends)
            .await
            .into_iter()
            .filter(|adapter| adapter.is_surface_supported(&surface))
            .collect();
        candidates.sort_by_key(|adapter| {
            let info = adapter.get_info();
            adapter_priority(&info.name, info.device_type, preferred.as_deref())
        });
        let mut selected = None;
        for adapter in candidates {
            let info = adapter.get_info();
            match adapter
                .request_device(&wgpu::DeviceDescriptor::default())
                .await
            {
                Ok((device, queue)) => {
                    selected = Some((adapter, device, queue));
                    break;
                }
                Err(error) => {
                    tracing::warn!(gpu = %info.name, %error, "GPU unavailable; trying next compatible adapter")
                }
            }
        }
        let (adapter, device, queue) =
            selected.ok_or_else(|| backend("no compatible GPU could create a device"))?;
        let info = adapter.get_info();
        if preferred
            .as_ref()
            .is_some_and(|name| !info.name.to_lowercase().contains(&name.to_lowercase()))
        {
            tracing::warn!(requested = ?preferred, selected = %info.name, "requested GPU unavailable; using fallback");
        }
        tracing::info!(gpu = %info.name, backend = ?info.backend, driver = %info.driver, device_type = ?info.device_type, "render adapter");
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| backend("surface has no supported format"))?;
        // Shader output is already gamma-encoded YUV-derived RGB.
        if let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| {
                matches!(
                    f,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
        {
            config.format = format;
        }
        surface.configure(&device, &config);
        let mut entries = Vec::new();
        for binding in 0..3 {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            });
        }
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        });
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("YUV planes"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("YUV conversion"),
            source: wgpu::ShaderSource::Wgsl(include_str!("yuv.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("YUV presentation"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&[0f32; 16]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Ok(Self {
            device,
            queue,
            surface,
            config,
            pipeline,
            layout,
            uniform,
            sampler,
            textures: None,
            bind_group: None,
            dimensions: (0, 0),
            aspect: 1.0,
        })
    }
    pub fn viewport(&self) -> (f32, f32, f32, f32) {
        let (width, height) = (self.config.width as f64, self.config.height as f64);
        let (w, h) = if width / height > self.aspect {
            (height * self.aspect, height)
        } else {
            (width, width / self.aspect)
        };
        (
            ((width - w) / 2.0) as f32,
            ((height - h) / 2.0) as f32,
            w as f32,
            h as f32,
        )
    }
    pub fn clear(&mut self) {
        self.bind_group = None;
        self.textures = None;
        self.dimensions = (0, 0);
    }
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            let limit = self.device.limits().max_texture_dimension_2d;
            self.config.width = width.min(limit);
            self.config.height = height.min(limit);
            self.surface.configure(&self.device, &self.config);
        }
    }
    pub fn upload(&mut self, frame: &VideoFrame) -> Result<()> {
        frame.validate(self.device.limits().max_texture_dimension_2d)?;
        if self.dimensions != (frame.width, frame.height) {
            let textures = std::array::from_fn(|i| {
                let (width, height) = plane_size(frame.width, frame.height, i);
                self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("YUV plane"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                })
            });
            let views = textures
                .each_ref()
                .map(|t| t.create_view(&Default::default()));
            self.bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&views[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&views[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[2]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: self.uniform.as_entire_binding(),
                    },
                ],
            }));
            self.textures = Some(textures);
            self.dimensions = (frame.width, frame.height);
        }
        for (i, texture) in self
            .textures
            .as_ref()
            .expect("textures initialized")
            .iter()
            .enumerate()
        {
            let (width, height) = plane_size(frame.width, frame.height, i);
            self.queue.write_texture(
                texture.as_image_copy(),
                &frame.planes[i],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(frame.strides[i] as u32),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::cast_slice(&conversion(frame.matrix, frame.full_range)),
        );
        self.aspect = frame.aspect;
        Ok(())
    }
    pub fn render_video(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("video"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if let Some(group) = &self.bind_group {
            let (width, height) = (self.config.width as f64, self.config.height as f64);
            let (w, h) = if width / height > self.aspect {
                (height * self.aspect, height)
            } else {
                (width, width / self.aspect)
            };
            pass.set_viewport(
                ((width - w) / 2.0) as f32,
                ((height - h) / 2.0) as f32,
                w as f32,
                h as f32,
                0.0,
                1.0,
            );
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    pub fn present(&mut self) -> Result<()> {
        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(())
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(backend("surface validation failed"))
            }
        };
        let view = output.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.render_video(&mut encoder, &view);
        self.queue.submit([encoder.finish()]);
        self.queue.present(output);
        Ok(())
    }
}
fn plane_size(width: u32, height: u32, index: usize) -> (u32, u32) {
    if index == 0 {
        (width, height)
    } else {
        (width.div_ceil(2), height.div_ceil(2))
    }
}
fn conversion(matrix: ColorMatrix, full: bool) -> [f32; 16] {
    let (kr, kb) = match matrix {
        ColorMatrix::Bt601 => (0.299, 0.114),
        ColorMatrix::Bt709 => (0.2126, 0.0722),
        ColorMatrix::Bt2020 => (0.2627, 0.0593),
    };
    let kg = 1.0 - kr - kb;
    let y = if full { 1.0 } else { 255.0 / 219.0 };
    let c = if full { 1.0 } else { 255.0 / 224.0 };
    [
        y,
        0.0,
        2.0 * (1.0 - kr) * c,
        0.0,
        y,
        -2.0 * kb * (1.0 - kb) / kg * c,
        -2.0 * kr * (1.0 - kr) / kg * c,
        0.0,
        y,
        2.0 * (1.0 - kb) * c,
        0.0,
        0.0,
        if full { 0.0 } else { -16.0 / 255.0 },
        -128.0 / 255.0,
        -128.0 / 255.0,
        0.0,
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limited_range_black_white_and_odd_planes() {
        let m = conversion(ColorMatrix::Bt709, false);
        assert!((m[0] * (16.0 / 255.0 + m[12])).abs() < 0.00001);
        assert!((m[0] * (235.0 / 255.0 + m[12]) - 1.0).abs() < 0.00001);
        assert_eq!(plane_size(65, 49, 1), (33, 25));
    }
}

fn adapter_priority(name: &str, kind: wgpu::DeviceType, preferred: Option<&str>) -> (bool, u8) {
    let mismatch =
        preferred.is_some_and(|preferred| !name.to_lowercase().contains(&preferred.to_lowercase()));
    let rank = match kind {
        wgpu::DeviceType::IntegratedGpu => 0,
        wgpu::DeviceType::DiscreteGpu => 1,
        wgpu::DeviceType::VirtualGpu => 2,
        wgpu::DeviceType::Cpu => 3,
        wgpu::DeviceType::Other => 4,
    };
    (mismatch, rank)
}

#[cfg(test)]
mod adapter_tests {
    use super::*;
    #[test]
    fn explicit_gpu_wins_and_missing_preference_falls_back_to_integrated() {
        let mut adapters = [
            ("NVIDIA", wgpu::DeviceType::DiscreteGpu),
            ("Intel", wgpu::DeviceType::IntegratedGpu),
        ];
        adapters.sort_by_key(|(name, kind)| adapter_priority(name, *kind, Some("nvidia")));
        assert_eq!(adapters[0].0, "NVIDIA");
        adapters.sort_by_key(|(name, kind)| {
            adapter_priority(name, *kind, Some("sleeping-unavailable-gpu"))
        });
        assert_eq!(adapters[0].0, "Intel");
    }
}
