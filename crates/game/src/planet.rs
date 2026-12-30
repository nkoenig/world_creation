//! The planet's surface, in triangular chunks that gain detail near the camera (TDD-03 section 3).

use crate::{
    Map, Place, WorldMap,
    camera::Rig,
    look,
    meshes::{Shape, standing},
    props,
    valley::Rebuilt,
};
use bevy::{
    light::NotShadowCaster,
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use sim::{
    RADIUS,
    grid::{FACES, corners},
    noise::{fbm, hash01, smoothstep},
    terrain::MAX_HEIGHT,
};
use std::sync::{
    Arc, Condvar, Mutex,
    mpsc::{Receiver, Sender, channel},
};

/// Edge divisions of one chunk. At level 0 the points are exactly the simulation's tiles.
const SEGMENTS: i32 = 32;
pub const MAX_LEVEL: u8 = 6;
/// Whole-number coordinates along one icosahedron edge, at the finest level.
const FACE_UNITS: i32 = SEGMENTS << MAX_LEVEL;
/// A chunk splits when the camera is closer than this many of its edge lengths.
const SPLIT_DISTANCE: f32 = 1.25;
/// The two coarsest levels split sooner, so the planet looks smooth from space.
const SPLIT_DISTANCE_COARSE: f32 = 2.2;
const UPLOADS_PER_FRAME: usize = 2;
const KEPT_CHUNKS: usize = 420;
/// Trees appear from this level on.
const TREE_LEVEL: u8 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChunkId {
    face: u8,
    level: u8,
    /// Whole-number face coordinates of the three corners. Chunks share exact points this way.
    corners: [[i32; 2]; 3],
}

impl ChunkId {
    fn root(face: u8) -> Self {
        Self { face, level: 0, corners: [[0, 0], [FACE_UNITS, 0], [0, FACE_UNITS]] }
    }

    fn children(self) -> [Self; 4] {
        let [a, b, c] = self.corners;
        let middle = |p: [i32; 2], q: [i32; 2]| [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
        let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
        [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]].map(|corners| Self { face: self.face, level: self.level + 1, corners })
    }

    fn unit(self, i: i32, j: i32) -> [i32; 2] {
        let [a, b, c] = self.corners;
        std::array::from_fn(|k| a[k] + ((b[k] - a[k]) * i + (c[k] - a[k]) * j) / SEGMENTS)
    }

    fn center(self) -> Vec3 {
        let [a, b, c] = self.corners.map(|p| direction(self.face, p));
        (a + b + c).normalize()
    }

    fn edge(self) -> f32 {
        1051.5 / f32::from(1u16 << self.level)
    }
}

fn direction(face: u8, p: [i32; 2]) -> Vec3 {
    static CORNERS: std::sync::LazyLock<[Vec3; 12]> = std::sync::LazyLock::new(corners);
    let [a, b, c] = FACES[face as usize].map(|k| CORNERS[k]);
    (a + (b - a) * (p[0] as f32 / FACE_UNITS as f32) + (c - a) * (p[1] as f32 / FACE_UNITS as f32)).normalize()
}

struct ChunkMesh {
    ground: Shape,
    water: Shape,
    trees: Shape,
    origin: Vec3,
    /// The villages it was drawn with.
    places: Arc<Vec<Arc<Place>>>,
}

fn build(map: &Map, id: ChunkId) -> ChunkMesh {
    let origin = id.center() * RADIUS;
    let row = |i: i32| (i * (2 * SEGMENTS + 3 - i) / 2) as usize;
    let mut points = Vec::with_capacity(561);
    for i in 0..=SEGMENTS {
        for j in 0..=SEGMENTS - i {
            let unit = id.unit(i, j);
            let d = direction(id.face, unit);
            points.push((d, map.terrain.height(d), unit));
        }
    }
    let mut mesh = ChunkMesh { ground: Shape::default(), water: Shape::default(), trees: Shape::default(), origin, places: map.places() };
    let skirt = id.edge() * 0.05;
    for i in 0..SEGMENTS {
        for j in 0..SEGMENTS - i {
            let (a, b, c) = (row(i) + j as usize, row(i + 1) + j as usize, row(i) + j as usize + 1);
            // Which sides lie on the chunk's own edge and need a skirt.
            let outer = [j == 0, i + j + 1 == SEGMENTS, i == 0];
            cell(map, &mut mesh, [points[a], points[b], points[c]], outer, skirt);
            if i + j + 1 < SEGMENTS {
                cell(map, &mut mesh, [points[b], points[b + 1], points[c]], [false; 3], skirt);
            }
        }
    }
    if id.level >= TREE_LEVEL {
        plant(map, &mesh.places, id, &points, &mut mesh.trees, origin);
    }
    mesh
}

type Point = (Vec3, f32, [i32; 2]);

fn cell(map: &Map, mesh: &mut ChunkMesh, corners: [Point; 3], outer: [bool; 3], skirt: f32) {
    let heights = corners.map(|p| p.1);
    let highest = heights.into_iter().fold(f32::MIN, f32::max);
    let lowest = heights.into_iter().fold(f32::MAX, f32::min);
    if highest > -2.5 {
        let p = corners.map(|(d, h, _)| d * (RADIUS + h) - mesh.origin);
        let up = (corners[0].0 + corners[1].0 + corners[2].0).normalize();
        let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        let color = look::ground(map, &mesh.places, up, heights.iter().sum::<f32>() / 3.0, (1.0 - normal.dot(up)) * 1.5);
        mesh.ground.triangle_with_normal(p, [color; 3], normal);
        for (k, _) in outer.iter().enumerate().filter(|(_, o)| **o) {
            let (q, r) = (p[k], p[(k + 1) % 3]);
            let (q_low, r_low) = (q - up * skirt, r - up * skirt);
            mesh.ground.triangle_with_normal([q, q_low, r], [color; 3], normal);
            mesh.ground.triangle_with_normal([r, q_low, r_low], [color; 3], normal);
        }
    }
    if lowest < 0.3 {
        // The sea is always at height zero, so its edges only need to cover the curve of the planet.
        let p = corners.map(|(d, _, _)| d * RADIUS - mesh.origin);
        let color = heights.map(|h| look::sea(h.min(-0.05)));
        let up = (corners[0].0 + corners[1].0 + corners[2].0).normalize();
        mesh.water.triangle_with_normal(p, color, up);
        for (k, _) in outer.iter().enumerate().filter(|(_, o)| **o) {
            let (q, r) = (p[k], p[(k + 1) % 3]);
            let drop = up * skirt.min(3.0);
            mesh.water.triangle_with_normal([q, q - drop, r], [color[k], color[k], color[(k + 1) % 3]], up);
            mesh.water.triangle_with_normal([r, q - drop, r - drop], [color[(k + 1) % 3], color[k], color[(k + 1) % 3]], up);
        }
    }
}

/// Trees stand on fixed grid points, so each one stays put at every level of detail.
fn plant(map: &Map, places: &[Arc<Place>], id: ChunkId, points: &[Point], trees: &mut Shape, origin: Vec3) {
    // About 2 units apart. Level 3 has only every second point, and makes its trees bigger.
    let spacing = FACE_UNITS >> 9;
    for &(d, _, unit) in points.iter().filter(|p| p.2[0] % spacing == 0 && p.2[1] % spacing == 0) {
        let chance = |salt| hash01(unit[0], unit[1], i32::from(id.face) * 16 + salt);
        let thick = smoothstep(-0.1, 0.3, fbm(d * 26.0, 3));
        if chance(0) > thick * 0.55 {
            continue;
        }
        let side = d.any_orthonormal_vector();
        let d = (d + (side * (chance(1) - 0.5) + d.cross(side) * (chance(2) - 0.5)) * 1.7 / RADIUS).normalize();
        let height = map.terrain.height(d);
        let warmth = map.terrain.temperature(d, height);
        let wet = map.terrain.moisture(d);
        if !(1.5..27.0).contains(&height) || warmth < 0.17 || chance(3) > smoothstep(0.33, 0.52, wet) {
            continue;
        }
        let in_river = map.terrain.site.local(d).is_some_and(|p| p.0.hypot(p.1) < 150.0 && (p.0 - sim::terrain::river_x(p.1)).abs() < 6.5);
        let mut near_village = false;
        let mut in_the_way = in_river;
        for place in places {
            let Some(p) = place.plan.site.local(d) else { continue };
            let (x, y) = (p.0 - place.plan.plaza.0, p.1 - place.plan.plaza.1);
            if x.hypot(y) < 34.0 {
                near_village = true;
                // Keep the view of the plaza open.
                in_the_way |= !place.layout.is_free(p, 1.0) || (y < -5.5 && chance(4) > 0.15);
            }
        }
        if in_the_way {
            continue;
        }
        let kind = if height > 14.0 || warmth < 0.36 || chance(5) < 0.1 {
            props::Tree::Pine
        } else if chance(6) < 0.05 {
            props::Tree::Blossom
        } else {
            props::Tree::Leafy
        };
        let mut scale = 0.95 + 0.6 * chance(7);
        if id.level == TREE_LEVEL {
            scale *= 1.7;
        }
        let place = standing(d * (RADIUS + height) - origin, d, chance(8) * 6.3, Vec3::splat(scale));
        let detail = if near_village { 2 } else { id.level.saturating_sub(4) };
        props::tree(trees, place, kind, detail, chance(9));
    }
}

/// Builds chunks on our own threads, so the game keeps moving on every platform.
#[derive(Resource)]
struct Builders {
    queue: Arc<(Mutex<Vec<ChunkId>>, Condvar)>,
    results: Mutex<Receiver<(ChunkId, ChunkMesh)>>,
}

impl Builders {
    fn start(map: Arc<Map>) -> Self {
        let queue: Arc<(Mutex<Vec<ChunkId>>, Condvar)> = Arc::default();
        let (send, results) = channel();
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).clamp(1, 3));
        for _ in 0..threads {
            let (queue, send, map): (_, Sender<_>, _) = (queue.clone(), send.clone(), map.clone());
            std::thread::spawn(move || {
                loop {
                    let id = {
                        let (jobs, wake) = &*queue;
                        let mut jobs = jobs.lock().unwrap();
                        loop {
                            match jobs.pop() {
                                Some(id) => break id,
                                None => jobs = wake.wait(jobs).unwrap(),
                            }
                        }
                    };
                    if send.send((id, build(&map, id))).is_err() {
                        return;
                    }
                }
            });
        }
        Self { queue, results: Mutex::new(results) }
    }
}

