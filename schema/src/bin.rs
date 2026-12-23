//! The compiled forms: `.aschema.bin`, `.adata.bin` and the struct chunks of attached structs;
//! see docs/spec/aschema.bin.md, docs/spec/adata.bin.md and docs/spec/astruct.md.

use std::collections::HashMap;

use assetc_id::fnv1a64;
use serde_json::Value;

use crate::aschema::{Body, Schema, Ty, parse_type};
use crate::chunks::{Bytes, Strings, Writer};

/// The format name of an `.aschema.bin`.
pub const ASCHEMA: &str = "ASCHEMA";
/// The format name of an `.adata.bin`.
pub const ADATA: &str = "ADATA";
/// The `.aschema.bin` version.
pub const SCHEMA_VERSION: u32 = 1;
/// The `.adata.bin` version: 2 added `REFS`; see docs/spec/adata.bin.md.
pub const DATA_VERSION: u32 = 2;

/// Adds text to `strings`, as `offset len` in `out`.
fn text(out: &mut Bytes, strings: &mut Strings, text: &str) {
    let (at, len) = strings.add(text);
    out.u32(at).u32(len);
}

fn f64s(out: &mut Bytes, v: f64) {
    out.u64(v.to_bits());
}

/// `#rrggbb[aa]` as `R G B A` bytes, all zero without one.
fn color_bytes(color: Option<&str>) -> [u8; 4] {
    color
        .and_then(assetc_colors::space::parse_hex)
        .unwrap_or([0; 4])
}

/// A schema as an `.aschema.bin`; see docs/spec/aschema.bin.md.
pub fn encode_schema(schema: &Schema) -> Vec<u8> {
    let (mut types, mut fields, mut values) =
        (Bytes::default(), Bytes::default(), Bytes::default());
    let mut strings = Strings::default();
    let (mut field_count, mut value_count) = (0u32, 0u32);
    for t in &schema.types {
        types.u64(fnv1a64(t.name.as_bytes()));
        text(&mut types, &mut strings, &t.name);
        match &t.body {
            Body::Struct { fields: list, .. } => {
                types.u32(0).u32(field_count).u32(list.len() as u32).u32(0);
                for f in list {
                    field_count += 1;
                    fields.u64(fnv1a64(f.name.as_bytes()));
                    for value in [&f.name, &f.ty, &f.label, &f.group, &f.doc] {
                        text(&mut fields, &mut strings, value);
                    }
                    let default = match (&f.default, parse_type(&f.ty)) {
                        (Some(d), Ok(ty)) => crate::aschema::canonical(&ty, d).to_string(),
                        (Some(d), Err(_)) => d.to_string(),
                        (None, _) => String::new(),
                    };
                    for value in [&default, &f.show_if, &f.hide_if, &f.widget] {
                        text(&mut fields, &mut strings, value);
                    }
                    let number =
                        |n: &Option<serde_json::Number>| n.as_ref().and_then(|n| n.as_f64());
                    let mut flags = u32::from(f.optional) | u32::from(f.readonly) << 1;
                    for (bit, value) in [
                        (2, number(&f.min)),
                        (3, number(&f.max)),
                        (4, number(&f.step)),
                    ] {
                        f64s(&mut fields, value.unwrap_or(0.0));
                        flags |= u32::from(value.is_some()) << bit;
                    }
                    flags |= u32::from(f.default.is_some()) << 5;
                    let order = number(&f.order);
                    flags |= u32::from(order.is_some()) << 6;
                    fields.u32(flags).f32s(&[order.unwrap_or(0.0) as f32]);
                }
            }
            Body::Enum { values: list } => {
                types.u32(1).u32(value_count).u32(list.len() as u32).u32(0);
                for v in list {
                    value_count += 1;
                    values.u64(fnv1a64(v.as_bytes()));
                    text(&mut values, &mut strings, v);
                }
            }
        }
    }
    let mut desc = Bytes::default();
    desc.u32(schema.types.len() as u32)
        .u32(field_count)
        .u32(value_count)
        .u32(0);
    let mut writer = Writer::new(ASCHEMA, SCHEMA_VERSION);
    writer
        .chunk("DESC", desc.take())
        .chunk("TYPES", types.take())
        .chunk("FIELDS", fields.take())
        .chunk("VALUES", values.take())
        .chunk("STRINGS", strings.0);
    writer.finish()
}

