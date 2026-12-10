//! The render pipelines, made once per output format, scene colour and
//! sample count, and the formats of the targets they draw into.

use crate::hall::HallVertex;
use crate::mesh::{FoldShading, PaperVertex};
use crate::shader::Shader;

use super::buffers::LineInstance;

pub(super) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

const SCENE_SAMPLES: u32 = 4;

/// The format of a [`SceneTexture`]: what egui-wgpu samples, holding colours
/// with the sRGB curve applied. WebGL2 cannot view such a texture as sRGB,
/// so the present pass applies the curve itself.
///
/// [`SceneTexture`]: super::targets::SceneTexture
pub(super) const SCENE_TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[derive(Debug)]
pub(super) struct Pipelines {
    pub(super) paper_shadow: wgpu::RenderPipeline,
    pub(super) hall_shadow: wgpu::RenderPipeline,
    pub(super) hall: wgpu::RenderPipeline,
    pub(super) paper: wgpu::RenderPipeline,
    pub(super) ghost: wgpu::RenderPipeline,
    pub(super) lines: wgpu::RenderPipeline,
    pub(super) present: wgpu::RenderPipeline,
    /// Present into a [`SceneTexture`], applying the sRGB curve itself.
    ///
    /// [`SceneTexture`]: super::targets::SceneTexture
    pub(super) present_encoded: wgpu::RenderPipeline,
}

/// How the scene's own target, which the present pass reads, holds colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SceneColour {
    /// Half floats that hold the light itself, with the exposure applied.
    /// The present pass maps it to the display.
    Light,
    /// 8 bits with the sRGB curve, for WebGL2 without the float render
    /// extension, which can neither draw nor multisample half floats. The
    /// scene shaders write what the display shows, tone mapping included,
    /// and the present pass copies it: light brighter than 1 would be cut
    /// off in this target before the tone mapping could roll it off. The
    /// sRGB curve spends the 8 bits where the eye sees differences, so dark
    /// wood does not band.
    Display,
}

impl SceneColour {
    /// What `adapter` can draw into and read from.
    pub(super) fn of(adapter: &wgpu::Adapter) -> Self {
        let needed = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        if adapter.get_texture_format_features(SceneColour::Light.format()).allowed_usages.contains(needed) {
            SceneColour::Light
        } else {
            SceneColour::Display
        }
    }

    pub(super) fn format(self) -> wgpu::TextureFormat {
        match self {
            SceneColour::Light => wgpu::TextureFormat::Rgba16Float,
            SceneColour::Display => wgpu::TextureFormat::Rgba8UnormSrgb,
        }
    }

    /// The most samples per pixel `adapter` gives a target of this kind.
    pub(super) fn max_samples(self, adapter: &wgpu::Adapter) -> u32 {
        let colour = adapter.get_texture_format_features(self.format()).flags;
        let depth = adapter.get_texture_format_features(DEPTH_FORMAT).flags;
        let multisample = colour.sample_count_supported(SCENE_SAMPLES)
            && colour.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE)
            && depth.sample_count_supported(SCENE_SAMPLES);
        if multisample { SCENE_SAMPLES } else { 1 }
    }
}

/// The bind group layouts of the pipelines: the frame uniform (group 0 of
/// every scene pipeline), the shadow atlas with its comparison sampler
/// (group 1 of the lit ones), and the scene that the present pass reads.
#[derive(Debug)]
pub(super) struct Layouts {
    pub(super) frame: wgpu::BindGroupLayout,
    pub(super) shading: wgpu::BindGroupLayout,
    pub(super) present: wgpu::BindGroupLayout,
}

impl Layouts {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shading_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shading"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let present_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("present"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        Layouts { frame: frame_layout, shading: shading_layout, present: present_layout }
    }
}

