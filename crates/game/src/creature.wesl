// Moves the parts of a creature. Everything else is Bevy's standard lighting.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::VertexOutput,
    view_transformations::position_world_to_clip,
};

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // x is the part number.
    @location(2) part: vec2<f32>,
    @location(5) color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> time: vec4<f32>;

const IDLE: u32 = 0u;
const WALK: u32 = 1u;
const CHEER: u32 = 2u;
const TAU: f32 = 6.2831853;

fn turn_x(p: vec3<f32>, angle: f32) -> vec3<f32> {
    let s = sin(angle);
    let c = cos(angle);
    return vec3(p.x, c * p.y - s * p.z, s * p.y + c * p.z);
}

fn turn_z(p: vec3<f32>, angle: f32) -> vec3<f32> {
    let s = sin(angle);
    let c = cos(angle);
    return vec3(c * p.x - s * p.y, s * p.x + c * p.y, p.z);
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    let tag = mesh_functions::get_tag(in.instance_index);
    let motion = tag >> 16u;
    let phase = f32(tag & 0xffffu) / 65535.0;
    let part = u32(in.part.x + 0.5);

    var beat = sin((time.x * 0.35 + phase) * TAU);
    if motion == WALK {
        beat = sin((time.x * 1.5 + phase) * TAU);
    } else if motion == CHEER {
        beat = sin((time.x * 1.9 + phase) * TAU);
    }

    var pivot = vec3(0.0);
    var swing = 0.0; // forward and back
    var lift = 0.0; // sideways
    let side = select(-1.0, 1.0, part == 3u || part == 5u);
    switch part {
        case 1u: {
            pivot = vec3(0.0, 0.66, 0.0);
            lift = beat * 0.07;
        }
        case 2u, 3u: {
            pivot = vec3(0.27 * side, 0.52, 0.05);
            lift = 0.25 * side;
            if motion == WALK {
                swing = beat * side * 0.6;
            } else if motion == CHEER {
                lift = (2.5 + 0.3 * beat) * side;
            }
        }
        case 4u, 5u: {
            pivot = vec3(0.13 * side, 0.26, 0.0);
            if motion == WALK {
                swing = -beat * side * 0.7;
            }
        }
        case 6u: {
            pivot = vec3(0.0, 0.24, -0.2);
            lift = beat * 0.3;
        }
        default: {}
    }

    var position = turn_z(turn_x(in.position - pivot, swing), lift) + pivot;
    let normal = turn_z(turn_x(in.normal, swing), lift);
    if motion == CHEER {
        position.y += abs(beat) * 0.22;
    } else if motion == WALK {
        position.y += abs(beat) * 0.05;
    } else {
        position.y *= 1.0 + 0.012 * beat;
    }

    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(in.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(normal, in.instance_index);
    @if(VERTEX_UVS_A)
    out.uv = in.part;
    @if(VERTEX_COLORS)
    out.color = in.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}