/// The `VALUES` being built for an `.adata.bin`.
struct Rec<'a> {
    schema: &'a Schema,
    values: Vec<[u8; 24]>,
    strings: Strings,
    /// Every instance a ref can name, by type and id: its file's asset ID and its index there.
    targets: HashMap<(&'a str, &'a str), (u64, u32)>,
    /// `REFS`: the targets refs name, in order of first use.
    refs: Vec<(u64, u64, u32)>,
}

impl Rec<'_> {
    fn put(&mut self, slot: usize, name: u64, kind: u32, count: u32, payload: [u8; 8]) {
        let v = &mut self.values[slot];
        v[0..8].copy_from_slice(&name.to_le_bytes());
        v[8..12].copy_from_slice(&kind.to_le_bytes());
        v[12..16].copy_from_slice(&count.to_le_bytes());
        v[16..24].copy_from_slice(&payload);
    }

    fn text(&mut self, text: &str) -> ([u8; 8], u32) {
        let (at, len) = self.strings.add(text);
        let mut payload = [0; 8];
        payload[0..4].copy_from_slice(&at.to_le_bytes());
        (payload, len)
    }

    /// Reserves `n` slots one after another; returns the first.
    fn reserve(&mut self, n: usize) -> usize {
        let first = self.values.len();
        self.values.resize(first + n, [0; 24]);
        first
    }

    fn children(&mut self, slot: usize, name: u64, kind: u32, items: &[(u64, Option<Ty>, Value)]) {
        let first = self.reserve(items.len());
        let mut payload = [0; 8];
        payload[0..4].copy_from_slice(&(first as u32).to_le_bytes());
        self.put(slot, name, kind, items.len() as u32, payload);
        for (i, (child, ty, v)) in items.iter().enumerate() {
            self.value(first + i, *child, ty.as_ref(), v);
        }
    }

    /// Writes `v` (of type `ty` when known) into `slot`; see docs/spec/adata.bin.md#value-24-bytes.
    fn value(&mut self, slot: usize, name: u64, ty: Option<&Ty>, v: &Value) {
        let float = |f: f64| f.to_bits().to_le_bytes();
        match (ty, v) {
            (_, Value::Null) => self.put(slot, name, 0, 0, [0; 8]),
            (_, Value::Bool(b)) => self.put(slot, name, 1, 0, u64::from(*b).to_le_bytes()),
            (Some(Ty::Prim(c @ ("rgb" | "rgba"))), Value::String(s)) => {
                let mut rgba = color_bytes(Some(s));
                if *c == "rgb" {
                    rgba[3] = 255;
                }
                let mut payload = [0; 8];
                payload[0..4].copy_from_slice(&rgba);
                self.put(slot, name, 5, 0, payload);
            }
            (Some(Ty::Prim("curve")), Value::Array(points)) => {
                let items: Vec<(u64, Option<Ty>, Value)> = points
                    .iter()
                    .map(|p| (0, Some(Ty::List(Box::new(Ty::Prim("f32")))), p.clone()))
                    .collect();
                self.children(slot, name, 7, &items);
            }
            (Some(Ty::Prim("gradient")), Value::Array(stops)) => {
                let items: Vec<(u64, Option<Ty>, Value)> = stops
                    .iter()
                    .map(|s| (0, Some(Ty::Named("$stop".into())), s.clone()))
                    .collect();
                self.children(slot, name, 7, &items);
            }
            // A gradient stop: its position, then its color.
            (Some(Ty::Named(n)), Value::Array(stop)) if n == "$stop" => {
                let items: Vec<(u64, Option<Ty>, Value)> = stop
                    .iter()
                    .zip([Ty::Prim("f32"), Ty::Prim("rgba")])
                    .map(|(v, ty)| (0, Some(ty), v.clone()))
                    .collect();
                self.children(slot, name, 7, &items);
            }
            (Some(Ty::List(item)), Value::Array(items)) => {
                let items: Vec<(u64, Option<Ty>, Value)> = items
                    .iter()
                    .map(|v| (0, Some((**item).clone()), v.clone()))
                    .collect();
                self.children(slot, name, 7, &items);
            }
            (Some(Ty::Asset(_)), Value::String(path)) => {
                let id = crate::aschema::asset_id(path);
                self.put(slot, name, 10, 0, id.to_le_bytes());
            }
            (Some(Ty::Ref(target)), Value::String(s)) => {
                let (mut payload, len) = self.text(s);
                let index = match self.targets.get(&(target.to_string().as_str(), s.as_str())) {
                    Some(&(file, instance)) => {
                        let target = (file, fnv1a64(s.as_bytes()), instance);
                        let at = self.refs.iter().position(|r| *r == target);
                        at.unwrap_or_else(|| {
                            self.refs.push(target);
                            self.refs.len() - 1
                        }) as u32
                    }
                    None => u32::MAX,
                };
                payload[4..8].copy_from_slice(&index.to_le_bytes());
                self.put(slot, name, 8, len, payload);
            }
            (Some(ty @ Ty::Prim(_)), Value::Number(n)) if ty.is_integer() => {
                let i = n
                    .as_i64()
                    .unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64);
                self.put(slot, name, 2, 0, i.to_le_bytes());
            }
            (Some(Ty::Named(n)), v) if self.schema.type_index(n).is_some() => {
                let index = self.schema.type_index(n).unwrap_or_default();
                match (&self.schema.types[index].body, v) {
                    (Body::Enum { values }, Value::String(s)) => {
                        let position = values.iter().position(|e| e == s).unwrap_or(0) as u32;
                        let (mut payload, len) = self.text(s);
                        payload[4..8].copy_from_slice(&position.to_le_bytes());
                        self.put(slot, name, 9, len, payload);
                    }
                    (Body::Struct { fields, .. }, Value::Object(o)) => {
                        let items: Vec<(u64, Option<Ty>, Value)> = fields
                            .iter()
                            .map(|f| {
                                let v = o.get(&f.name).cloned().unwrap_or(Value::Null);
                                (fnv1a64(f.name.as_bytes()), parse_type(&f.ty).ok(), v)
                            })
                            .collect();
                        self.children(slot, name, 6, &items);
                    }
                    _ => self.value(slot, name, None, v),
                }
            }
            (_, Value::Number(n)) => match (ty, n.as_i64()) {
                (None, Some(i)) => self.put(slot, name, 2, 0, i.to_le_bytes()),
                _ => self.put(slot, name, 3, 0, float(n.as_f64().unwrap_or(0.0))),
            },
            (_, Value::String(s)) => {
                let (payload, len) = self.text(s);
                self.put(slot, name, 4, len, payload);
            }
            (_, Value::Array(items)) => {
                let items: Vec<(u64, Option<Ty>, Value)> =
                    items.iter().map(|v| (0, None, v.clone())).collect();
                self.children(slot, name, 7, &items);
            }
            (_, Value::Object(o)) => {
                let items: Vec<(u64, Option<Ty>, Value)> = o
                    .iter()
                    .map(|(k, v)| (fnv1a64(k.as_bytes()), None, v.clone()))
                    .collect();
                self.children(slot, name, 6, &items);
            }
        }
    }
}