pub(super) fn create_pipelines(
    device: &wgpu::Device,
    layouts: &Layouts,
    output_format: wgpu::TextureFormat,
    scene_colour: SceneColour,
    samples: u32,
) -> Pipelines {
    let paper_module = Shader::Paper.create_module(device);
    let hall_module = Shader::Hall.create_module(device);
    let lines_module = Shader::Lines.create_module(device);
    let present_module = Shader::Present.create_module(device);

    let layout = |label: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: groups,
            immediate_size: 0,
        })
    };
    let frame_only = layout("frame only", &[Some(&layouts.frame)]);
    let scene = layout("scene", &[Some(&layouts.frame), Some(&layouts.shading)]);
    let present = layout("present", &[Some(&layouts.present)]);

    // The part of a vertex that is fixed, and the part the folds' angles set.
    let paper_buffers = [
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PaperVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &PaperVertex::ATTRIBUTES,
        },
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<FoldShading>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &FoldShading::ATTRIBUTES,
        },
    ];
    let hall_buffer = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<HallVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &HallVertex::ATTRIBUTES,
    };
    let line_buffer = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<LineInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &LineInstance::ATTRIBUTES,
    };
    let scene_depth = |write: bool, compare: wgpu::CompareFunction| wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    };

    let pipeline = |spec: PipelineSpec| {
        let buffers: Vec<Option<wgpu::VertexBufferLayout>> = spec.buffers.iter().cloned().map(Some).collect();
        let targets: Vec<Option<wgpu::ColorTargetState>> = spec
            .target
            .into_iter()
            .map(|format| {
                Some(wgpu::ColorTargetState { format, blend: spec.blend, write_mask: wgpu::ColorWrites::ALL })
            })
            .collect();
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(spec.label),
            layout: Some(spec.layout),
            vertex: wgpu::VertexState {
                module: spec.module,
                entry_point: Some(spec.vertex_entry),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState { cull_mode: spec.cull, ..Default::default() },
            depth_stencil: spec.depth,
            multisample: wgpu::MultisampleState { count: spec.samples, ..Default::default() },
            fragment: spec.target.map(|_| wgpu::FragmentState {
                module: spec.module,
                entry_point: Some(spec.fragment_entry),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    };

    Pipelines {
        paper_shadow: pipeline(PipelineSpec {
            label: "paper shadow",
            layout: &frame_only,
            module: &paper_module,
            vertex_entry: "vs_shadow",
            fragment_entry: "fs_main",
            buffers: &paper_buffers,
            target: None,
            depth: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                // Slope bias keeps the paper from shadowing itself where it
                // lies at a grazing angle to the light.
                bias: wgpu::DepthBiasState { constant: 0, slope_scale: 1.5, clamp: 0.0 },
            }),
            samples: 1,
            // Both faces cast, so thin edges do not leak light.
            cull: None,
            blend: None,
        }),
        hall_shadow: pipeline(PipelineSpec {
            label: "hall shadow",
            layout: &frame_only,
            module: &hall_module,
            vertex_entry: "vs_shadow",
            fragment_entry: "fs_main",
            buffers: std::slice::from_ref(&hall_buffer),
            target: None,
            depth: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState { constant: 0, slope_scale: 1.5, clamp: 0.0 },
            }),
            samples: 1,
            cull: None,
            blend: None,
        }),
        hall: pipeline(PipelineSpec {
            label: "hall",
            layout: &scene,
            module: &hall_module,
            vertex_entry: "vs_main",
            fragment_entry: "fs_main",
            buffers: std::slice::from_ref(&hall_buffer),
            target: Some(scene_colour.format()),
            depth: Some(scene_depth(true, wgpu::CompareFunction::Greater)),
            samples,
            cull: Some(wgpu::Face::Back),
            blend: None,
        }),
        paper: pipeline(PipelineSpec {
            label: "paper",
            layout: &scene,
            module: &paper_module,
            vertex_entry: "vs_main",
            fragment_entry: "fs_main",
            buffers: &paper_buffers,
            target: Some(scene_colour.format()),
            depth: Some(scene_depth(true, wgpu::CompareFunction::Greater)),
            samples,
            cull: Some(wgpu::Face::Back),
            blend: None,
        }),
        ghost: pipeline(PipelineSpec {
            label: "ghost",
            layout: &frame_only,
            module: &paper_module,
            vertex_entry: "vs_ghost",
            fragment_entry: "fs_ghost",
            buffers: &paper_buffers,
            target: Some(scene_colour.format()),
            // Hidden by what lies in front, hiding nothing itself.
            depth: Some(scene_depth(false, wgpu::CompareFunction::GreaterEqual)),
            samples,
            cull: Some(wgpu::Face::Back),
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
        }),
        lines: pipeline(PipelineSpec {
            label: "overlay lines",
            layout: &frame_only,
            module: &lines_module,
            vertex_entry: "vs_main",
            fragment_entry: "fs_main",
            buffers: std::slice::from_ref(&line_buffer),
            target: Some(scene_colour.format()),
            depth: Some(scene_depth(false, wgpu::CompareFunction::GreaterEqual)),
            samples,
            cull: None,
            // The shader gives the soft edges and round caps as coverage.
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
        }),
        present: pipeline(PipelineSpec {
            label: "present",
            layout: &present,
            module: &present_module,
            vertex_entry: "vs_main",
            fragment_entry: match scene_colour {
                SceneColour::Light => "fs_main",
                SceneColour::Display => "fs_copy",
            },
            buffers: &[],
            target: Some(output_format),
            depth: None,
            samples: 1,
            cull: None,
            blend: None,
        }),
        present_encoded: pipeline(PipelineSpec {
            label: "present into a scene texture",
            layout: &present,
            module: &present_module,
            vertex_entry: "vs_main",
            fragment_entry: match scene_colour {
                SceneColour::Light => "fs_encoded",
                SceneColour::Display => "fs_copy_encoded",
            },
            buffers: &[],
            target: Some(SCENE_TEXTURE_FORMAT),
            depth: None,
            samples: 1,
            cull: None,
            blend: None,
        }),
    }
}

struct PipelineSpec<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
    vertex_entry: &'a str,
    /// Ignored for a depth-only pipeline.
    fragment_entry: &'a str,
    buffers: &'a [wgpu::VertexBufferLayout<'a>],
    /// Colour format, or `None` for a depth-only pipeline.
    target: Option<wgpu::TextureFormat>,
    depth: Option<wgpu::DepthStencilState>,
    samples: u32,
    cull: Option<wgpu::Face>,
    blend: Option<wgpu::BlendState>,
}
