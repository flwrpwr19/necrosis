//! Offscreen native rendering of the layout crate's paint commands.

mod atlas;
mod mount;
mod native_motion;
mod raster;
mod scene;
mod shaping;
mod typography;
mod widgets;

pub use mount::{NativeFrame, NativeProgram, NativeSurface, PulseValue};
pub use necrosis_motion::MotionPreference;
pub use raster::{GlyphBitmap, GlyphFormat, RasterizedGlyph};
pub use shaping::{ShapedText, TextError, TextStyle, TextSystem};
pub use widgets::{
    AccessibilityAction, AccessibilityNode, AccessibilityRole, AccessibilityTree, Widget,
    WidgetAction, WidgetEvent, WidgetKey, WidgetTree,
};

#[cfg(feature = "window")]
mod native;
#[cfg(feature = "window")]
mod window_input;
#[cfg(feature = "window")]
pub use native::{Presentation, WindowRenderer};
#[cfg(feature = "window")]
pub use window_input::WindowInput;

use atlas::Atlas;
use necrosis_layout::Paint;
use scene::{linear_color, Damage, Scene};
use wgpu::util::DeviceExt;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    InvalidGeometry,
    DeviceLimit,
    GlyphsUnavailable,
    UnsupportedGlyphFormat,
    Text(TextError),
    NoFrame,
    ReadbackFailed,
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidGeometry => "invalid render dimensions or paint geometry",
            Self::DeviceLimit => "frame exceeds a GPU device limit",
            Self::GlyphsUnavailable => "glyph runs require the originating text system",
            Self::UnsupportedGlyphFormat => "the GPU atlas does not support subpixel glyph masks",
            Self::Text(error) => return error.fmt(f),
            Self::NoFrame => "no frame has been submitted",
            Self::ReadbackFailed => "GPU readback failed",
        })
    }
}

impl std::error::Error for RenderError {}

/// Owns an offscreen sRGB target and the last submitted scene.
pub struct OffscreenRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    clear_pipeline: wgpu::RenderPipeline,
    frame: Option<Frame>,
    mask_atlas: Atlas,
    color_atlas: Atlas,
}

struct Frame {
    scene: Scene,
    texture: wgpu::Texture,
}