/// A data file at `file` (input-relative) as an `.adata.bin`, every field resolved, its refs
/// pointing into it or the project's `others`; see docs/spec/adata.bin.md.
pub fn encode_data(
    data: &crate::adata::DataFile,
    schema: &Schema,
    file: &str,
    others: &[crate::adata::Target],
) -> Vec<u8> {
    let own = crate::aschema::asset_id(file);
    let mut targets = HashMap::new();
    // An instance's index in `INSTANCE`: instances of a struct, in file order.
    let compiled = data
        .instances
        .iter()
        .filter(|i| crate::adata::struct_index(schema, &i.ty).is_some());
    for (index, inst) in compiled.enumerate() {
        targets
            .entry((inst.ty.as_str(), inst.id.as_str()))
            .or_insert((own, index as u32));
    }
    for t in others {
        targets
            .entry((t.ty.as_str(), t.id.as_str()))
            .or_insert((crate::aschema::asset_id(&t.file), t.index as u32));
    }
    let mut rec = Rec {
        schema,
        values: Vec::new(),
        strings: Strings::default(),
        targets,
        refs: Vec::new(),
    };
    let (mut types, mut instances) = (Bytes::default(), Bytes::default());
    let mut used: Vec<&str> = Vec::new();
    for inst in &data.instances {
        let Some(si) = crate::adata::struct_index(schema, &inst.ty) else {
            continue;
        };
        let type_index = match used.iter().position(|t| *t == inst.ty) {
            Some(i) => i,
            None => {
                used.push(&inst.ty);
                types.u64(fnv1a64(inst.ty.as_bytes()));
                let (at, len) = rec.strings.add(&inst.ty);
                types.u32(at).u32(len);
                used.len() - 1
            }
        };
        let slot = rec.reserve(1);
        let resolved = crate::adata::resolve(schema, si, &inst.values, None);
        rec.value(
            slot,
            0,
            Some(&Ty::Named(inst.ty.clone())),
            &Value::Object(resolved),
        );
        instances
            .u32(type_index as u32)
            .u32(slot as u32)
            .u64(fnv1a64(inst.id.as_bytes()));
        let (at, len) = rec.strings.add(&inst.id);
        instances.u32(at).u32(len).u64(0);
    }
    let mut desc = Bytes::default();
    desc.u32(data.instances.len() as u32)
        .u32(rec.values.len() as u32)
        .u32(used.len() as u32)
        .u32(rec.refs.len() as u32);
    let values: Vec<u8> = rec.values.concat();
    let mut refs = Bytes::default();
    for (file, id, instance) in &rec.refs {
        refs.u64(*file).u64(*id).u32(*instance).u32(0);
    }
    let mut writer = Writer::new(ADATA, DATA_VERSION);
    writer
        .chunk("DESC", desc.take())
        .chunk("TYPES", types.take())
        .chunk("INSTANCE", instances.take())
        .chunk("VALUES", values)
        .chunk("REFS", refs.take())
        .chunk("STRINGS", rec.strings.0);
    writer.finish()
}

