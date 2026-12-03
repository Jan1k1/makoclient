use mako_world::SectionPos;
use mako_world_v774::{AIR, BlockRegistry, BlockState, Column, Section, World};

use crate::mesher::{FACE_SLOTS, PALETTE_SIZE, PASS_OPAQUE, SectionMesh, TerrainSettings};
use crate::occlusion::Connectivity;
use crate::vertex::{FACE_CROSS, MODEL_BIAS, ModelVertexFields, PackedVertex};

use super::models::{ModelSetV774, TintKind};

const SECTION_SIZE: usize = 16;
const PAD: usize = SECTION_SIZE + 2;
const PAD_LAYER: usize = PAD * PAD;
const PAD_VOLUME: usize = PAD * PAD * PAD;
const MODEL_UNITS: u32 = 128;

const WHITE_TINT: u32 = 0xFF_FFFF;
const GRASS_TINT: u32 = 0x7C_BD6B;
const FOLIAGE_TINT: u32 = 0x48_B518;
const WATER_TINT: u32 = 0x3F_76E4;

const FACE_OFFSETS: [isize; 6] = [
    PAD_LAYER as isize,
    -(PAD_LAYER as isize),
    -(PAD as isize),
    PAD as isize,
    1,
    -1,
];

const FACE_TANGENTS: [[isize; 2]; 6] = [
    [1, PAD as isize],
    [1, PAD as isize],
    [1, PAD_LAYER as isize],
    [1, PAD_LAYER as isize],
    [PAD_LAYER as isize, PAD as isize],
    [PAD_LAYER as isize, PAD as isize],
];

const FACE_AXES: [[usize; 2]; 6] = [[0, 2], [0, 2], [0, 1], [0, 1], [1, 2], [1, 2]];

