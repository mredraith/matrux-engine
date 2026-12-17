use std::error::Error;
use std::mem;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use winit::dpi::PhysicalSize;
use winit::window::Window;

use crate::{GameView, Renderer};

use matrux_gameplay::GameSessionStatus;

const BACKGROUND_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.05,
    b: 0.08,
    a: 1.0,
};

const CELL_GAP: f32 = 1.5;
const HIDDEN_BUFFER_ROWS: i32 = 20;
const VISIBLE_BOARD_ROWS: f32 = 20.0;

const OUTLINE_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const OUTLINE_THICKNESS: f32 = 2.0;

const GAME_OVER_ROTATION_RADIANS: f32 = 10.0_f32.to_radians();
const GAME_OVER_SIDE_PANEL_OFFSET: f32 = 5.5;
const NORMAL_SIDE_PANEL_OFFSET: f32 = 4.5;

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
        Self::append_cell_with_rotation(
            vertices,
            x,
            y,
            cell_size,
            viewport_width,
            viewport_height,
            color,
            None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn append_board_cell(
        vertices: &mut Vec<Vertex>,
        x: f32,
        y: f32,
        cell_size: f32,
        viewport_width: f32,
        viewport_height: f32,
        color: [f32; 4],
        rotation_center: Option<[f32; 2]>,
    ) {
        Self::append_cell_with_rotation(
            vertices,
            x,
            y,
            cell_size,
            viewport_width,
            viewport_height,
            color,
            rotation_center,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn append_cell_outline(
        vertices: &mut Vec<Vertex>,
        x: f32,
        y: f32,
        cell_size: f32,
        viewport_width: f32,
        viewport_height: f32,
        edges: [bool; 4],
        rotation_center: Option<[f32; 2]>,
    ) {
        let thickness = OUTLINE_THICKNESS;
        let inset = CELL_GAP * 0.5;

        let left = x + inset;
        let top = y + inset;
        let right = x + cell_size - inset;
        let bottom = y + cell_size - inset;

        let mut append_rectangle = |left: f32, top: f32, right: f32, bottom: f32| {
            let rotate = |px: f32, py: f32| -> [f32; 2] {
                let Some([center_x, center_y]) = rotation_center else {
                    return [px, py];
                };

                let dx = px - center_x;
                let dy = py - center_y;
                let sin = GAME_OVER_ROTATION_RADIANS.sin();
                let cos = GAME_OVER_ROTATION_RADIANS.cos();

                [
                    center_x + dx * cos - dy * sin,
                    center_y + dx * sin + dy * cos,
                ]
            };

            let to_ndc = |px: f32, py: f32| -> [f32; 2] {
                let [px, py] = rotate(px, py);
                [
                    (px / viewport_width) * 2.0 - 1.0,
                    1.0 - (py / viewport_height) * 2.0,
                ]
            };

            let tl = to_ndc(left, top);
            let tr = to_ndc(right, top);
            let bl = to_ndc(left, bottom);
            let br = to_ndc(right, bottom);

            let vertex = |position| Vertex {
                position,
                color: OUTLINE_COLOR,
            };

            vertices.extend_from_slice(&[
                vertex(tl),
                vertex(bl),
                vertex(tr),
                vertex(tr),
                vertex(bl),
                vertex(br),
            ]);
        };

        if edges[0] {
            append_rectangle(left, top, right, top + thickness);
        }
        if edges[1] {
            append_rectangle(right - thickness, top, right, bottom);
        }
        if edges[2] {
            append_rectangle(left, bottom - thickness, right, bottom);
        }
        if edges[3] {
            append_rectangle(left, top, left + thickness, bottom);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn append_cell_with_rotation(
        vertices: &mut Vec<Vertex>,
        x: f32,
        y: f32,
        cell_size: f32,
        viewport_width: f32,
        viewport_height: f32,
        color: [f32; 4],
        rotation_center: Option<[f32; 2]>,
    ) {
        let left = x + CELL_GAP;
        let top = y + CELL_GAP;
        let right = x + cell_size - CELL_GAP;
        let bottom = y + cell_size - CELL_GAP;

        let rotate = |px: f32, py: f32| -> [f32; 2] {
            let Some([center_x, center_y]) = rotation_center else {
                return [px, py];
            };

            let dx = px - center_x;
            let dy = py - center_y;

            let sin = GAME_OVER_ROTATION_RADIANS.sin();
            let cos = GAME_OVER_ROTATION_RADIANS.cos();

            [
                center_x + dx * cos - dy * sin,
                center_y + dx * sin + dy * cos,
            ]
        };

        let to_ndc = |px: f32, py: f32| -> [f32; 2] {
            let [px, py] = rotate(px, py);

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

    #[allow(clippy::too_many_arguments)]
    fn append_hold_slot(
        vertices: &mut Vec<Vertex>,
        game_view: &GameView,
        board_origin_x: f32,
        board_origin_y: f32,
        cell_size: f32,
        panel_offset: f32,
        viewport_width: f32,
        viewport_height: f32,
    ) {
        let slot_left = board_origin_x - panel_offset * cell_size;
        let slot_top = board_origin_y + cell_size;
        let slot_size = 3.5 * cell_size;

        // The slot corners indicate whether holding is currently available.
        let marker_size = (cell_size * 0.3).max(3.0);

        let marker_color = if game_view.hold_available() {
            [0.2, 0.75, 0.5, 1.0]
        } else {
            [0.3, 0.33, 0.4, 1.0]
        };

        let right = slot_left + slot_size - marker_size;
        let bottom = slot_top + slot_size - marker_size;

        let corners = [
            (slot_left, slot_top),
            (right, slot_top),
            (slot_left, bottom),
            (right, bottom),
        ];

        for (x, y) in corners {
            Self::append_cell(
                vertices,
                x,
                y,
                marker_size,
                viewport_width,
                viewport_height,
                marker_color,
            );
        }

        // Draw the held piece centered inside the slot.
        let Some(piece) = game_view.held_piece() else {
            return;
        };

        if piece.cells().is_empty() {
            return;
        }

        let min_x = piece.cells().iter().map(|cell| cell.x).min().unwrap();
        let max_x = piece.cells().iter().map(|cell| cell.x).max().unwrap();
        let min_y = piece.cells().iter().map(|cell| cell.y).min().unwrap();
        let max_y = piece.cells().iter().map(|cell| cell.y).max().unwrap();

        let preview_cell_size = cell_size * 0.62;

        let piece_width = (max_x - min_x + 1) as f32 * preview_cell_size;
        let piece_height = (max_y - min_y + 1) as f32 * preview_cell_size;

        let piece_origin_x =
            slot_left + (slot_size - piece_width) / 2.0 - min_x as f32 * preview_cell_size;

        let piece_origin_y =
            slot_top + (slot_size - piece_height) / 2.0 - min_y as f32 * preview_cell_size;

        let color = if game_view.hold_available() {
            Self::piece_color(piece.piece_id())
        } else {
            [0.35, 0.37, 0.42, 1.0]
        };

        for cell in piece.cells() {
            Self::append_cell(
                vertices,
                piece_origin_x + cell.x as f32 * preview_cell_size,
                piece_origin_y + cell.y as f32 * preview_cell_size,
                preview_cell_size,
                viewport_width,
                viewport_height,
                color,
            );
        }
    }

    fn append_next_piece_previews(
        &self,
        vertices: &mut Vec<Vertex>,
        game_view: &GameView,
        panel: (f32, f32, f32, f32),
        cell_size: f32,
    ) {
        let (panel_left, board_top, panel_width, board_height) = panel;
        let viewport_width = self.config.width as f32;
        let viewport_height = self.config.height as f32;

        let upcoming_pieces = game_view.upcoming_pieces();

        if upcoming_pieces.is_empty() {
            return;
        }

        let slot_height = board_height / upcoming_pieces.len() as f32;

        for (index, piece) in upcoming_pieces.iter().enumerate() {
            if piece.cells().is_empty() {
                continue;
            }

            let min_x = piece.cells().iter().map(|cell| cell.x).min().unwrap();
            let max_x = piece.cells().iter().map(|cell| cell.x).max().unwrap();
            let min_y = piece.cells().iter().map(|cell| cell.y).min().unwrap();
            let max_y = piece.cells().iter().map(|cell| cell.y).max().unwrap();

            let preview_cell_size = (cell_size * 0.5).min(slot_height / 4.0);

            let piece_width = (max_x - min_x + 1) as f32 * preview_cell_size;
            let piece_height = (max_y - min_y + 1) as f32 * preview_cell_size;

            let slot_top = board_top + index as f32 * slot_height;

            let piece_origin_x =
                panel_left + (panel_width - piece_width) / 2.0 - min_x as f32 * preview_cell_size;

            let piece_origin_y =
                slot_top + (slot_height - piece_height) / 2.0 - min_y as f32 * preview_cell_size;

            let color = Self::piece_color(piece.piece_id());

            for cell in piece.cells() {
                Self::append_cell(
                    vertices,
                    piece_origin_x + cell.x as f32 * preview_cell_size,
                    piece_origin_y + cell.y as f32 * preview_cell_size,
                    preview_cell_size,
                    viewport_width,
                    viewport_height,
                    color,
                );
            }
        }
    }

    fn build_vertices(&self, game_view: &GameView) -> Vec<Vertex> {
        let board = game_view.board();
        let board_size = board.size();

        let viewport_width = self.config.width as f32;
        let viewport_height = self.config.height as f32;

        let columns = board_size.width() as f32;
        let rows = VISIBLE_BOARD_ROWS;

        let game_over = game_view.status() == GameSessionStatus::GameOver;

        let side_panel_offset = if game_over {
            GAME_OVER_SIDE_PANEL_OFFSET
        } else {
            NORMAL_SIDE_PANEL_OFFSET
        };

        let horizontal_space = columns + if game_over { 11.5 } else { 9.0 };

        let cell_size = (viewport_width / horizontal_space).min(viewport_height / (rows + 6.0));

        let board_height = rows * cell_size;

        let layout_width = horizontal_space * cell_size;
        let layout_height = (rows + 6.0) * cell_size;

        let layout_left = (viewport_width - layout_width) / 2.0;
        let layout_top = (viewport_height - layout_height) / 2.0;

        let origin_x = layout_left + side_panel_offset * cell_size;
        let origin_y = layout_top + 4.0 * cell_size;

        let rotation_center = game_over.then_some([
            origin_x + columns * cell_size / 2.0,
            origin_y + board_height / 2.0,
        ]);

        let mut vertices = Vec::new();

        // Draw the visible portion of the locked board.
        for cell in board.cells() {
            let position = cell.position();

            if position.y < HIDDEN_BUFFER_ROWS {
                continue;
            }

            let color = if cell.is_occupied() {
                cell.piece_id()
                    .map(Self::piece_color)
                    .unwrap_or([0.35, 0.4, 0.5, 1.0])
            } else {
                [0.11, 0.13, 0.18, 1.0]
            };

            Self::append_board_cell(
                &mut vertices,
                origin_x + position.x as f32 * cell_size,
                origin_y + (position.y - HIDDEN_BUFFER_ROWS) as f32 * cell_size,
                cell_size,
                viewport_width,
                viewport_height,
                color,
                rotation_center,
            );
        }

        // Draw white outlines around connected locked-cell regions.
        for cell in board.cells() {
            let position = cell.position();

            if position.y < HIDDEN_BUFFER_ROWS || !cell.is_occupied() {
                continue;
            }

            let edges = cell.outline_edges();

            if !edges.iter().any(|edge| *edge) {
                continue;
            }

            Self::append_cell_outline(
                &mut vertices,
                origin_x + position.x as f32 * cell_size,
                origin_y + (position.y - HIDDEN_BUFFER_ROWS) as f32 * cell_size,
                cell_size,
                viewport_width,
                viewport_height,
                edges,
                rotation_center,
            );
        }

        // Draw the hold slot without rotating it.
        Self::append_hold_slot(
            &mut vertices,
            game_view,
            origin_x,
            origin_y,
            cell_size,
            side_panel_offset,
            viewport_width,
            viewport_height,
        );

        // Draw next-piece previews without rotating them.
        self.append_next_piece_previews(
            &mut vertices,
            game_view,
            (
                origin_x + (columns + if game_over { 2.0 } else { 0.5 }) * cell_size,
                origin_y,
                4.0 * cell_size,
                board_height,
            ),
            cell_size,
        );

        // Draw the ghost piece beneath the active piece.
        if let Some(ghost) = game_view.ghost_piece() {
            let piece_color = Self::piece_color(ghost.piece_id());

            let ghost_color = [
                piece_color[0] * 0.45,
                piece_color[1] * 0.45,
                piece_color[2] * 0.45,
                1.0,
            ];

            for position in ghost.positions() {
                if position.y < HIDDEN_BUFFER_ROWS {
                    continue;
                }

                if board.cell_at(*position).is_none() {
                    continue;
                }

                Self::append_board_cell(
                    &mut vertices,
                    origin_x + position.x as f32 * cell_size,
                    origin_y + (position.y - HIDDEN_BUFFER_ROWS) as f32 * cell_size,
                    cell_size,
                    viewport_width,
                    viewport_height,
                    ghost_color,
                    rotation_center,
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

                if board.cell_at(position).is_none() {
                    continue;
                }

                Self::append_board_cell(
                    &mut vertices,
                    origin_x + x as f32 * cell_size,
                    origin_y + (y - HIDDEN_BUFFER_ROWS) as f32 * cell_size,
                    cell_size,
                    viewport_width,
                    viewport_height,
                    color,
                    rotation_center,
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