/// Where the instances refs can name are: by type and id, their file's asset ID and index.
type Targets<'a> = HashMap<(&'a str, &'a str), (u64, u32)>;

/// The struct chunks of attached structs, every owner's values resolved; see
/// docs/spec/astruct.md. Every attachment must name a struct of a schema that was read.
pub fn encode_structs(
    scopes: &[crate::structs::Scope],
    schemas: &crate::structs::Schemas,
) -> Vec<(&'static str, Vec<u8>)> {
    use crate::structs::{resolve_attachment, schema_id};
    let resolved: Vec<_> = scopes
        .iter()
        .flat_map(|s| s.attachments)
        .filter_map(|a| resolve_attachment(a, schemas).ok())
        .collect();
    let Some(&(first, _)) = resolved.first() else {
        return Vec::new();
    };
    // Each schema's project, for refs.
    let targets: HashMap<&str, Targets> = schemas
        .iter()
        .map(|(key, loaded)| {
            let map = loaded
                .targets
                .iter()
                .map(|t| {
                    let at = (crate::aschema::asset_id(&t.file), t.index as u32);
                    ((t.ty.as_str(), t.id.as_str()), at)
                })
                .collect();
            (key.as_str(), map)
        })
        .collect();
    let mut rec = Rec {
        schema: first,
        values: Vec::new(),
        strings: Strings::default(),
        targets: HashMap::new(),
        refs: Vec::new(),
    };
    let mut records = Bytes::default();
    let mut order: Vec<&crate::structs::Scope> = scopes.iter().collect();
    order.sort_by_key(|s| s.scope);
    for scope in order {
        let mut owners: Vec<&crate::structs::Owner> = scope.owners.iter().collect();
        owners.sort_by_key(|o| o.item);
        for owner in owners {
            for a in scope.attachments {
                let Ok((schema, si)) = resolve_attachment(a, schemas) else {
                    continue;
                };
                rec.schema = schema;
                rec.targets = targets.get(a.schema.as_str()).cloned().unwrap_or_default();
                let empty = serde_json::Map::new();
                let set = owner
                    .values
                    .get(&a.ty)
                    .and_then(Value::as_object)
                    .unwrap_or(&empty);
                let value = crate::adata::resolve(schema, si, set, None);
                let slot = rec.reserve(1);
                rec.value(
                    slot,
                    0,
                    Some(&Ty::Named(a.ty.clone())),
                    &Value::Object(value),
                );
                records
                    .u32(scope.scope)
                    .u32(owner.item)
                    .u64(fnv1a64(a.ty.as_bytes()));
                let (at, len) = rec.strings.add(&a.ty);
                let rel = &schemas[&a.schema].rel;
                records
                    .u32(at)
                    .u32(len)
                    .u64(schema_id(rel))
                    .u32(slot as u32)
                    .u32(0);
            }
        }
    }
    let mut refs = Bytes::default();
    for (file, id, instance) in &rec.refs {
        refs.u64(*file).u64(*id).u32(*instance).u32(0);
    }
    vec![
        ("STRUCTS", records.take()),
        ("SVALUES", rec.values.concat()),
        ("SREFS", refs.take()),
        ("SSTRINGS", rec.strings.0),
    ]
}