const FACE_CORNERS: [[[u32; 3]; 4]; 6] = [
    [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
    [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
    [[1, 1, 0], [1, 0, 0], [0, 0, 0], [0, 1, 0]],
    [[0, 1, 1], [0, 0, 1], [1, 0, 1], [1, 1, 1]],
    [[1, 1, 1], [1, 0, 1], [1, 0, 0], [1, 1, 0]],
    [[0, 1, 0], [0, 0, 0], [0, 0, 1], [0, 1, 1]],
];

const FACE_CORNER_SLOTS: [[[usize; 2]; 4]; 6] = face_corner_slots();

const fn face_corner_slots() -> [[[usize; 2]; 4]; 6] {
    let mut out = [[[0usize; 2]; 4]; 6];
    let mut face = 0;
    while face < 6 {
        let (t1, t2) = match face {
            0 | 1 => (0, 2),
            2 | 3 => (0, 1),
            _ => (1, 2),
        };
        let mut c = 0;
        while c < 4 {
            let corner = FACE_CORNERS[face][c];
            out[face][c] = [
                if corner[t1] == 1 { 2 } else { 0 },
                if corner[t2] == 1 { 2 } else { 0 },
            ];
            c += 1;
        }
        face += 1;
    }
    out
}

const fn pad_index(x: usize, y: usize, z: usize) -> usize {
    (y + 1) * PAD_LAYER + (z + 1) * PAD + (x + 1)
}

#[derive(Clone, Copy)]
struct VertexLight {
    sky: u32,
    block: u32,
    ao: u32,
}

impl VertexLight {
    const fn flat(sky: u8, block: u8) -> Self {
        Self {
            sky: sky as u32 * 16,
            block: block as u32 * 16,
            ao: 0,
        }
    }
}

struct Cells<'a> {
    padded: &'a [BlockState; PAD_VOLUME],
    sky: &'a [u8; PAD_VOLUME],
    block: &'a [u8; PAD_VOLUME],
    registry: &'a BlockRegistry,
    models: &'a ModelSetV774,
    fancy: bool,
}

impl Cells<'_> {
    fn is_solid(&self, state: BlockState) -> bool {
        self.models
            .model(state)
            .is_some_and(|m| m.occludes || (!self.fancy && m.is_leaves))
    }

    fn cell(&self, i: usize) -> (u8, u8, bool) {
        let state = self.padded[i];
        let solid = self.is_solid(state);
        let mut sky = self.sky[i];
        let mut block = self.block[i];
        if !solid && !self.registry.is_air(state) && sky == 0 && block == 0 {
            for offset in FACE_OFFSETS {
                let ni = i.wrapping_add_signed(offset);
                if let (Some(&ns), Some(&nb)) = (self.sky.get(ni), self.block.get(ni)) {
                    sky = sky.max(ns);
                    block = block.max(nb);
                }
            }
        }
        (sky, block, solid)
    }

    fn flat_light(&self, i: usize) -> VertexLight {
        let (sky, block, _) = self.cell(i);
        VertexLight::flat(sky, block)
    }

    fn face_lights(&self, n: usize, face: usize, smooth: u8) -> [VertexLight; 4] {
        if smooth == 0 {
            return [self.flat_light(n); 4];
        }
        let [t1, t2] = FACE_TANGENTS[face];
        let mut sky = [[0u8; 3]; 3];
        let mut block = [[0u8; 3]; 3];
        let mut solid = [[false; 3]; 3];
        let mut any_solid = false;
        for a in 0..3 {
            for b in 0..3 {
                let i = n.wrapping_add_signed((a as isize - 1) * t1 + (b as isize - 1) * t2);
                (sky[a][b], block[a][b], solid[a][b]) = self.cell(i);
                any_solid |= solid[a][b];
            }
        }
        let center_sky = sky[1][1];
        let center_block = block[1][1];
        if !any_solid
            && sky.iter().flatten().all(|&s| s == center_sky)
            && block.iter().flatten().all(|&b| b == center_block)
        {
            return [VertexLight::flat(center_sky, center_block); 4];
        }
        FACE_CORNER_SLOTS[face].map(|[a, b]| {
            let solid1 = solid[a][1];
            let solid2 = solid[1][b];
            let (corner_sky, corner_block, corner_solid) = if solid1 && solid2 {
                (sky[a][1], block[a][1], solid1)
            } else {
                (sky[a][b], block[a][b], solid[a][b])
            };
            let mut s_sum = u32::from(center_sky);
            let mut b_sum = u32::from(center_block);
            for (cs, cb) in [
                (sky[a][1], block[a][1]),
                (sky[1][b], block[1][b]),
                (corner_sky, corner_block),
            ] {
                let (cs, cb) = if cs == 0 && cb == 0 {
                    (center_sky, center_block)
                } else {
                    (cs, cb)
                };
                s_sum += u32::from(cs);
                b_sum += u32::from(cb);
            }
            let ao = if smooth >= 2 {
                u32::from(solid[1][1])
                    + u32::from(solid1)
                    + u32::from(solid2)
                    + u32::from(corner_solid)
            } else {
                0
            };
            VertexLight {
                sky: s_sum * 4,
                block: b_sum * 4,
                ao,
            }
        })
    }
}

pub struct MesherV774 {
    padded: Box<[BlockState; PAD_VOLUME]>,
    sky: Box<[u8; PAD_VOLUME]>,
    block: Box<[u8; PAD_VOLUME]>,
    lists: [[Vec<PackedVertex>; FACE_SLOTS]; 3],
    flood_stack: Vec<u16>,
    settings: TerrainSettings,
}

impl Default for MesherV774 {
    fn default() -> Self {
        Self::new()
    }
}

impl MesherV774 {
    pub fn new() -> Self {
        Self::with_settings(TerrainSettings::default())
    }

