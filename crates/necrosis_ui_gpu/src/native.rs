//! Presentation of the retained renderer to a native winit window.

use std::{error::Error, sync::Arc};

use necrosis_layout::Paint;
use winit::window::Window;

use crate::{OffscreenRenderer, TextSystem};

/// Whether a redraw event produced a frame or should be retried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presentation {
    Presented { repainted: bool },
    Minimized,
    Retry,
}

/// Presents the paint list to a window on demand.
pub struct WindowRenderer {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    configured: Option<(u32, u32)>,
    retained: Option<((u32, u32), wgpu::BindGroup)>,
    renderer: OffscreenRenderer,
    pipeline: wgpu::RenderPipeline,
}

impl WindowRenderer {
    /// Acquire a device and surface compatible with the window.
    ///
    /// # Errors
    ///
    /// Returns an error if a compatible graphics device or sRGB surface is unavailable.
    pub async fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });
        let surface = instance.create_surface(Arc::clone(&window))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .ok_or("no GPU adapter can present to the window")?;
        if !adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::VERTEX_STORAGE)
        {
            return Err("the window GPU adapter does not support vertex storage buffers".into());
        }
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Necrosis window device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults(),
                },
                None,
            )
            .await?;
        let format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(wgpu::TextureFormat::is_srgb)
            .ok_or("the window does not support an sRGB surface")?;
        let mut config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or("the GPU adapter cannot configure the window surface")?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::Fifo;
        let pipeline = presentation_pipeline(&device, format);
        Ok(Self {
            window,
            surface,
            config,
            configured: None,
            retained: None,
            renderer: OffscreenRenderer::new(device, queue),
            pipeline,
        })
    }

    /// Present the current scene. The retained target repaints only when the
    /// scene or physical window size changes.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid paint, exceeded GPU limits, or GPU exhaustion.
    pub fn draw(
        &mut self,
        clear: [u8; 4],
        paint: &[Paint],
    ) -> Result<Presentation, Box<dyn Error>> {
        self.draw_scene(clear, paint, None)
    }

    /// Present shapes and glyph runs using the text system that shaped the runs.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid paint, unsupported glyph formats, exceeded
    /// GPU limits, or GPU exhaustion.
    pub fn draw_with_text(
        &mut self,
        clear: [u8; 4],
        paint: &[Paint],
        text: &mut TextSystem,
    ) -> Result<Presentation, Box<dyn Error>> {
        self.draw_scene(clear, paint, Some(text))
    }

    #[allow(clippy::cast_possible_truncation)]
    fn draw_scene(
        &mut self,
        clear: [u8; 4],
        paint: &[Paint],
        text: Option<&mut TextSystem>,
    ) -> Result<Presentation, Box<dyn Error>> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            self.configured = None;
            return Ok(Presentation::Minimized);
        }
        let paint = self.renderer.prepare_scene(
            (size.width, size.height),
            self.window.scale_factor() as f32,
            clear,
            paint,
            text,
        )?;
        if self.configured != Some((size.width, size.height)) {
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.renderer.device, &self.config);
            self.configured = Some((size.width, size.height));
        }
        let output = match self.surface.get_current_texture() {
            Ok(output) => output,
            Err(error) => {
                // The renderer has already retained this scene. Commit its
                // commands even if presentation has to wait for another frame.
                if let Some(paint) = paint {
                    self.renderer.queue.submit([paint]);
                }
                match error {
                    wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated => {
                        self.configured = None;
                    }
                    wgpu::SurfaceError::Timeout => {}
                    wgpu::SurfaceError::OutOfMemory => return Err(error.into()),
                }
                return Ok(Presentation::Retry);
            }
        };
        let repainted = paint.is_some();
        let commands = self.encode_presentation(&output, (size.width, size.height))?;
        self.renderer
            .queue
            .submit(paint.into_iter().chain([commands]));
        self.window.pre_present_notify();
        output.present();
        Ok(Presentation::Presented { repainted })
    }

    fn encode_presentation(
        &mut self,
        output: &wgpu::SurfaceTexture,
        size: (u32, u32),
    ) -> Result<wgpu::CommandBuffer, crate::RenderError> {
        let device = &self.renderer.device;
        if self.retained.as_ref().map(|(extent, _)| *extent) != Some(size) {
            let frame = self
                .renderer
                .frame
                .as_ref()
                .ok_or(crate::RenderError::NoFrame)?;
            let retained = frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Necrosis retained frame"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&retained),
                }],
            });
            self.retained = Some((size, bind_group));
        }
        let (_, bind_group) = self.retained.as_ref().ok_or(crate::RenderError::NoFrame)?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Necrosis window presentation"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        Ok(encoder.finish())
    }
}

fn presentation_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Necrosis window presentation"),
        source: wgpu::ShaderSource::Wgsl(include_str!("present.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Necrosis window presentation"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: "vertex",
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: "fragment",
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
    })
}