impl OffscreenRenderer {
    /// Create a renderer on a device supporting vertex-stage storage buffers.
    #[must_use]
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Necrosis rounded rectangles"),
            source: wgpu::ShaderSource::Wgsl(include_str!("quad.wgsl").into()),
        });
        let entries = [
            (
                wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BufferBindingType::Storage { read_only: true },
            ),
            (
                wgpu::ShaderStages::FRAGMENT,
                wgpu::BufferBindingType::Storage { read_only: true },
            ),
            (wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Uniform),
        ];
        let mut entries: Vec<_> = entries
            .into_iter()
            .zip(0_u32..)
            .map(|((visibility, ty), binding)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility,
                ty: wgpu::BindingType::Buffer {
                    ty,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        entries.extend([3, 4].map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }));
        let bindings = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Necrosis scene bindings"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Necrosis paint layout"),
            bind_group_layouts: &[&bindings],
            push_constant_ranges: &[],
        });
        let pipeline = |blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Necrosis offscreen pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: "vertex",
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: "fragment",
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
            })
        };
        let clear_pipeline = pipeline(None);
        let pipeline = pipeline(Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));
        let mask_atlas = Atlas::new(&device, wgpu::TextureFormat::R8Unorm);
        let color_atlas = Atlas::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
        Self {
            device,
            queue,
            pipeline,
            clear_pipeline,
            frame: None,
            mask_atlas,
            color_atlas,
        }
    }

    /// Draw to a target sized in physical pixels using the supplied pixels
    /// per logical pixel. Returns false when no target pixels need repainting.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid geometry, unsupported paint commands, or
    /// exceeded GPU limits. The last successful frame remains available.
    pub fn draw(
        &mut self,
        width: u32,
        height: u32,
        scale: f32,
        clear: [u8; 4],
        paint: &[Paint],
    ) -> Result<bool, RenderError> {
        self.draw_scene((width, height), scale, clear, paint, None)
    }

    /// Draw shapes and glyph runs using the text system that shaped the runs.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid geometry, unsupported glyph formats, or
    /// exceeded GPU limits. The last successful frame remains available.
    pub fn draw_with_text(
        &mut self,
        extent: (u32, u32),
        scale: f32,
        clear: [u8; 4],
        paint: &[Paint],
        text: &mut TextSystem,
    ) -> Result<bool, RenderError> {
        self.draw_scene(extent, scale, clear, paint, Some(text))
    }

    fn draw_scene(
        &mut self,
        dimensions: (u32, u32),
        scale: f32,
        clear: [u8; 4],
        paint: &[Paint],
        text: Option<&mut TextSystem>,
    ) -> Result<bool, RenderError> {
        let commands = self.prepare_scene(dimensions, scale, clear, paint, text)?;
        if let Some(commands) = commands {
            self.queue.submit([commands]);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn prepare_scene(
        &mut self,
        dimensions: (u32, u32),
        scale: f32,
        clear: [u8; 4],
        paint: &[Paint],
        text: Option<&mut TextSystem>,
    ) -> Result<Option<wgpu::CommandBuffer>, RenderError> {
        let (width, height) = dimensions;
        let limit = self.device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 {
            return Err(RenderError::InvalidGeometry);
        }
        if width > limit || height > limit {
            return Err(RenderError::DeviceLimit);
        }
        let scene = Scene::new(dimensions, scale, clear, paint, text)?;
        let damage = self
            .frame
            .as_ref()
            .map_or(Damage::Full, |frame| scene.damage_from(&frame.scene));
        if matches!(&damage, Damage::Tiles(tiles) if tiles.is_empty()) {
            if let Some(frame) = self.frame.as_mut() {
                frame.scene = scene;
            }
            return Ok(None);
        }
        let partial = matches!(damage, Damage::Tiles(_));
        let count = scene
            .count()?
            .checked_add(u32::from(partial))
            .ok_or(RenderError::DeviceLimit)?;
        let bind_group = if count == 0 {
            None
        } else {
            Some(self.bind_group(&scene, partial)?)
        };
        let texture = match self.frame.take() {
            Some(frame) if frame.scene.extent == scene.extent => frame.texture,
            _ => self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Necrosis retained color target"),
                size: extent(width, height),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }),
        };
        let commands = self.encode_paint(&texture, clear, bind_group.as_ref(), count, &damage);
        self.frame = Some(Frame { scene, texture });
        Ok(Some(commands))
    }

    fn bind_group(&mut self, scene: &Scene, partial: bool) -> Result<wgpu::BindGroup, RenderError> {
        let (width, height) = scene.extent;
        let width = u16::try_from(width).map_err(|_| RenderError::DeviceLimit)?;
        let height = u16::try_from(height).map_err(|_| RenderError::DeviceLimit)?;
        let limits = self.device.limits();
        let limit = u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        let masks: Vec<_> = scene.bitmaps(GlyphFormat::Mask).collect();
        let colors: Vec<_> = scene.bitmaps(GlyphFormat::Color).collect();
        let mask_slots = self.mask_atlas.prepare(&self.device, &self.queue, &masks)?;
        let color_slots = self
            .color_atlas
            .prepare(&self.device, &self.queue, &colors)?;
        let [quads, clips] = scene.buffers(
            usize::try_from(limit).map_err(|_| RenderError::DeviceLimit)?,
            partial,
            [&mask_slots, &color_slots],
        )?;
        let viewport: Vec<_> = [f32::from(width), f32::from(height), 0.0, 0.0]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        let buffers = [
            (quads.as_slice(), wgpu::BufferUsages::STORAGE),
            (clips.as_slice(), wgpu::BufferUsages::STORAGE),
            (viewport.as_slice(), wgpu::BufferUsages::UNIFORM),
        ]
        .map(|(contents, usage)| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Necrosis scene input"),
                    contents,
                    usage,
                })
        });
        Ok(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Necrosis scene"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffers[0].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: buffers[1].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buffers[2].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(self.mask_atlas.view()),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(self.color_atlas.view()),
                },
            ],
        }))
    }

    fn encode_paint(
        &self,
        texture: &wgpu::Texture,
        clear: [u8; 4],
        bind_group: Option<&wgpu::BindGroup>,
        count: u32,
        damage: &Damage,
    ) -> wgpu::CommandBuffer {
        let [r, g, b, a] = linear_color(clear).map(f64::from);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Necrosis paint"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: match damage {
                            Damage::Full => wgpu::LoadOp::Clear(wgpu::Color {
                                r: r * a,
                                g: g * a,
                                b: b * a,
                                a,
                            }),
                            Damage::Tiles(_) => wgpu::LoadOp::Load,
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if let Some(bind_group) = bind_group {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                match damage {
                    Damage::Full => pass.draw(0..6, 0..count),
                    Damage::Tiles(tiles) => {
                        for &[x, y, width, height] in tiles {
                            pass.set_scissor_rect(x, y, width, height);
                            pass.set_pipeline(&self.clear_pipeline);
                            pass.draw(0..6, 0..1);
                            pass.set_pipeline(&self.pipeline);
                            pass.draw(0..6, 1..count);
                        }
                    }
                }
            }
        }
        encoder.finish()
    }

    /// Read tightly packed top-to-bottom RGBA bytes. The RGB channels are
    /// premultiplied in linear light before sRGB encoding.
    ///
    /// # Errors
    ///
    /// Returns an error before the first frame, if the GPU readback fails, or
    /// if the dimensions exceed the device's maximum readback buffer size.
    pub fn read_rgba(&self) -> Result<Vec<u8>, RenderError> {
        let frame = self.frame.as_ref().ok_or(RenderError::NoFrame)?;
        let (width, height) = frame.scene.extent;
        let row = width.checked_mul(4).ok_or(RenderError::DeviceLimit)?;
        let aligned =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let size = u64::from(aligned) * u64::from(height);
        if size > self.device.limits().max_buffer_size {
            return Err(RenderError::DeviceLimit);
        }
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Necrosis offscreen readback"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            frame.texture.as_image_copy(),
            wgpu::ImageCopyBuffer {
                buffer: &buffer,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(aligned),
                    rows_per_image: Some(height),
                },
            },
            extent(width, height),
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (send, receive) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
        self.device.poll(wgpu::Maintain::Wait);
        receive
            .recv()
            .map_err(|_| RenderError::ReadbackFailed)?
            .map_err(|_| RenderError::ReadbackFailed)?;
        let mapped = slice.get_mapped_range();
        Ok(mapped
            .chunks_exact(aligned as usize)
            .flat_map(|bytes| bytes[..row as usize].iter().copied())
            .collect())
    }
}

fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}