    pub fn with_settings(settings: TerrainSettings) -> Self {
        Self {
            padded: vec![AIR; PAD_VOLUME]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!()),
            sky: vec![15; PAD_VOLUME]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!()),
            block: vec![0; PAD_VOLUME]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!()),
            lists: std::array::from_fn(|_| std::array::from_fn(|_| Vec::new())),
            flood_stack: Vec::with_capacity(256),
            settings,
        }
    }

    pub fn set_settings(&mut self, settings: TerrainSettings) {
        self.settings = settings;
    }

    pub fn mesh_section(
        &mut self,
        world: &World,
        registry: &BlockRegistry,
        models: &ModelSetV774,
        pos: SectionPos,
    ) -> SectionMesh {
        let Ok(section_idx) = usize::try_from(pos.y - world.dimension.min_section_y()) else {
            return SectionMesh::default();
        };
        if section_idx >= world.dimension.sections() {
            return SectionMesh::default();
        }
        let Some(center_col) = world.column(pos.x, pos.z) else {
            return SectionMesh::default();
        };
        let Some(center_sec) = center_col.sections.get(section_idx) else {
            return SectionMesh::default();
        };
        if matches!(center_sec, Section::Uniform(s) if registry.is_air(*s)) {
            return SectionMesh::default();
        }

        self.load_padded(world, pos, center_col, section_idx);
        for list in self.lists.iter_mut().flatten() {
            list.clear();
        }

        let connectivity = self.connectivity(models);
        let cells = Cells {
            padded: &self.padded,
            sky: &self.sky,
            block: &self.block,
            registry,
            models,
            fancy: self.settings.fancy,
        };
        let fancy = self.settings.fancy;
        let smooth = self.settings.smooth_lighting;
        let half = MODEL_BIAS + 64;

        for y in 0..SECTION_SIZE {
            for z in 0..SECTION_SIZE {
                let row = pad_index(0, y, z);
                for x in 0..SECTION_SIZE {
                    let i = row + x;
                    let state = cells.padded[i];
                    if registry.is_air(state) {
                        continue;
                    }
                    let Some(model) = models.model(state) else {
                        continue;
                    };
                    let pass = if !fancy && model.is_leaves {
                        PASS_OPAQUE
                    } else {
                        usize::from(model.pass)
                    };
                    let origin = [x as u32, y as u32, z as u32];
                    let base = origin.map(|o| o * MODEL_UNITS);
                    let own = cells.flat_light(i);
                    let mut cached: [Option<[VertexLight; 4]>; 6] = [None; 6];

                    for quad in models.quads(model) {
                        let cull = usize::from(quad.cull);
                        let neighbour =
                            (cull < 6).then(|| i.wrapping_add_signed(FACE_OFFSETS[cull]));
                        if let Some(n) = neighbour {
                            let n_state = cells.padded[n];
                            if let Some(n_model) = models.model(n_state) {
                                if n_model.occludes || (!fancy && n_model.is_leaves) {
                                    continue;
                                }
                                if model.is_liquid
                                    && n_model.is_liquid
                                    && same_block(registry, state, n_state)
                                {
                                    continue;
                                }
                                if model.is_translucent && !model.is_liquid && n_state == state {
                                    continue;
                                }
                            }
                        }

                        let smooth_lights = match neighbour {
                            Some(n) if model.ambient_occlusion && smooth > 0 => Some(
                                *cached[cull]
                                    .get_or_insert_with(|| cells.face_lights(n, cull, smooth)),
                            ),
                            _ => None,
                        };
                        let flat = neighbour.map_or(own, |n| cells.flat_light(n));
                        let tint = if quad.tint_index >= 0 {
                            match model.tint_kind {
                                TintKind::None => 0,
                                TintKind::Grass => 1,
                                TintKind::Foliage => 2,
                                TintKind::Water => 3,
                            }
                        } else {
                            0
                        };
                        let slot = if quad.cull < 6 && quad.normal == quad.cull {
                            usize::from(quad.cull)
                        } else {
                            FACE_CROSS as usize
                        };
                        let list = &mut self.lists[pass][slot];
                        for (corner, uv) in quad.corners.iter().zip(&quad.uvs) {
                            let light = match smooth_lights {
                                Some(lights) => {
                                    let [t1, t2] = FACE_AXES[cull];
                                    let cslot = [
                                        if u32::from(corner[t1]) > half { 2 } else { 0 },
                                        if u32::from(corner[t2]) > half { 2 } else { 0 },
                                    ];
                                    FACE_CORNER_SLOTS[cull]
                                        .iter()
                                        .position(|s| *s == cslot)
                                        .map_or(flat, |idx| lights[idx])
                                }
                                None => flat,
                            };
                            list.push(PackedVertex::pack_model(ModelVertexFields {
                                x: base[0] + u32::from(corner[0]),
                                y: base[1] + u32::from(corner[1]),
                                z: base[2] + u32::from(corner[2]),
                                u: u32::from(uv[0]),
                                v: u32::from(uv[1]),
                                tile: u32::from(quad.tile),
                                tint,
                                shade: u32::from(quad.shade),
                                sky: light.sky,
                                block: light.block,
                                ao: light.ao,
                            }));
                        }
                    }
                }
            }
        }

        self.finish(connectivity)
    }

    fn load_padded(
        &mut self,
        world: &World,
        pos: SectionPos,
        center_col: &Column,
        section_idx: usize,
    ) {
        let center_sec = &center_col.sections[section_idx];
        let center_sky = &center_col.sky_light[section_idx + 1];
        let center_block = &center_col.block_light[section_idx + 1];

        for y in 0..SECTION_SIZE {
            for z in 0..SECTION_SIZE {
                let dst = pad_index(0, y, z);
                for x in 0..SECTION_SIZE {
                    self.padded[dst + x] = center_sec.get(x, y, z);
                    self.sky[dst + x] = center_sky.get(x, y, z);
                    self.block[dst + x] = center_block.get(x, y, z);
                }
            }
        }

        let mut cols: [Option<&Column>; 9] = [None; 9];
        for dz in -1..=1i32 {
            for dx in -1..=1i32 {
                cols[((dz + 1) * 3 + dx + 1) as usize] = world.column(pos.x + dx, pos.z + dz);
            }
        }

        let side = |a: usize| match a {
            0 => (0usize, SECTION_SIZE - 1),
            a if a > SECTION_SIZE => (2, 0),
            a => (1, a - 1),
        };
        let base_y = pos.y * SECTION_SIZE as i32;
        let min_y = world.dimension.min_y;
        let height = world.dimension.height;

        for py in 0..PAD {
            let wy = base_y + py as i32 - 1;
            let block_sec = wy
                .checked_sub(min_y)
                .and_then(|off| u32::try_from(off).ok())
                .filter(|&off| off < height)
                .map(|off| ((off / 16) as usize, (off & 15) as usize));
            let light_sec = world.dimension.light_section_index(wy);

            for pz in 0..PAD {
                let border_row = py == 0 || py == PAD - 1 || pz == 0 || pz == PAD - 1;
                let step = if border_row { 1 } else { PAD - 1 };
                let (cz, lz) = side(pz);

                for px in (0..PAD).step_by(step) {
                    let (cx, lx) = side(px);
                    let idx = py * PAD_LAYER + pz * PAD + px;
                    match cols[cz * 3 + cx] {
                        Some(col) => {
                            self.padded[idx] = match block_sec {
                                Some((sec_i, ly)) => {
                                    col.sections.get(sec_i).map_or(AIR, |s| s.get(lx, ly, lz))
                                }
                                None => AIR,
                            };
                            match light_sec {
                                Some((li, ly)) => {
                                    self.sky[idx] =
                                        col.sky_light.get(li).map_or(15, |l| l.get(lx, ly, lz));
                                    self.block[idx] =
                                        col.block_light.get(li).map_or(0, |l| l.get(lx, ly, lz));
                                }
                                None => {
                                    self.sky[idx] = 15;
                                    self.block[idx] = 0;
                                }
                            }
                        }
                        None => {
                            self.padded[idx] = AIR;
                            self.sky[idx] = 15;
                            self.block[idx] = 0;
                        }
                    }
                }
            }
        }
    }

    fn connectivity(&mut self, models: &ModelSetV774) -> Connectivity {
        let fancy = self.settings.fancy;
        let mut rows = [0u16; 256];
        let mut open_cells = 0u32;
        for y in 0..SECTION_SIZE {
            for z in 0..SECTION_SIZE {
                let base = pad_index(0, y, z);
                let mut row = 0u16;
                for (x, &state) in self.padded[base..base + SECTION_SIZE].iter().enumerate() {
                    let occludes = models
                        .model(state)
                        .is_some_and(|m| m.occludes || (!fancy && m.is_leaves));
                    if !occludes {
                        row |= 1 << x;
                    }
                }
                rows[y * SECTION_SIZE + z] = row;
                open_cells += row.count_ones();
            }
        }
        match open_cells {
            0 => Connectivity::CLOSED,
            4096 => Connectivity::OPEN,
            _ => Connectivity::from_open_rows(&rows, &mut self.flood_stack),
        }
    }

    fn finish(&self, connectivity: Connectivity) -> SectionMesh {
        let mut counts = [0u32; 3];
        let mut face_counts = [[0u32; FACE_SLOTS]; 3];
        let mut total = 0usize;
        for (pass, lists) in self.lists.iter().enumerate() {
            for (face, list) in lists.iter().enumerate() {
                face_counts[pass][face] = list.len() as u32;
                counts[pass] += list.len() as u32;
                total += list.len();
            }
        }
        if total == 0 {
            return SectionMesh {
                connectivity,
                ..SectionMesh::default()
            };
        }
        let mut vertices = Vec::with_capacity(total);
        for list in self.lists.iter().flatten() {
            vertices.extend_from_slice(list);
        }
        let mut tints = [WHITE_TINT; PALETTE_SIZE];
        tints[1] = GRASS_TINT;
        tints[2] = FOLIAGE_TINT;
        tints[3] = WATER_TINT;
        SectionMesh {
            vertices,
            counts,
            face_counts,
            connectivity,
            tints,
        }
    }
}

