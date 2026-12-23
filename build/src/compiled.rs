//! Compiled schemas, data, graphs and trees: binary chunked files; see docs/spec/aschema.bin.md,
//! docs/spec/adata.bin.md, docs/spec/agraph.bin.md and docs/spec/atree.bin.md. Schemas, data
//! and attached structs are encoded by assetc-schema; see docs/features/schema-crate.md.

use crate::agraph::Graph;
use crate::amesh::{Strings, Table, put_properties};
use crate::chunks::{self, Bytes, Writer};
use crate::hash::fnv1a64;

pub use assetc_schema::bin::{ADATA, ASCHEMA, encode_data, encode_schema};
pub const AGRAPH: &str = "AGRAPH";
pub const ATREE: &str = "ATREE";
pub const AGRAD: &str = "AGRAD";
pub const APALETTE: &str = "APALETTE";
pub const VERSION: u32 = 1;

/// Adds text to `strings`, as `offset len` in `out`.
fn text(out: &mut Bytes, strings: &mut Strings, text: &str) {
    let (at, len) = strings.add(text);
    out.u32(at).u32(len);
}

/// `#rrggbb[aa]` as `R G B A` bytes, all zero without one.
fn color_bytes(color: Option<&str>) -> [u8; 4] {
    color
        .and_then(crate::gradient::parse_color)
        .unwrap_or([0; 4])
}

