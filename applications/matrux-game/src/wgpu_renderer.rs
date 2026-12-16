use std::error::Error;
use std::mem;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use winit::dpi::PhysicalSize;
use winit::window::Window;

use crate::{GameView, Renderer};

const BACKGROUND_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.05,
    b: 0.08,
    a: 1.0,
};

const CELL_GAP: f32 = 1.5;

const SHADER: &str = r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.color = input.color;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 2],
    color: [f32; 4],
}

/// GPU-backed renderer for a native window.
pub struct WgpuRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
}

impl WgpuRenderer {
    /// Creates a renderer compatible with the supplied window.
    pub async fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::default();

        let surface = instance.create_surface(window.clone())?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Matrux Engine Device"),
                ..Default::default()
            })
            .await?;

        let size = window.inner_size();

        let config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("No compatible surface configuration was found")?;

        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Matrux Engine Cell Shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        const ATTRIBUTES: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4];

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Matrux Engine Cell Pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTRIBUTES,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
        })
    }

    /// Updates the surface configuration after a window resize.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }

        self.config.width = size.width;
        self.config.height = size.height;

        self.surface.configure(&self.device, &self.config);
    }

    fn piece_color(piece_id: &str) -> [f32; 4] {
        match piece_id {
            "I" => [0.0, 0.85, 0.95, 1.0],
            "O" => [0.95, 0.85, 0.1, 1.0],
            "T" => [0.7, 0.3, 0.9, 1.0],
            "S" => [0.25, 0.8, 0.35, 1.0],
            "Z" => [0.9, 0.25, 0.25, 1.0],
            "J" => [0.2, 0.4, 0.9, 1.0],
            "L" => [0.95, 0.5, 0.15, 1.0],
            _ => [0.65, 0.7, 0.8, 1.0],
        }
    }

    fn append_cell(
        vertices: &mut Vec<Vertex>,
        x: f32,
        y: f32,
        cell_size: f32,
        viewport_width: f32,
        viewport_height: f32,
        color: [f32; 4],
    ) {
        let left = x + CELL_GAP;
        let top = y + CELL_GAP;
        let right = x + cell_size - CELL_GAP;
        let bottom = y + cell_size - CELL_GAP;

        let to_ndc = |px: f32, py: f32| -> [f32; 2] {
            [
                (px / viewport_width) * 2.0 - 1.0,
                1.0 - (py / viewport_height) * 2.0,
            ]
        };

        let top_left = to_ndc(left, top);
        let top_right = to_ndc(right, top);
        let bottom_left = to_ndc(left, bottom);
        let bottom_right = to_ndc(right, bottom);

        let vertex = |position| Vertex { position, color };

        vertices.extend_from_slice(&[
            vertex(top_left),
            vertex(bottom_left),
            vertex(top_right),
            vertex(top_right),
            vertex(bottom_left),
            vertex(bottom_right),
        ]);
    }

    fn build_vertices(&self, game_view: &GameView) -> Vec<Vertex> {
        let board = game_view.board();
        let board_size = board.size();

        let viewport_width = self.config.width as f32;
        let viewport_height = self.config.height as f32;

        let columns = board_size.width() as f32;
        let rows = board_size.height() as f32;

        let cell_size = (viewport_width / (columns + 2.0)).min(viewport_height / (rows + 2.0));

        let board_width = columns * cell_size;
        let board_height = rows * cell_size;

        let origin_x = (viewport_width - board_width) / 2.0;
        let origin_y = (viewport_height - board_height) / 2.0;

        let mut vertices = Vec::new();

        // Draw every board cell.
        for cell in board.cells() {
            let position = cell.position();

            let color = if cell.is_occupied() {
                [0.35, 0.4, 0.5, 1.0]
            } else {
                [0.11, 0.13, 0.18, 1.0]
            };

            Self::append_cell(
                &mut vertices,
                origin_x + position.x as f32 * cell_size,
                origin_y + position.y as f32 * cell_size,
                cell_size,
                viewport_width,
                viewport_height,
                color,
            );
        }

        // Draw the ghost piece beneath the active piece.
        if let Some(ghost) = game_view.ghost_piece() {
            let piece_color = Self::piece_color(ghost.piece_id());

            // Use a muted version of the piece color.
            let ghost_color = [
                piece_color[0] * 0.45,
                piece_color[1] * 0.45,
                piece_color[2] * 0.45,
                1.0,
            ];

            for position in ghost.positions() {
                // Do not draw cells outside the visible board.
                if board.cell_at(*position).is_none() {
                    continue;
                }

                Self::append_cell(
                    &mut vertices,
                    origin_x + position.x as f32 * cell_size,
                    origin_y + position.y as f32 * cell_size,
                    cell_size,
                    viewport_width,
                    viewport_height,
                    ghost_color,
                );
            }
        }

        // Draw the active piece over the board.
        if let Some(piece) = game_view.active_piece() {
            let color = Self::piece_color(piece.piece_id());
            let piece_position = piece.position();

            for cell in piece.cells() {
                let Some(x) = piece_position.x.checked_add(cell.x) else {
                    continue;
                };

                let Some(y) = piece_position.y.checked_add(cell.y) else {
                    continue;
                };

                let position = matrux_spatial::Position::new(x, y);

                // Do not draw cells outside the visible board.
                if board.cell_at(position).is_none() {
                    continue;
                }

                Self::append_cell(
                    &mut vertices,
                    origin_x + x as f32 * cell_size,
                    origin_y + y as f32 * cell_size,
                    cell_size,
                    viewport_width,
                    viewport_height,
                    color,
                );
            }
        }

        vertices
    }

    fn render_game(&mut self, game_view: &GameView) -> Result<(), Box<dyn Error>> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,

            other => {
                return Err(format!("Failed to acquire surface texture: {other:?}").into());
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let vertices = self.build_vertices(game_view);

        let vertex_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Matrux Engine Cell Vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Matrux Engine Render Encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Matrux Engine Board Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(BACKGROUND_COLOR),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            render_pass.set_pipeline(&self.pipeline);
            render_pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            render_pass.draw(0..vertices.len() as u32, 0..1);
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);

        Ok(())
    }
}

impl Renderer for WgpuRenderer {
    type Error = Box<dyn Error>;

    fn render(&mut self, view: &GameView) -> Result<(), Self::Error> {
        self.render_game(view)
    }
}
