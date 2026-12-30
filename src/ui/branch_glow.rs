//! The light of the branch that is lit in the history graph: a shader of its
//! own over the Graph column (`branch_glow.wgsl`), which moves without egui
//! building a mesh for each frame.

use cthulhu_git::git::PathCommit;
use eframe::egui::{Color32, PaintCallbackInfo, Painter, Pos2, Rect};
use eframe::egui_wgpu::{
    Callback, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor,
};
use eframe::wgpu;

const SHADER: &str = include_str!("branch_glow.wgsl");
/// Sizes of the arrays in the shader. A history row is at least 40 points
/// high, so a column of 5000 points fits, and with what is before them they
/// stay under the 16 KiB every graphics card takes in a uniform.
const ROWS: usize = 128;
const SEGMENTS: usize = 768;
const UNIFORM_FLOATS: usize = 4 * (3 + ROWS + SEGMENTS);

/// How far the light gets from a stroke, as the shader's `REACH`.
pub const REACH: f32 = 32.0;
/// Seconds from one pulse to the next.
const PERIOD: f64 = 3.0;
/// Seconds the light takes to get anywhere in the history.
const SWEEP: f64 = 1.2;

/// The light, in points of the window.
pub struct Glow {
    /// What shows of the Graph column, and [`REACH`] beside it.
    pub area: Rect,
    pub color: Color32,
    /// Top of the first of `rows`.
    pub top: f32,
    pub row_height: f32,
    pub dot_radius: f32,
    pub rows: Vec<GlowRow>,
    /// Height of the commit the light starts from, in view or not.
    pub source: f32,
    /// Seconds since it was lit.
    pub age: f64,
}

pub struct GlowRow {
    pub strokes: Vec<Vec<Pos2>>,
    pub commit: PathCommit,
    pub commit_x: f32,
}

impl Glow {
    /// The shader's `Glow`, in its order.
    fn uniform(&self, pixels_per_point: f32, linear: bool) -> Vec<f32> {
        let [red, green, blue, _] = self.color.to_normalized_gamma_f32();
        let shown = &self.rows[..self.rows.len().min(ROWS)];
        let mut uniform = vec![
            red,
            green,
            blue,
            f32::from(u8::from(linear)),
            pixels_per_point,
            self.top,
            self.row_height,
            shown.len() as f32,
            self.source,
            swept(self.age),
            // In f64: a long session would make the pulse stutter.
            (self.age / PERIOD).rem_euclid(1.0) as f32,
            self.dot_radius,
        ];
        let mut segments: Vec<[f32; 4]> = Vec::new();
        for row in shown {
            let first = segments.len();
            segments.extend(row.strokes.iter().flat_map(|points| {
                points
                    .windows(2)
                    .map(|ends| [ends[0].x, ends[0].y, ends[1].x, ends[1].y])
            }));
            segments.truncate(SEGMENTS);
            uniform.extend([
                row.commit_x,
                match row.commit {
                    PathCommit::Elsewhere => 0.0,
                    PathCommit::Own => 1.0,
                    PathCommit::Joint => 2.0,
                },
                first as f32,
                segments.len() as f32,
            ]);
        }
        uniform.resize(4 * (3 + ROWS), 0.0);
        uniform.extend(segments.into_iter().flatten());
        uniform.resize(UNIFORM_FLOATS, 0.0);
        uniform
    }
}

/// How far from the commit that was clicked the light has got. It speeds up,
/// so the part in view is slow enough to follow and the rest does not wait.
fn swept(age: f64) -> f32 {
    if age >= SWEEP {
        // Past the end of any history.
        return 1.0e6;
    }
    (900.0 * age + 9000.0 * age.powi(3)) as f32
}

/// What the light needs on the graphics card. The window has one history, so
/// one uniform is enough.
struct OnCard {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    linear: bool,
}

/// Compiles the shader. It has to run once, before the first frame. Without
/// it, as in the tests, the graph is drawn with no light.
pub fn install(state: &RenderState) {
    let device = &state.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("branch glow"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("branch glow"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        primitive: wgpu::PrimitiveState::default(),
        // egui's own pass: `main` asks for neither depth nor multisampling.
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: state.target_format,
                blend: Some(wgpu::BlendState {
                    color: add,
                    alpha: add,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        multiview_mask: None,
        cache: None,
    });
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("branch glow"),
        size: (UNIFORM_FLOATS * size_of::<f32>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("branch glow"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    state.renderer.write().callback_resources.insert(OnCard {
        pipeline,
        uniform,
        bind_group,
        linear: state.target_format.is_srgb(),
    });
}

/// Adds the light over what `painter` has drawn.
pub fn paint(painter: &Painter, glow: Glow) {
    if glow.area.is_positive() {
        let area = glow.area;
        painter
            .with_clip_rect(area)
            .add(Callback::new_paint_callback(area, glow));
    }
}

impl CallbackTrait for Glow {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(on_card) = resources.get::<OnCard>() {
            let bytes: Vec<u8> = self
                .uniform(screen.pixels_per_point, on_card.linear)
                .into_iter()
                .flat_map(f32::to_ne_bytes)
                .collect();
            queue.write_buffer(&on_card.uniform, 0, &bytes);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(on_card) = resources.get::<OnCard>() {
            pass.set_pipeline(&on_card.pipeline);
            pass.set_bind_group(0, &on_card.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// eframe closes the app when a shader does not compile, and only on the
    /// first frame of a real window.
    #[test]
    fn the_shader_compiles_and_takes_the_uniform_it_is_given() {
        use wgpu::naga::{front::wgsl, proc::Layouter, valid};

        let module = wgsl::parse_str(SHADER)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(SHADER)));
        valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(SHADER)));
        let mut layouter = Layouter::default();
        layouter
            .update(module.to_ctx())
            .expect("the size of every type");
        let (_, uniform) = module
            .global_variables
            .iter()
            .next()
            .expect("the uniform of the shader");
        let row = GlowRow {
            strokes: vec![vec![Pos2::ZERO; 40]; 2],
            commit: PathCommit::Own,
            commit_x: 0.0,
        };
        // More rows and strokes than the shader has room for.
        let glow = Glow {
            area: Rect::ZERO,
            color: Color32::WHITE,
            top: 0.0,
            row_height: 40.0,
            dot_radius: 8.0,
            rows: std::iter::repeat_with(|| GlowRow {
                strokes: row.strokes.clone(),
                ..row
            })
            .take(ROWS + 1)
            .collect(),
            source: 0.0,
            age: 0.0,
        };
        assert_eq!(
            glow.uniform(1.0, false).len() * size_of::<f32>(),
            layouter[uniform.ty].size as usize
        );
    }
}