/// Adds struct chunks to `writer`.
pub fn put_structs(writer: &mut Writer, chunks: Vec<(&'static str, Vec<u8>)>) {
    for (name, payload) in chunks {
        writer.chunk(name, payload);
    }
}

/// Cell `i` of `grid` as 0–1 texture coordinates `u0 v0 u1 v1`.
fn cell_uv(grid: &impl crate::gradient::CellGrid, i: usize) -> [f32; 4] {
    let [width, height, cell_width, cell_height] = grid.grid();
    let (column, row) = grid.cell(i);
    let (left, top) = (column * cell_width, row * cell_height);
    [
        left as f32 / width as f32,
        top as f32 / height as f32,
        (left + cell_width) as f32 / width as f32,
        (top + cell_height) as f32 / height as f32,
    ]
}

/// The shared head of `.agradient.bin` and `.apalette.bin`: the grid and the texture.
fn grid_desc(out: &mut Bytes, grid: &impl crate::gradient::CellGrid, texture: u64) {
    let [width, height, cell_width, cell_height] = grid.grid();
    let layout = match grid.layout() {
        crate::gradient::Layout::Rows => 0,
        crate::gradient::Layout::Columns => 1,
    };
    out.u32(width)
        .u32(height)
        .u32(cell_width)
        .u32(cell_height)
        .u32(grid.columns())
        .u32(grid.rows())
        .u32(layout)
        .u32(0)
        .u64(texture);
}

/// A color as sRGB bytes and as linear floats.
fn put_color(bytes: &mut Bytes, floats: &mut Bytes, rgba: [u8; 4]) {
    bytes.0.extend_from_slice(&rgba);
    let channel = |c: u8| crate::texture::srgb_to_linear(f32::from(c) / 255.0);
    floats.f32s(&[
        channel(rgba[0]),
        channel(rgba[1]),
        channel(rgba[2]),
        f32::from(rgba[3]) / 255.0,
    ]);
}

/// An `.agradient` file's gradients as an `.agradient.bin`, `texture` its image's asset ID;
/// see docs/spec/agradient.bin.md.
pub fn encode_gradients(
    file: &crate::gradient::Gradients,
    texture: u64,
    structs: Vec<(&'static str, Vec<u8>)>,
) -> Vec<u8> {
    use crate::gradient::Dither;
    let (mut gradients, mut stops) = (Bytes::default(), Bytes::default());
    let (mut rgba8, mut rgbaf) = (Bytes::default(), Bytes::default());
    let mut strings = Strings::default();
    let mut stop_count = 0u32;
    for (i, g) in file.gradients.iter().enumerate() {
        gradients.u64(fnv1a64(g.name.as_bytes()));
        text(&mut gradients, &mut strings, &g.name);
        let dither = match g.dither {
            Dither::None => 0,
            Dither::Crosshatch => 1,
            Dither::Pixel => 2,
        };
        gradients
            .u32(stop_count)
            .u32(g.stops.len() as u32)
            .u32(dither)
            .u32(0)
            .f32s(&cell_uv(file, i));
        for stop in &g.stops {
            stops.f32s(&[stop.at as f32]);
            put_color(&mut rgba8, &mut rgbaf, stop.color);
        }
        stop_count += g.stops.len() as u32;
    }
    let mut desc = Bytes::default();
    desc.u32(file.gradients.len() as u32).u32(stop_count);
    grid_desc(&mut desc, file, texture);
    let mut writer = Writer::new(AGRAD, VERSION);
    writer
        .chunk("DESC", desc.take())
        .chunk("GRADIENT", gradients.take())
        .chunk("STOPS", stops.take())
        .chunk("RGBA8", rgba8.take())
        .chunk("RGBAF", rgbaf.take())
        .chunk("STRINGS", strings.0);
    put_structs(&mut writer, structs);
    writer.finish()
}

/// An `.apalette` file's colors as an `.apalette.bin`, `texture` its image's asset ID; see
/// docs/spec/apalette.bin.md.
pub fn encode_palette(
    file: &crate::palette::Palette,
    texture: u64,
    structs: Vec<(&'static str, Vec<u8>)>,
) -> Vec<u8> {
    let mut colors = Bytes::default();
    let (mut rgba8, mut rgbaf) = (Bytes::default(), Bytes::default());
    let mut strings = Strings::default();
    for (i, c) in file.colors.iter().enumerate() {
        colors.u64(fnv1a64(c.name.as_bytes()));
        text(&mut colors, &mut strings, &c.name);
        colors.f32s(&cell_uv(file, i));
        put_color(&mut rgba8, &mut rgbaf, c.color);
    }
    let mut desc = Bytes::default();
    desc.u32(file.colors.len() as u32).u32(0);
    grid_desc(&mut desc, file, texture);
    let mut writer = Writer::new(APALETTE, VERSION);
    writer
        .chunk("DESC", desc.take())
        .chunk("COLORS", colors.take())
        .chunk("RGBA8", rgba8.take())
        .chunk("RGBAF", rgbaf.take())
        .chunk("STRINGS", strings.0);
    put_structs(&mut writer, structs);
    writer.finish()
}

/// A node's shared head: id hash, id, label, position and color.
fn node_head(out: &mut Bytes, strings: &mut Strings, n: &crate::agraph::Node) {
    out.u64(fnv1a64(n.id.as_bytes()));
    text(out, strings, &n.id);
    text(out, strings, &n.label);
    out.f32s(&[n.x as f32, n.y as f32]);
    out.0.extend_from_slice(&color_bytes(n.color.as_deref()));
}

/// A graph as an `.agraph.bin`, with its struct chunks; see docs/spec/agraph.bin.md.
pub fn encode_graph(graph: &Graph, structs: Vec<(&'static str, Vec<u8>)>) -> Vec<u8> {
    let (mut nodes, mut edges, mut props) = (Bytes::default(), Bytes::default(), Bytes::default());
    let mut strings = Strings::default();
    let mut property_count = 0u32;
    for n in &graph.nodes {
        node_head(&mut nodes, &mut strings, n);
        nodes.u32(property_count).u32(n.data.len() as u32).u32(0);
        put_properties(&mut props, &mut strings, &n.data);
        property_count += n.data.len() as u32;
    }
    for e in &graph.edges {
        let index = |id: &str| graph.node_index(id).unwrap_or(0) as u32;
        edges.u32(index(&e.from)).u32(index(&e.to)).i32(e.weight);
        text(&mut edges, &mut strings, &e.label);
        edges.u32(property_count).u32(e.data.len() as u32).u32(0);
        put_properties(&mut props, &mut strings, &e.data);
        property_count += e.data.len() as u32;
    }
    let mut desc = Bytes::default();
    desc.u32(graph.nodes.len() as u32)
        .u32(graph.edges.len() as u32)
        .u32(property_count)
        .u32(0);
    let mut writer = Writer::new(AGRAPH, VERSION);
    writer
        .chunk("DESC", desc.take())
        .chunk("NODES", nodes.take())
        .chunk("EDGES", edges.take());
    if property_count > 0 {
        writer.chunk("PROPS", props.take());
    }
    writer.chunk("STRINGS", strings.0);
    put_structs(&mut writer, structs);
    writer.finish()
}

/// A tree's nodes breadth first: each node, its parent's place in the order (`-1` for the
/// root) and its depth.
pub fn breadth_first(tree: &Graph) -> Vec<(usize, i32, u32)> {
    use crate::atree::children;
    let mut order: Vec<(usize, i32, u32)> = Vec::new();
    if !tree.nodes.is_empty() {
        order.push((0, -1, 0));
    }
    let mut k = 0;
    while k < order.len() {
        let (node, _, level) = order[k];
        for c in children(tree, node) {
            if !order.iter().any(|(n, _, _)| *n == c) {
                order.push((c, k as i32, level + 1));
            }
        }
        k += 1;
    }
    order
}

/// A tree as an `.atree.bin`, nodes breadth first, with its struct chunks; see
/// docs/spec/atree.bin.md.
pub fn encode_tree(tree: &Graph, structs: Vec<(&'static str, Vec<u8>)>) -> Vec<u8> {
    let order = breadth_first(tree);
    let (mut nodes, mut props) = (Bytes::default(), Bytes::default());
    let mut strings = Strings::default();
    let mut property_count = 0u32;
    for (place, &(node, parent, level)) in order.iter().enumerate() {
        let n = &tree.nodes[node];
        let first_child = order
            .iter()
            .position(|(_, p, _)| *p == place as i32)
            .unwrap_or(0);
        let child_count = order.iter().filter(|(_, p, _)| *p == place as i32).count();
        node_head(&mut nodes, &mut strings, n);
        nodes
            .i32(parent)
            .u32(first_child as u32)
            .u32(child_count as u32)
            .u32(property_count)
            .u32(n.data.len() as u32)
            .u32(level)
            .u32(0);
        put_properties(&mut props, &mut strings, &n.data);
        property_count += n.data.len() as u32;
    }
    let mut desc = Bytes::default();
    desc.u32(order.len() as u32)
        .u32(property_count)
        .u32(crate::atree::depth(tree) as u32)
        .u32(0);
    let mut writer = Writer::new(ATREE, VERSION);
    writer
        .chunk("DESC", desc.take())
        .chunk("NODES", nodes.take());
    if property_count > 0 {
        writer.chunk("PROPS", props.take());
    }
    writer.chunk("STRINGS", strings.0);
    put_structs(&mut writer, structs);
    writer.finish()
}

/// The format of a compiled schema, data, graph or tree file.
pub fn format_of(bytes: &[u8]) -> Option<&'static str> {
    [
        ASCHEMA,
        ADATA,
        AGRAPH,
        ATREE,
        crate::aanim::FORMAT,
        crate::atlas::FORMAT,
        AGRAD,
        APALETTE,
        crate::shader::FORMAT,
        crate::acmat::FORMAT,
        crate::acollider::FORMAT,
    ]
    .into_iter()
    .find(|f| chunks::Reader::parse(bytes, f).is_ok())
}

/// Info rows: the kind's counts from `DESC`; see docs/features/inspector.md#compiled-data.
pub fn rows(bytes: &[u8]) -> Result<Vec<(&'static str, String)>, String> {
    let format = format_of(bytes).ok_or("not a compiled schema, data, graph or tree")?;
    let reader = chunks::Reader::parse(bytes, format)?;
    let desc = reader.require("DESC")?;
    let field = |at| chunks::u32_at(desc, 0, 16, at).unwrap_or(0).to_string();
    // See docs/features/colliders.md#inspector-info.
    if format == crate::acollider::FORMAT {
        return crate::acollider::rows(bytes);
    }
    if format == crate::atlas::FORMAT {
        let u = |at| chunks::u32_at(desc, 0, 48, at).unwrap_or(0);
        let packing = match u(12) {
            0 => format!("grid {} × {}", u(16), u(8).div_ceil(u(16).max(1))),
            _ => "pack".into(),
        };
        return Ok(vec![
            ("Frames", u(8).to_string()),
            ("Size", format!("{} × {} px", u(0), u(4))),
            ("Packing", packing),
        ]);
    }
    let size = |at| {
        let u = |a| chunks::u32_at(desc, 0, 48, a).unwrap_or(0);
        format!("{} × {} px", u(at), u(at + 4))
    };
    match format {
        AGRAD => {
            return Ok(vec![
                ("Gradients", field(0)),
                ("Stops", field(4)),
                ("Size", size(8)),
            ]);
        }
        APALETTE => return Ok(vec![("Colors", field(0)), ("Size", size(8))]),
        // See docs/features/custom-materials.md#gui.
        crate::shader::FORMAT => {
            let u = |at| chunks::u32_at(desc, 0, 64, at).unwrap_or(0);
            let count = |name, stride| reader.chunk(name).map_or(0, |c| c.len() / stride);
            let stages: Vec<&str> = [("SPIRVV", "vertex"), ("SPIRVF", "fragment")]
                .into_iter()
                .filter(|(c, _)| reader.chunk(c).is_some())
                .map(|(_, s)| s)
                .collect();
            return Ok(vec![
                ("GPU block", block_size(u(24))),
                ("GPU fields", count("FIELDS", 32).to_string()),
                ("Textures", count("TEXTURES", 48).to_string()),
                ("Bindings", count("BINDINGS", 32).to_string()),
                (
                    "Stages",
                    if stages.is_empty() {
                        "none".into()
                    } else {
                        stages.join(", ")
                    },
                ),
            ]);
        }
        crate::acmat::FORMAT => {
            let u = |at| chunks::u32_at(desc, 0, 32, at).unwrap_or(0);
            let shader = desc
                .get(..8)
                .map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()));
            return Ok(vec![
                ("Shader", format!("{shader:#018x}")),
                ("GPU block", block_size(u(16))),
                ("Textures", u(20).to_string()),
            ]);
        }
        _ => {}
    }
    let names: &[&'static str] = match format {
        ASCHEMA => &["Types", "Fields", "Values"],
        ADATA => &["Instances", "Values", "Types", "References"],
        AGRAPH => &["Nodes", "Edges", "Properties"],
        _ => &["Nodes", "Properties", "Depth"],
    };
    Ok(names
        .iter()
        .enumerate()
        .map(|(i, name)| (*name, field(i * 4)))
        .collect())
}

fn block_size(n: u32) -> String {
    match n {
        0 => "none".into(),
        n => format!("{n} bytes"),
    }
}

/// What a record column holds; see docs/features/inspector.md#compiled-data.
#[derive(Clone, Copy)]
enum Col {
    U32(usize),
    I32(usize),
    F32(usize),
    F64(usize),
    Hex(usize),
    Text(usize),
    Color(usize),
    TypeKind(usize),
    Flags(usize),
    Hex32(usize),
    ValueKind,
    ValuePayload,
    Byte(usize),
    ChannelPath(usize),
    Interpolation(usize),
    PropType,
    PropValue,
}

/// A chunk's record size and columns, per format.
fn layout(format: &str, chunk: &str) -> Option<(usize, Vec<(&'static str, Col)>)> {
    use Col::*;
    let node = vec![
        ("Id", Text(8)),
        ("Hash", Hex(0)),
        ("Label", Text(16)),
        ("X", F32(24)),
        ("Y", F32(28)),
        ("Color", Color(32)),
    ];
    Some(match (format, chunk) {
        (ASCHEMA, "DESC") => (
            16,
            vec![
                ("type_count", U32(0)),
                ("field_count", U32(4)),
                ("value_count", U32(8)),
            ],
        ),
        (ADATA, "DESC") => (
            16,
            vec![
                ("instance_count", U32(0)),
                ("value_count", U32(4)),
                ("type_count", U32(8)),
                ("ref_count", U32(12)),
            ],
        ),
        (AGRAPH, "DESC") => (
            16,
            vec![
                ("node_count", U32(0)),
                ("edge_count", U32(4)),
                ("property_count", U32(8)),
            ],
        ),
        (ATREE, "DESC") => (
            16,
            vec![
                ("node_count", U32(0)),
                ("property_count", U32(4)),
                ("depth", U32(8)),
            ],
        ),
        (ASCHEMA, "TYPES") => (
            32,
            vec![
                ("Name", Text(8)),
                ("Hash", Hex(0)),
                ("Kind", TypeKind(16)),
                ("First", U32(20)),
                ("Count", U32(24)),
            ],
        ),
        (ASCHEMA, "FIELDS") => (
            112,
            vec![
                ("Name", Text(8)),
                ("Type", Text(16)),
                ("Label", Text(24)),
                ("Group", Text(32)),
                ("Default", Text(48)),
                ("Show if", Text(56)),
                ("Hide if", Text(64)),
                ("Widget", Text(72)),
                ("Min", F64(80)),
                ("Max", F64(88)),
                ("Step", F64(96)),
                ("Flags", Flags(104)),
                ("Order", F32(108)),
                ("Doc", Text(40)),
            ],
        ),
        (ASCHEMA, "VALUES") => (16, vec![("Name", Text(8)), ("Hash", Hex(0))]),
        (ADATA, "TYPES") => (16, vec![("Name", Text(8)), ("Hash", Hex(0))]),
        (ADATA, "INSTANCE") => (
            32,
            vec![
                ("Id", Text(16)),
                ("Hash", Hex(8)),
                ("Type", U32(0)),
                ("Value", U32(4)),
            ],
        ),
        (ADATA, "REFS") => (
            24,
            vec![("File", Hex(0)), ("Id hash", Hex(8)), ("Instance", U32(16))],
        ),
        (ADATA, "VALUES") => (
            24,
            vec![
                ("Name hash", Hex(0)),
                ("Kind", ValueKind),
                ("Count", U32(12)),
                ("Value", ValuePayload),
            ],
        ),
        (AGRAPH, "NODES") => {
            let mut columns = node;
            columns.extend([("First property", U32(36)), ("Properties", U32(40))]);
            (48, columns)
        }
        (AGRAPH, "EDGES") => (
            32,
            vec![
                ("From", U32(0)),
                ("To", U32(4)),
                ("Weight", I32(8)),
                ("Label", Text(12)),
                ("First property", U32(20)),
                ("Properties", U32(24)),
            ],
        ),
        (ATREE, "NODES") => {
            let mut columns = node;
            columns.extend([
                ("Parent", I32(36)),
                ("First child", U32(40)),
                ("Children", U32(44)),
                ("First property", U32(48)),
                ("Properties", U32(52)),
                ("Depth", U32(56)),
            ]);
            (64, columns)
        }
        (AGRAPH | ATREE, "PROPS") => (
            32,
            vec![("Key", Text(8)), ("Type", PropType), ("Value", PropValue)],
        ),
        // Atlases; see docs/spec/aatlas.bin.md.
        ("AATLAS", "DESC") => (
            48,
            vec![
                ("width", U32(0)),
                ("height", U32(4)),
                ("frame_count", U32(8)),
                ("packing", U32(12)),
                ("columns", U32(16)),
                ("cell_width", U32(20)),
                ("cell_height", U32(24)),
                ("padding", U32(28)),
                ("texture", Hex(32)),
            ],
        ),
        ("AATLAS", "FRAMES") => (
            64,
            vec![
                ("Name", Text(8)),
                ("Hash", Hex(0)),
                ("X", U32(16)),
                ("Y", U32(20)),
                ("Width", U32(24)),
                ("Height", U32(28)),
                ("Source W", U32(32)),
                ("Source H", U32(36)),
                ("Offset X", U32(40)),
                ("Offset Y", U32(44)),
                ("U0", F32(48)),
                ("V0", F32(52)),
                ("U1", F32(56)),
                ("V1", F32(60)),
            ],
        ),
        // Animations; see docs/spec/aanim.bin.md.
        ("AANIM", "DESC") => (
            32,
            vec![
                ("clip_count", U32(0)),
                ("channel_count", U32(4)),
                ("key_count", U32(8)),
                ("value_count", U32(12)),
                ("names_size", U32(16)),
                ("joint_count", U32(20)),
                ("mesh", Hex(24)),
            ],
        ),
        ("AANIM", "CLIPS") => (
            24,
            vec![
                ("Name", Text(0)),
                ("Duration", F32(8)),
                ("First channel", U32(12)),
                ("Channels", U32(16)),
            ],
        ),
        ("AANIM", "CHANNELS") => (
            24,
            vec![
                ("Joint", U32(0)),
                ("Path", ChannelPath(4)),
                ("Interpolation", Interpolation(5)),
                ("Components", Byte(6)),
                ("First key", U32(8)),
                ("Keys", U32(12)),
                ("First value", U32(16)),
            ],
        ),
        ("AANIM", "TIMES" | "VALUES") => (4, vec![("Value", F32(0))]),
        ("AANIM", "EVENTS") => (
            32,
            vec![
                ("Name", Text(16)),
                ("Clip", U32(0)),
                ("Time", F32(4)),
                ("Hash", Hex(8)),
                ("First property", U32(24)),
                ("Properties", U32(28)),
            ],
        ),
        ("AANIM", "EVPROPS") => (
            32,
            vec![("Key", Text(8)), ("Type", PropType), ("Value", PropValue)],
        ),
        // Any format's attached structs; see docs/spec/astruct.md.
        (_, "STRUCTS") => (
            40,
            vec![
                ("Type", Text(16)),
                ("Scope", U32(0)),
                ("Item", U32(4)),
                ("Hash", Hex(8)),
                ("Schema", Hex(24)),
                ("Value", U32(32)),
            ],
        ),
        (_, "SVALUES") => (
            24,
            vec![
                ("Name hash", Hex(0)),
                ("Kind", ValueKind),
                ("Count", U32(12)),
                ("Value", ValuePayload),
            ],
        ),
        (_, "SREFS") => (
            24,
            vec![("File", Hex(0)), ("Id hash", Hex(8)), ("Instance", U32(16))],
        ),
        (AGRAD | APALETTE, "DESC") => {
            let mut columns = match format {
                AGRAD => vec![("gradient_count", U32(0)), ("stop_count", U32(4))],
                _ => vec![("color_count", U32(0))],
            };
            columns.extend([
                ("width", U32(8)),
                ("height", U32(12)),
                ("cell_width", U32(16)),
                ("cell_height", U32(20)),
                ("columns", U32(24)),
                ("rows", U32(28)),
                ("layout", U32(32)),
                ("texture", Hex(40)),
            ]);
            (48, columns)
        }
        (AGRAD, "GRADIENT") => (
            48,
            vec![
                ("Name", Text(8)),
                ("Hash", Hex(0)),
                ("First stop", U32(16)),
                ("Stops", U32(20)),
                ("Dither", U32(24)),
                ("U0", F32(32)),
                ("V0", F32(36)),
                ("U1", F32(40)),
                ("V1", F32(44)),
            ],
        ),
        (AGRAD, "STOPS") => (4, vec![("At", F32(0))]),
        (APALETTE, "COLORS") => (
            32,
            vec![
                ("Name", Text(8)),
                ("Hash", Hex(0)),
                ("U0", F32(16)),
                ("V0", F32(20)),
                ("U1", F32(24)),
                ("V1", F32(28)),
            ],
        ),
        (crate::shader::FORMAT, "DESC") => (
            64,
            vec![
                ("params_schema", Hex(0)),
                ("params_type_hash", Hex(8)),
                ("params_type", Text(16)),
                ("block_size", U32(24)),
                ("state", U32(28)),
                ("alpha_cutoff", F32(32)),
                ("vertex_entry", Text(36)),
                ("fragment_entry", Text(44)),
                ("doc", Text(52)),
            ],
        ),
        (crate::shader::FORMAT, "FIELDS") => (
            32,
            vec![
                ("Path", Text(8)),
                ("Hash", Hex(0)),
                ("Offset", U32(16)),
                ("Type", U32(20)),
                ("Source", U32(24)),
            ],
        ),
        (crate::shader::FORMAT, "TEXTURES") => (
            48,
            vec![
                ("Name", Text(8)),
                ("Hash", Hex(0)),
                ("Usage", Byte(20)),
                ("Dimension", Byte(21)),
                ("Default", Byte(22)),
                ("Flags", Byte(23)),
                ("First input", U32(28)),
                ("Inputs", U32(32)),
                ("Fill", Color(36)),
            ],
        ),
        (crate::shader::FORMAT, "INPUTS") => (16, vec![("Name", Text(0)), ("Channel", U32(8))]),
        (crate::shader::FORMAT, "BINDINGS") => (
            32,
            vec![
                ("Name", Text(24)),
                ("Kind", U32(0)),
                ("Texture", U32(4)),
                ("Set", U32(8)),
                ("Binding", U32(12)),
                ("Stages", U32(16)),
                ("Size", U32(20)),
            ],
        ),
        (crate::shader::FORMAT, "SPIRVV" | "SPIRVF") => (4, vec![("Word", Hex32(0))]),
        (crate::acmat::FORMAT, "DESC") => (
            32,
            vec![
                ("shader", Hex(0)),
                ("state", U32(8)),
                ("alpha_cutoff", F32(12)),
                ("block_size", U32(16)),
                ("texture_count", U32(20)),
            ],
        ),
        (crate::acmat::FORMAT, "PARAMS") => (
            16,
            vec![
                ("+0", F32(0)),
                ("+4", F32(4)),
                ("+8", F32(8)),
                ("+12", F32(12)),
            ],
        ),
        (crate::acmat::FORMAT, "TEXTURES") => (8, vec![("Asset ID", Hex(0))]),
        (crate::acollider::FORMAT, "DESC") => (
            64,
            vec![
                ("hull_count", U32(0)),
                ("point_count", U32(4)),
                ("face_count", U32(8)),
                ("aabb_min.x", F32(16)),
                ("aabb_min.y", F32(20)),
                ("aabb_min.z", F32(24)),
                ("aabb_max.x", F32(28)),
                ("aabb_max.y", F32(32)),
                ("aabb_max.z", F32(36)),
                ("volume", F32(40)),
                ("model_volume", F32(44)),
                ("mesh", Hex(48)),
            ],
        ),
        (crate::acollider::FORMAT, "HULLS") => (
            64,
            vec![
                ("First point", U32(0)),
                ("Points", U32(4)),
                ("First face", U32(8)),
                ("Faces", U32(12)),
                ("Center X", F32(16)),
                ("Center Y", F32(20)),
                ("Center Z", F32(24)),
                ("Volume", F32(28)),
            ],
        ),
        (crate::acollider::FORMAT, "POINTS") => {
            (12, vec![("X", F32(0)), ("Y", F32(4)), ("Z", F32(8))])
        }
        (crate::acollider::FORMAT, "FACES") => {
            (12, vec![("A", U32(0)), ("B", U32(4)), ("C", U32(8))])
        }
        (AGRAD | APALETTE, "RGBA8") => (4, vec![("Color", Color(0))]),
        (AGRAD | APALETTE, "RGBAF") => (
            16,
            vec![("R", F32(0)), ("G", F32(4)), ("B", F32(8)), ("A", F32(12))],
        ),
        _ => return None,
    })
}

/// The chunk list's descriptions.
pub fn describe(name: &str) -> &'static str {
    match name {
        "DESC" => "Descriptor",
        "TYPES" => "Types",
        "FIELDS" => "Fields",
        "VALUES" => "Values",
        "INSTANCE" => "Instances",
        "REFS" => "References",
        "NODES" => "Nodes",
        "EDGES" => "Edges",
        "PROPS" => "Properties",
        "STRINGS" => "Strings",
        "CLIPS" => "Clips",
        "CHANNELS" => "Channels",
        "TIMES" => "Key times",
        "NAMES" => "Clip names",
        "EVENTS" => "Events",
        "EVPROPS" => "Event properties",
        "EVTEXT" => "Event text",
        "FRAMES" => "Frames",
        "HULLS" => "Hulls",
        "POINTS" => "Points",
        "FACES" => "Faces",
        "STRUCTS" => "Attached structs",
        "SVALUES" => "Struct values",
        "SREFS" => "Struct references",
        "SSTRINGS" => "Struct strings",
        "GRADIENT" => "Gradients",
        "STOPS" => "Stop positions",
        "COLORS" => "Colors",
        "RGBA8" => "Colors, sRGB bytes",
        "RGBAF" => "Colors, linear floats",
        "TEXTURES" => "Textures",
        "INPUTS" => "Pack inputs",
        "BINDINGS" => "Bindings in the stages",
        "SPIRVV" => "Vertex SPIR-V",
        "SPIRVF" => "Fragment SPIR-V",
        "PARAMS" => "GPU block",
        _ => "Unknown chunk",
    }
}

/// Chunks of text, shown as rows of bytes.
fn is_text(name: &str) -> bool {
    matches!(name, "STRINGS" | "NAMES" | "EVTEXT" | "SSTRINGS")
}

/// Text chunks as rows of this many bytes.
const STRING_ROW: usize = 48;

pub fn table(bytes: &[u8], name: &str) -> Option<Table> {
    table_in(bytes, format_of(bytes)?, name)
}

/// A chunk's table in a file of `format`; other formats' views use it for their struct
/// chunks.
pub fn table_in(bytes: &[u8], format: &str, name: &str) -> Option<Table> {
    let reader = chunks::Reader::parse(bytes, format).ok()?;
    let payload = reader.chunk(name)?;
    if is_text(name) {
        return Some(Table {
            columns: vec!["Offset".into(), "Text".into()],
            rows: payload.len().div_ceil(STRING_ROW),
            numbered: false,
        });
    }
    let (stride, columns) = layout(format, name)?;
    Some(Table {
        columns: columns.iter().map(|(n, _)| (*n).to_owned()).collect(),
        rows: payload.len() / stride,
        numbered: name != "DESC",
    })
}

pub fn cell(bytes: &[u8], name: &str, row: usize, column: usize) -> String {
    match format_of(bytes) {
        Some(format) => cell_in(bytes, format, name, row, column),
        None => String::new(),
    }
}

/// Whether a chunk is one of the struct chunks of docs/spec/astruct.md.
pub fn is_struct_chunk(name: &str) -> bool {
    matches!(name, "STRUCTS" | "SVALUES" | "SREFS" | "SSTRINGS")
}

/// A cell of a chunk's table in a file of `format`.
pub fn cell_in(bytes: &[u8], format: &str, name: &str, row: usize, column: usize) -> String {
    let Ok(reader) = chunks::Reader::parse(bytes, format) else {
        return String::new();
    };
    let text_chunk = match name {
        "CLIPS" => "NAMES",
        "EVENTS" | "EVPROPS" => "EVTEXT",
        "STRUCTS" | "SVALUES" => "SSTRINGS",
        _ => "STRINGS",
    };
    let (Some(p), strings) = (
        reader.chunk(name),
        reader.chunk(text_chunk).unwrap_or_default(),
    ) else {
        return String::new();
    };
    if is_text(name) {
        let at = row * STRING_ROW;
        return match column {
            0 => at.to_string(),
            _ => p
                .get(at..(at + STRING_ROW).min(p.len()))
                .map(|t| String::from_utf8_lossy(t).into_owned())
                .unwrap_or_default(),
        };
    }
    let Some((stride, columns)) = layout(format, name) else {
        return String::new();
    };
    let numbered = name != "DESC";
    let column = match (numbered, column) {
        (true, 0) => return row.to_string(),
        (true, c) => c - 1,
        (false, c) => c,
    };
    let Some(&(_, col)) = columns.get(column) else {
        return String::new();
    };
    let base = row * stride;
    let bytes_at = |at: usize, n: usize| p.get(base + at..base + at + n);
    let u32_at =
        |at: usize| bytes_at(at, 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    let u64_at =
        |at: usize| bytes_at(at, 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()));
    let text_at = |at: usize, len: usize| {
        strings
            .get(at..at + len)
            .map(|t| String::from_utf8_lossy(t).into_owned())
            .unwrap_or_default()
    };
    match col {
        Col::U32(at) => u32_at(at).to_string(),
        Col::I32(at) => (u32_at(at) as i32).to_string(),
        Col::F32(at) => format!("{}", f32::from_bits(u32_at(at))),
        Col::F64(at) => format!("{}", f64::from_bits(u64_at(at))),
        Col::Hex(at) => format!("{:#018x}", u64_at(at)),
        Col::Hex32(at) => format!("{:#010x}", u32_at(at)),
        Col::Text(at) => text_at(u32_at(at) as usize, u32_at(at + 4) as usize),
        Col::Color(at) => match bytes_at(at, 4) {
            Some([0, 0, 0, 0]) | None => "—".into(),
            Some(c) => format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]),
        },
        Col::TypeKind(at) => match u32_at(at) {
            0 => "struct".into(),
            1 => "enum".into(),
            n => n.to_string(),
        },
        Col::Flags(at) => {
            let flags = u32_at(at);
            let names = [
                "optional", "readonly", "min", "max", "step", "default", "order",
            ];
            let set: Vec<&str> = names
                .iter()
                .enumerate()
                .filter(|(i, _)| flags & (1 << i) != 0)
                .map(|(_, n)| *n)
                .collect();
            set.join(", ")
        }
        Col::ValueKind => match u32_at(8) {
            0 => "null",
            1 => "bool",
            2 => "int",
            3 => "float",
            4 => "text",
            5 => "color",
            6 => "struct",
            7 => "list",
            8 => "ref",
            9 => "enum",
            10 => "asset",
            _ => "?",
        }
        .into(),
        Col::ValuePayload => {
            let count = u32_at(12);
            match u32_at(8) {
                0 => "null".into(),
                1 => (u64_at(16) != 0).to_string(),
                2 => (u64_at(16) as i64).to_string(),
                3 => format!("{}", f64::from_bits(u64_at(16))),
                4 => format!("{:?}", text_at(u32_at(16) as usize, count as usize)),
                8 => {
                    let id = text_at(u32_at(16) as usize, count as usize);
                    match u32_at(20) {
                        u32::MAX => format!("{id:?} (not found)"),
                        r => format!("{id:?} → ref #{r}"),
                    }
                }
                5 => bytes_at(16, 4).map_or_else(String::new, |c| {
                    format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
                }),
                6 | 7 => format!("→ {} ({count})", u32_at(16)),
                10 => format!("{:#018x}", u64_at(16)),
                9 => format!(
                    "{} (#{})",
                    text_at(u32_at(16) as usize, count as usize),
                    u32_at(20)
                ),
                _ => String::new(),
            }
        }
        Col::Byte(at) => bytes_at(at, 1).map_or(0, |b| b[0]).to_string(),
        Col::ChannelPath(at) => match bytes_at(at, 1).map(|b| b[0]) {
            Some(0) => "translation".into(),
            Some(1) => "rotation".into(),
            Some(2) => "scale".into(),
            other => other.unwrap_or_default().to_string(),
        },
        Col::Interpolation(at) => match bytes_at(at, 1).map(|b| b[0]) {
            Some(0) => "step".into(),
            Some(1) => "linear".into(),
            other => other.unwrap_or_default().to_string(),
        },
        Col::PropType => match u32_at(16) {
            0 => "Bool",
            1 => "Int",
            2 => "Float",
            3 => "Text",
            _ => "?",
        }
        .into(),
        Col::PropValue => match u32_at(16) {
            0 => (u64_at(24) != 0).to_string(),
            1 => (u64_at(24) as i64).to_string(),
            2 => format!("{}", f64::from_bits(u64_at(24))),
            _ => format!("{:?}", text_at(u32_at(24) as usize, u32_at(28) as usize)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schemas_and_data_read_back_as_tables() {
        let schema = crate::aschema::Schema::parse(
            r##"{ "$dialect": "a/1", "types": {
              "Rarity": { "kind": "enum", "values": ["common", "rare"] },
              "Weapon": { "kind": "struct", "fields": [
                { "name": "name", "type": "string" },
                { "name": "damage", "type": "i32", "default": 10, "min": 0 },
                { "name": "rarity", "type": "Rarity" },
                { "name": "tint", "type": "rgb", "default": "#ff8000" },
                { "name": "tags", "type": "list<string>" } ] } } }"##,
        )
        .unwrap();
        let types = encode_schema(&schema);
        assert_eq!(format_of(&types), Some(ASCHEMA));
        assert_eq!(rows(&types).unwrap()[1], ("Fields", "5".into()));
        assert_eq!(cell(&types, "TYPES", 1, 1), "Weapon");
        assert_eq!(cell(&types, "FIELDS", 1, 5), "10");
        assert_eq!(cell(&types, "FIELDS", 1, 12), "min, default");

        let data = crate::adata::DataFile::parse(
            r##"{ "$dialect": "a/1", "$schema": "s.aschema", "instances": [
              { "$type": "Weapon", "$id": "sword", "name": "Sword", "rarity": "rare", "tags": ["a"] } ] }"##,
        )
        .unwrap();
        let rec = encode_data(&data, &schema, "items.adata", &[]);
        assert_eq!(format_of(&rec), Some(ADATA));
        assert_eq!(cell(&rec, "INSTANCE", 0, 1), "sword");
        // The struct, then its five fields, then the tag list's item.
        let kinds: Vec<String> = (0..7).map(|r| cell(&rec, "VALUES", r, 2)).collect();
        assert_eq!(
            kinds,
            ["struct", "text", "int", "enum", "color", "list", "text"]
        );
        assert_eq!(cell(&rec, "VALUES", 2, 4), "10");
        assert_eq!(cell(&rec, "VALUES", 3, 4), "rare (#1)");
        assert_eq!(cell(&rec, "VALUES", 4, 4), "#ff8000ff");
        assert_eq!(cell(&rec, "VALUES", 5, 4), "→ 6 (1)");
    }

    #[test]
    fn trees_are_breadth_first() {
        let tree = crate::atree::parse(
            r##"{ "$dialect": "atree/1", "root": { "id": "r", "x": 0, "y": 0, "children": [
              { "id": "a", "x": 0, "y": 1, "children": [ { "id": "a1", "x": 0, "y": 2 } ] },
              { "id": "b", "x": 1, "y": 1, "color": "#ef4444", "data": { "cost": 2 } } ] } }"##,
        )
        .unwrap();
        let bytes = encode_tree(&tree, Vec::new());
        let ids: Vec<String> = (0..4).map(|r| cell(&bytes, "NODES", r, 1)).collect();
        assert_eq!(ids, ["r", "a", "b", "a1"]);
        // Root: children 1 and 2; a: child 3.
        assert_eq!(cell(&bytes, "NODES", 0, 8), "1");
        assert_eq!(cell(&bytes, "NODES", 0, 9), "2");
        assert_eq!(cell(&bytes, "NODES", 1, 8), "3");
        assert_eq!(cell(&bytes, "NODES", 3, 7), "1");
        assert_eq!(cell(&bytes, "NODES", 2, 6), "#ef4444ff");
        assert_eq!(cell(&bytes, "PROPS", 0, 3), "2");
        let graph = crate::agraph::Graph::new();
        assert_eq!(
            rows(&encode_graph(&graph, Vec::new())).unwrap()[0],
            ("Nodes", "1".into())
        );
    }
}