fn same_block(registry: &BlockRegistry, a: BlockState, b: BlockState) -> bool {
    match (registry.block(a), registry.block(b)) {
        (Some(ba), Some(bb)) => ba.short_name == bb.short_name,
        _ => a == b,
    }
}

pub fn mesh_column(
    mesher: &mut MesherV774,
    world: &World,
    registry: &BlockRegistry,
    models: &ModelSetV774,
    chunk_x: i32,
    chunk_z: i32,
) -> Vec<(SectionPos, SectionMesh)> {
    let min_sec = world.dimension.min_section_y();
    (0..world.dimension.sections())
        .filter_map(|idx| {
            let pos = SectionPos {
                x: chunk_x,
                y: min_sec + idx as i32,
                z: chunk_z,
            };
            let mesh = mesher.mesh_section(world, registry, models, pos);
            (!mesh.vertices.is_empty()).then_some((pos, mesh))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use mako_protocol::Packet;
    use mako_protocol::codec::{write_i16, write_i32, write_i64, write_u8, write_var_int};
    use mako_protocol::v774::chunk::{ChunkData, LIGHT_ARRAY_BYTES};
    use mako_world_v774::Dimension;

    use crate::mesher::{PASS_CUTOUT, PASS_TRANSLUCENT};

    use super::*;

    const SAMPLE_REPORT: &[u8] = br#"{
        "minecraft:air": {"states": [{"id": 0, "default": true}]},
        "minecraft:stone": {"states": [{"id": 1, "default": true}]},
        "minecraft:oak_leaves": {"states": [{"id": 2, "default": true}]},
        "minecraft:water": {"states": [{"id": 3, "default": true, "properties": {"level": "0"}}]}
    }"#;

    const CUBE_ALL: &str = r##"{
        "textures": {"particle": "#all"},
        "elements": [{
            "from": [0, 0, 0], "to": [16, 16, 16],
            "faces": {
                "down": {"texture": "#all", "cullface": "down"},
                "up": {"texture": "#all", "cullface": "up"},
                "north": {"texture": "#all", "cullface": "north"},
                "south": {"texture": "#all", "cullface": "south"},
                "west": {"texture": "#all", "cullface": "west"},
                "east": {"texture": "#all", "cullface": "east"}
            }
        }]
    }"##;

    fn sample_assets() -> HashMap<String, Vec<u8>> {
        let mut files = HashMap::new();
        let mut put = |k: &str, v: &str| {
            files.insert(k.to_string(), v.as_bytes().to_vec());
        };
        put("assets/minecraft/models/block/cube_all.json", CUBE_ALL);
        put(
            "assets/minecraft/blockstates/stone.json",
            r#"{"variants": {"": {"model": "minecraft:block/stone"}}}"#,
        );
        put(
            "assets/minecraft/models/block/stone.json",
            r#"{"parent": "minecraft:block/cube_all", "textures": {"all": "minecraft:block/stone"}}"#,
        );
        put(
            "assets/minecraft/blockstates/oak_leaves.json",
            r#"{"variants": {"": {"model": "minecraft:block/oak_leaves"}}}"#,
        );
        put(
            "assets/minecraft/models/block/oak_leaves.json",
            r##"{"parent": "minecraft:block/cube_all", "textures": {"all": "minecraft:block/oak_leaves"}}"##,
        );
        files
    }

    fn empty_chunk(x: i32, z: i32, sky_fill: u8, block_fill: u8) -> ChunkData {
        let mut bytes = vec![0x2c];
        write_i32(&mut bytes, x);
        write_i32(&mut bytes, z);
        write_var_int(&mut bytes, 0);
        let mut data = Vec::new();
        for _ in 0..Dimension::OVERWORLD.sections() {
            write_i16(&mut data, 0);
            write_u8(&mut data, 0);
            write_var_int(&mut data, 0);
            write_u8(&mut data, 0);
            write_var_int(&mut data, 0);
        }
        write_var_int(&mut bytes, data.len() as i32);
        bytes.extend_from_slice(&data);
        write_var_int(&mut bytes, 0);

        let mask = 1i64 << 1;
        write_var_int(&mut bytes, 1);
        write_i64(&mut bytes, mask);
        write_var_int(&mut bytes, 1);
        write_i64(&mut bytes, mask);
        write_var_int(&mut bytes, 0);
        write_var_int(&mut bytes, 0);

        write_var_int(&mut bytes, 1);
        write_var_int(&mut bytes, LIGHT_ARRAY_BYTES as i32);
        bytes.extend(std::iter::repeat_n(
            (sky_fill << 4) | sky_fill,
            LIGHT_ARRAY_BYTES,
        ));

        write_var_int(&mut bytes, 1);
        write_var_int(&mut bytes, LIGHT_ARRAY_BYTES as i32);
        bytes.extend(std::iter::repeat_n(
            (block_fill << 4) | block_fill,
            LIGHT_ARRAY_BYTES,
        ));

        ChunkData::decode(&bytes).unwrap()
    }

    #[test]
    fn meshes_v774_blocks_culls_across_chunks_and_separates_passes() {
        let reg = BlockRegistry::from_blocks_report(SAMPLE_REPORT).unwrap();
        let assets = sample_assets();
        let models = ModelSetV774::build(&reg, &mut |p| assets.get(p).cloned());
        let mut world = World::new(Dimension::OVERWORLD);
        world.load_chunk(&empty_chunk(0, 0, 12, 5)).unwrap();
        world.load_chunk(&empty_chunk(1, 0, 15, 0)).unwrap();

        assert!(world.set_block(14, -64, 4, 1));
        assert!(world.set_block(15, -64, 4, 1));
        assert!(world.set_block(16, -64, 4, 1));
        assert!(world.set_block(2, -62, 2, 2));
        assert!(world.set_block(5, -62, 5, 3));

        let mut mesher = MesherV774::with_settings(TerrainSettings {
            smooth_lighting: 0,
            fancy: true,
            ..TerrainSettings::default()
        });
        let bottom = SectionPos { x: 0, y: -4, z: 0 };
        let mesh = mesher.mesh_section(&world, &reg, &models, bottom);

        assert_eq!(mesh.counts[PASS_OPAQUE], 9 * 4);
        assert_eq!(mesh.counts[PASS_CUTOUT], 6 * 4);
        assert_eq!(mesh.counts[PASS_TRANSLUCENT], 6 * 4);
        assert!(mesh.vertices.iter().all(|v| v.is_model()));
        assert!(mesh.connectivity.connects(0, 1));

        let first = mesh.opaque()[0].unpack_model();
        assert_eq!(first.sky, 12 * 16);
        assert_eq!(first.block, 5 * 16);

        let columns = mesh_column(&mut mesher, &world, &reg, &models, 0, 0);
        assert_eq!(columns.len(), 1);
        assert_eq!(columns[0].0, bottom);
    }

    #[test]
    fn smooth_lighting_and_fast_leaves_work_on_v774_sections() {
        let reg = BlockRegistry::from_blocks_report(SAMPLE_REPORT).unwrap();
        let assets = sample_assets();
        let models = ModelSetV774::build(&reg, &mut |p| assets.get(p).cloned());
        let mut world = World::new(Dimension::OVERWORLD);
        world.load_chunk(&empty_chunk(0, 0, 10, 2)).unwrap();

        assert!(world.set_block(4, -63, 4, 2));
        assert!(world.set_block(5, -63, 4, 2));

        let mut mesher = MesherV774::with_settings(TerrainSettings {
            smooth_lighting: 2,
            fancy: false,
            ..TerrainSettings::default()
        });
        let mesh = mesher.mesh_section(&world, &reg, &models, SectionPos { x: 0, y: -4, z: 0 });
        assert_eq!(mesh.counts[PASS_OPAQUE], 10 * 4);
        assert_eq!(mesh.counts[PASS_CUTOUT], 0);
    }
}