struct Loaded {
    entity: Entity,
    last_used: u32,
    triangles: usize,
}

#[derive(Resource, Default)]
pub struct Chunks {
    loaded: HashMap<ChunkId, Loaded>,
    building: HashMap<ChunkId, u32>,
    /// Loaded or on their way, but drawn before a village changed.
    stale: HashSet<ChunkId>,
    frame: u32,
    pub visible: usize,
    pub triangles: usize,
    /// Chunks still wanted for the current view.
    pub missing: usize,
}

#[derive(Resource)]
struct SurfaceMaterials {
    ground: Handle<StandardMaterial>,
    water: Handle<StandardMaterial>,
}

pub struct PlanetPlugin;

impl Plugin for PlanetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Chunks>()
            .add_systems(Startup, setup)
            .add_systems(Update, (age, receive, choose).chain().after(crate::camera::CameraSet));
    }
}

pub fn matte() -> StandardMaterial {
    StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.25, ..default() }
}

fn setup(
    mut commands: Commands,
    map: Res<WorldMap>,
    mut chunks: ResMut<Chunks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let surface = SurfaceMaterials {
        ground: materials.add(matte()),
        water: materials.add(StandardMaterial { perceptual_roughness: 0.3, reflectance: 0.5, ..default() }),
    };
    // The 20 faces are always loaded, so there is never a hole in the planet.
    for face in 0..20 {
        let id = ChunkId::root(face);
        let loaded = spawn(&mut commands, &mut meshes, &surface, id, build(&map.0, id));
        chunks.loaded.insert(id, loaded);
    }
    commands.insert_resource(Builders::start(map.0.clone()));
    commands.insert_resource(surface);
}

fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &SurfaceMaterials, id: ChunkId, mesh: ChunkMesh) -> Loaded {
    let triangles = mesh.ground.triangles() + mesh.water.triangles() + mesh.trees.triangles();
    let entity = commands
        .spawn((Transform::from_translation(mesh.origin), Visibility::Hidden))
        .with_children(|parent| {
            for (shape, material, shadow) in [
                (mesh.ground, &materials.ground, false),
                (mesh.water, &materials.water, false),
                (mesh.trees, &materials.ground, id.level >= 5),
            ] {
                if shape.is_empty() {
                    continue;
                }
                let mut part = parent.spawn((Mesh3d(meshes.add(shape.into_mesh())), MeshMaterial3d(material.clone())));
                if !shadow {
                    part.insert(NotShadowCaster);
                }
            }
        })
        .id();
    Loaded { entity, last_used: 0, triangles }
}

/// Marks the ground around a changed village, to be drawn again.
fn age(mut chunks: ResMut<Chunks>, mut rebuilt: MessageReader<Rebuilt>) {
    let chunks = &mut *chunks;
    for change in rebuilt.read() {
        let near = |id: &&ChunkId| id.level > 1 && id.center().distance(change.center / RADIUS) * RADIUS < id.edge() * 0.6 + 50.0;
        chunks.stale.extend(chunks.loaded.keys().chain(chunks.building.keys()).filter(near).copied());
    }
}

fn receive(
    mut commands: Commands,
    map: Res<WorldMap>,
    builders: Res<Builders>,
    materials: Res<SurfaceMaterials>,
    mut chunks: ResMut<Chunks>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let results = builders.results.lock().unwrap();
    for (id, mesh) in results.try_iter().take(UPLOADS_PER_FRAME) {
        chunks.building.remove(&id);
        let stale = chunks.stale.contains(&id);
        if stale && !Arc::ptr_eq(&mesh.places, &map.0.places()) {
            // The village changed again while this was being drawn.
            continue;
        }
        if stale || !chunks.loaded.contains_key(&id) {
            chunks.stale.remove(&id);
            if let Some(old) = chunks.loaded.remove(&id) {
                commands.entity(old.entity).despawn();
            }
            let mut loaded = spawn(&mut commands, &mut meshes, &materials, id, mesh);
            loaded.last_used = chunks.frame;
            chunks.loaded.insert(id, loaded);
        }
    }
}

/// Picks which chunks to show and which to build next.
fn choose(mut commands: Commands, rig: Res<Rig>, builders: Res<Builders>, mut chunks: ResMut<Chunks>, mut shown: Local<Vec<Entity>>) {
    let chunks = &mut *chunks;
    chunks.frame += 1;
    let eye = rig.eye();
    // How far around the planet a mountain top can still show.
    let horizon = (RADIUS / eye.length()).clamp(-1.0, 1.0).acos() + (RADIUS / (RADIUS + MAX_HEIGHT)).acos();
    let mut wanted: Vec<(f32, ChunkId)> = Vec::new();
    let mut show: Vec<ChunkId> = Vec::new();
    let mut open: Vec<ChunkId> = (0..20).map(ChunkId::root).collect();
    while let Some(id) = open.pop() {
        let center = id.center();
        let reach = id.edge() * 0.6;
        chunks.loaded.get_mut(&id).expect("only loaded chunks are opened").last_used = chunks.frame;
        if center.angle_between(eye) > horizon + reach / RADIUS {
            continue;
        }
        let distance = (eye.distance(center * RADIUS) - reach).max(0.0);
        let split = if id.level < 2 { SPLIT_DISTANCE_COARSE } else { SPLIT_DISTANCE };
        if id.level < MAX_LEVEL && distance < id.edge() * split {
            let children = id.children();
            let missing = children.iter().filter(|c| !chunks.loaded.contains_key(*c));
            let before = wanted.len();
            wanted.extend(missing.map(|&c| (distance, c)));
            if wanted.len() == before {
                open.extend(children);
                continue;
            }
            // Keep finished sisters while the rest are being built.
            for c in children {
                if let Some(loaded) = chunks.loaded.get_mut(&c) {
                    loaded.last_used = chunks.frame;
                }
            }
        }
        show.push(id);
    }

    let now: Vec<Entity> = show.iter().map(|id| chunks.loaded[id].entity).collect();
    for &old in shown.iter().filter(|e| !now.contains(e)) {
        commands.entity(old).try_insert(Visibility::Hidden);
    }
    for &new in now.iter().filter(|e| !shown.contains(e)) {
        commands.entity(new).insert(Visibility::Inherited);
    }
    *shown = now;
    chunks.visible = show.len();
    chunks.triangles = show.iter().map(|id| chunks.loaded[id].triangles).sum();
    // Old ground stays in view until the new one is ready.
    wanted.extend(show.iter().filter(|id| chunks.stale.contains(*id)).map(|&id| (0.0, id)));
    chunks.missing = wanted.len();

    // Replace the whole queue, nearest last, so stale requests are dropped.
    wanted.sort_by(|a, b| b.0.total_cmp(&a.0));
    {
        let (jobs, wake) = &*builders.queue;
        let mut jobs = jobs.lock().unwrap();
        for id in jobs.drain(..) {
            chunks.building.remove(&id);
        }
        for (_, id) in wanted {
            if !chunks.building.contains_key(&id) {
                chunks.building.insert(id, chunks.frame);
                jobs.push(id);
            }
        }
        wake.notify_all();
    }

    if chunks.loaded.len() > KEPT_CHUNKS {
        let mut old: Vec<(u32, ChunkId)> = chunks
            .loaded
            .iter()
            .filter(|(id, l)| id.level > 0 && l.last_used + 30 < chunks.frame)
            .map(|(id, l)| (l.last_used, *id))
            .collect();
        old.sort_by_key(|(used, id)| (*used, u8::MAX - id.level));
        for (_, id) in old.into_iter().take(chunks.loaded.len() - KEPT_CHUNKS) {
            chunks.stale.remove(&id);
            if let Some(loaded) = chunks.loaded.remove(&id) {
                commands.entity(loaded.entity).despawn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarsest_chunks_use_the_simulation_tiles() {
        let grid = sim::TileGrid::new();
        for face in [0u8, 7, 19] {
            let id = ChunkId::root(face);
            for (i, j) in [(0, 0), (3, 9), (32, 0), (10, 22)] {
                let d = direction(face, id.unit(i, j));
                let tile = grid.nearest(d, 0);
                assert!(grid.directions[tile as usize].distance(d) < 1e-5);
            }
        }
    }

    #[test]
    fn children_cover_their_parent_exactly() {
        let area = |id: ChunkId| {
            let [a, b, c] = id.corners;
            (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
        };
        let mut id = ChunkId::root(4);
        for level in 0..MAX_LEVEL {
            let children = id.children();
            assert!(children.iter().all(|&c| area(c) > 0), "winding is kept");
            assert_eq!(children.iter().map(|&c| area(c)).sum::<i32>(), area(id));
            id = children[usize::from(level) % 4];
        }
        let [a, b, _] = id.corners;
        assert_eq!((a[0] - b[0]).abs().max((a[1] - b[1]).abs()), SEGMENTS);
    }

    #[test]
    fn a_village_chunk_is_not_too_heavy() {
        let map = crate::WorldMap::new(0);
        let up = map.0.terrain.site.up;
        let mut id = (0..20).map(ChunkId::root).max_by(|a, b| a.center().dot(up).total_cmp(&b.center().dot(up))).unwrap();
        while id.level < MAX_LEVEL {
            id = id.children().into_iter().max_by(|a, b| a.center().dot(up).total_cmp(&b.center().dot(up))).unwrap();
            let mesh = build(&map.0, id);
            let total = mesh.ground.triangles() + mesh.water.triangles() + mesh.trees.triangles();
            assert!(total < 20_000, "level {}: {total}", id.level);
        }
    }

    #[test]
    fn a_long_journey_does_not_fill_the_memory() {
        let mut player = crate::tests::Player::new();
        let mut seen = std::collections::HashSet::new();
        for k in 0..4 {
            let place = sim::Site::new(Vec3::new((k as f32 * 1.5).cos(), 0.3, (k as f32 * 1.5).sin()).normalize());
            player.rig().view = crate::camera::View::village(&place);
            player.settle();
            seen.extend(player.get::<Chunks>().loaded.keys().copied());
        }
        // Chunks can be dropped once they have been out of view for 30 frames.
        player.wait(1.5);
        let chunks = player.get::<Chunks>();
        // One view can need more than the limit. Those chunks must stay, or the ground would have holes.
        let in_view = chunks.loaded.values().filter(|l| l.last_used + 30 >= chunks.frame).count();
        assert!(seen.len() > KEPT_CHUNKS.max(in_view) + 100, "the journey was too short to test anything: {}", seen.len());
        assert!(chunks.loaded.len() <= KEPT_CHUNKS.max(in_view), "{} chunks kept, {in_view} in view", chunks.loaded.len());
        assert!((0..20).all(|face| chunks.loaded.contains_key(&ChunkId::root(face))), "the planet never has holes");
    }
}
