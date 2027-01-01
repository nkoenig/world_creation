//! One camera from space to a doorstep, driven by one or two fingers (TDD-03 section 2).

use crate::{
    WorldMap,
    quality::{MainCamera, ScreenSize},
};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
};
use sim::{RADIUS, noise::smoothstep, terrain::Site};
use std::f32::consts::PI;

pub const CLOSEST: f32 = 9.0;
pub const FARTHEST: f32 = 3000.0;
pub const FIELD_OF_VIEW: f32 = 0.75;
const VILLAGE_BELOW: f32 = 60.0;
const REGION_BELOW: f32 = 500.0;
/// The level changes this far past the border, so it does not flicker.
const BORDER_SLACK: f32 = 1.15;
const TAP_SECONDS: f32 = 0.3;
const TAP_MOVE: f32 = 12.0;
const FLIGHT_SECONDS: f32 = 1.5;

#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct CameraSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Level {
    #[default]
    Planet,
    Region,
    Village,
}

/// A finger or mouse click that did not drag.
#[derive(Message, Clone, Copy)]
pub struct Tap {
    pub position: Vec2,
}

/// Screen areas where a touch belongs to a button and must not move the world.
#[derive(Resource, Default)]
pub struct ButtonAreas(pub Vec<Rect>);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    /// Point on the unit sphere at the middle of the screen.
    pub focus: Vec3,
    /// Direction along the ground that points up the screen.
    pub forward: Vec3,
    pub distance: f32,
}

impl View {
    pub fn space(site: &Site) -> Self {
        let focus = (site.up + site.east * 0.38 + Vec3::Y * 0.12).normalize();
        Self { focus, forward: Site::new(focus).north, distance: 2650.0 }
    }

    pub fn region(site: &Site) -> Self {
        Self { focus: site.direction(5.0, 0.0), forward: site.north, distance: 240.0 }
    }

    pub fn village(site: &Site) -> Self {
        Self { focus: site.direction(-0.5, 0.0), forward: site.north, distance: 25.0 }
    }

    fn turn(&mut self, rotation: Quat) {
        self.focus = (rotation * self.focus).normalize();
        self.forward = (rotation * self.forward).reject_from_normalized(self.focus).normalize();
    }

    /// Moves along the ground by a distance in world units.
    fn slide(&mut self, by: Vec3) {
        if let Some(axis) = self.focus.cross(by).try_normalize() {
            self.turn(Quat::from_axis_angle(axis, by.length() / RADIUS));
        }
    }

    /// 0 looks straight down. Close to the ground the camera leans back to show the horizon.
    fn tilt(&self) -> f32 {
        let near = 1.0 - smoothstep(30f32.ln(), 700f32.ln(), self.distance.ln());
        near * 68f32.to_radians()
    }

    fn between(from: &View, to: &View, t: f32) -> View {
        let arc = Quat::from_rotation_arc(from.focus, to.focus);
        let mut view = *from;
        view.turn(Quat::IDENTITY.slerp(arc, t));
        let mut end = *from;
        end.turn(arc);
        let twist = end.forward.angle_between(to.forward) * end.forward.cross(to.forward).dot(to.focus).signum();
        view.turn(Quat::from_axis_angle(view.focus, twist * t));
        view.distance = from.distance.ln().lerp(to.distance.ln(), t).exp();
        view
    }
}

struct Flight {
    from: View,
    to: View,
    time: f32,
    seconds: f32,
}

#[derive(Resource)]
pub struct Rig {
    pub view: View,
    pub level: Level,
    flight: Option<Flight>,
    before_flight: Option<View>,
    /// World units per second, after a flick.
    glide: Vec3,
    ground: f32,
    eye: Transform,
}

impl Rig {
    pub fn new(view: View) -> Self {
        Self { view, level: Level::Planet, flight: None, before_flight: None, glide: Vec3::ZERO, ground: 0.0, eye: Transform::default() }
    }

    pub fn eye(&self) -> Vec3 {
        self.eye.translation
    }

    pub fn view_up(&self) -> Vec3 {
        *self.eye.up()
    }

    pub fn view_right(&self) -> Vec3 {
        *self.eye.right()
    }

    /// Where a point on the planet is on the screen, if the camera can see that side.
    pub fn project(&self, point: Vec3, screen: Vec2) -> Option<Vec2> {
        let eye = self.eye.translation;
        let near_side = point.normalize().dot(eye.normalize()) > (RADIUS - 5.0) / eye.length();
        let p = self.eye.rotation.inverse() * (point - eye);
        let scale = screen.y / 2.0 / (FIELD_OF_VIEW / 2.0).tan();
        (near_side && p.z < -0.1).then(|| screen / 2.0 + Vec2::new(p.x, -p.y) / -p.z * scale)
    }

    /// The direction from the planet's middle to the ground under a point on the screen.
    pub fn ground_at(&self, position: Vec2, screen: Vec2) -> Option<Vec3> {
        let scale = screen.y / 2.0 / (FIELD_OF_VIEW / 2.0).tan();
        let p = position - screen / 2.0;
        let ray = self.eye.rotation * Vec3::new(p.x, -p.y, -scale).normalize();
        let eye = self.eye.translation;
        let radius = RADIUS + self.ground;
        let b = eye.dot(ray);
        let inside = b * b - eye.length_squared() + radius * radius;
        (inside >= 0.0 && b < 0.0).then(|| (eye + ray * (-b - inside.sqrt())).normalize())
    }

    pub fn is_flying(&self) -> bool {
        self.flight.is_some()
    }

    pub fn fly(&mut self, to: View) {
        self.before_flight = Some(self.view);
        self.fly_in(to, FLIGHT_SECONDS);
    }

    pub fn fly_in(&mut self, to: View, seconds: f32) {
        self.glide = Vec3::ZERO;
        self.flight = Some(Flight { from: self.view, to, time: 0.0, seconds });
    }

    /// Returns to where the player was before the last flight (ZOM-4).
    pub fn go_back(&mut self) {
        if let Some(view) = self.before_flight.take() {
            self.fly_in(view, FLIGHT_SECONDS);
        }
    }

    fn update_eye(&mut self, map: &crate::Map) {
        let (up, tilt) = (self.view.focus, self.view.tilt());
        let target = up * (RADIUS + self.ground);
        let mut eye = target + (up * tilt.cos() - self.view.forward * tilt.sin()) * self.view.distance;
        // Never fly into a hillside.
        let lowest = RADIUS + map.terrain.height(eye.normalize()).max(0.0) + 2.0;
        if eye.length() < lowest {
            eye = eye.normalize() * lowest;
        }
        self.eye = Transform::from_translation(eye).looking_at(target, self.view.forward * tilt.cos() + up * tilt.sin());
    }

    fn update_level(&mut self) {
        let d = self.view.distance;
        self.level = match self.level {
            Level::Planet if d < REGION_BELOW / BORDER_SLACK => Level::Region,
            Level::Region if d > REGION_BELOW * BORDER_SLACK => Level::Planet,
            Level::Region if d < VILLAGE_BELOW / BORDER_SLACK => Level::Village,
            Level::Village if d > VILLAGE_BELOW * BORDER_SLACK => Level::Region,
            same => same,
        };
    }
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        let site = app.world().resource::<WorldMap>().0.terrain.site;
        app.insert_resource(Rig::new(View::space(&site)))
            .init_resource::<ButtonAreas>()
            .add_message::<Tap>()
            .add_systems(Update, (fingers, mouse, move_camera).chain().in_set(CameraSet));
    }
}

/// Moves the ground under the finger. Returns the movement in world units.
fn drag(rig: &mut Rig, pixels: Vec2, screen: Vec2) -> Vec3 {
    let view = &rig.view;
    let per_pixel = 2.0 * view.distance * (FIELD_OF_VIEW / 2.0).tan() / screen.y;
    let right = view.forward.cross(view.focus);
    let depth = (1.0 / view.tilt().cos()).min(2.2);
    let by = (view.forward * pixels.y * depth - right * pixels.x) * per_pixel;
    rig.view.slide(by);
    by
}

fn zoom(rig: &mut Rig, factor: f32) {
    rig.view.distance = (rig.view.distance * factor).clamp(CLOSEST, FARTHEST);
}

#[derive(Default)]
struct Gesture {
    /// Time the first finger has been down, and how far it moved.
    held: f32,
    moved: f32,
    fingers: usize,
    on_button: bool,
    last_tap: Option<(f32, Vec2)>,
}

fn fingers(
    touches: Res<Touches>,
    areas: Res<ButtonAreas>,
    time: Res<Time<Real>>,
    screen: Res<ScreenSize>,
    mut rig: ResMut<Rig>,
    mut taps: MessageWriter<Tap>,
    mut gesture: Local<Gesture>,
) {
    let down: Vec<_> = touches.iter().collect();
    let dt = time.delta_secs().max(0.001);
    if gesture.fingers == 0 && !down.is_empty() {
        gesture.held = 0.0;
        gesture.moved = 0.0;
        gesture.on_button = areas.0.iter().any(|r| r.contains(down[0].start_position()));
    }
    // Two fingers never count as a tap.
    if down.len() > 1 {
        gesture.moved = f32::MAX;
    }
    if let Some(finger) = touches.iter_just_released().next()
        && down.is_empty()
        && gesture.moved < TAP_MOVE
        && gesture.held < TAP_SECONDS
    {
        let position = finger.position();
        taps.write(Tap { position });
        let now = time.elapsed_secs();
        if !gesture.on_button {
            match gesture.last_tap.take() {
                Some((then, place)) if now - then < 0.35 && place.distance(position) < 40.0 => {
                    let view = rig.view;
                    let mut closer = view;
                    let mut probe = Rig::new(view);
                    drag(&mut probe, screen.0 / 2.0 - position, screen.0);
                    closer.focus = probe.view.focus;
                    closer.forward = probe.view.forward;
                    closer.distance = (view.distance * 0.35).max(CLOSEST);
                    rig.fly(closer);
                }
                _ => gesture.last_tap = Some((now, position)),
            }
        }
    }
    gesture.held += dt;
    // Fingers that arrive or leave would make the view jump, so skip that frame.
    let steady = gesture.fingers == down.len();
    gesture.fingers = down.len();
    if down.is_empty() || !steady || gesture.on_button {
        return;
    }
    if let [finger] = down[..] {
        gesture.moved += finger.delta().length();
        if gesture.moved > TAP_MOVE {
            rig.flight = None;
            let by = drag(&mut rig, finger.delta(), screen.0);
            let speed = by / dt;
            rig.glide = rig.glide.lerp(speed, 0.3);
        } else {
            rig.glide = Vec3::ZERO;
        }
    } else {
        let (a, b) = (down[0], down[1]);
        let (now, before) = (b.position() - a.position(), b.previous_position() - a.previous_position());
        if now.length() > 20.0 && before.length() > 20.0 {
            rig.flight = None;
            rig.glide = Vec3::ZERO;
            zoom(&mut rig, before.length() / now.length());
            let turn = Quat::from_axis_angle(rig.view.focus, before.angle_to(now));
            rig.view.turn(turn);
            drag(&mut rig, (a.delta() + b.delta()) / 2.0, screen.0);
        }
    }
}

/// For trying the game on a computer: drag, right-drag to turn, and scroll.
fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    windows: Query<&Window>,
    areas: Res<ButtonAreas>,
    screen: Res<ScreenSize>,
    mut rig: ResMut<Rig>,
    mut taps: MessageWriter<Tap>,
    mut travelled: Local<f32>,
) {
    let cursor = windows.iter().find_map(Window::cursor_position);
    if buttons.just_pressed(MouseButton::Left) {
        *travelled = if cursor.is_some_and(|c| areas.0.iter().any(|r| r.contains(c))) { f32::MIN } else { 0.0 };
    }
    if buttons.pressed(MouseButton::Left) && motion.delta != Vec2::ZERO {
        *travelled += motion.delta.length();
        if *travelled > 4.0 {
            rig.flight = None;
            drag(&mut rig, motion.delta, screen.0);
        }
    }
    if buttons.just_released(MouseButton::Left)
        && *travelled <= 4.0
        && let Some(position) = cursor
    {
        taps.write(Tap { position });
    }
    if buttons.pressed(MouseButton::Right) {
        let turn = Quat::from_axis_angle(rig.view.focus, motion.delta.x * 0.005);
        rig.view.turn(turn);
    }
    if scroll.delta.y != 0.0 {
        let lines = if scroll.unit == MouseScrollUnit::Line { scroll.delta.y } else { scroll.delta.y / 50.0 };
        rig.flight = None;
        zoom(&mut rig, 0.88f32.powf(lines));
    }
}

fn move_camera(
    time: Res<Time<Real>>,
    map: Res<WorldMap>,
    touches: Res<Touches>,
    mut rig: ResMut<Rig>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let dt = time.delta_secs().min(0.1);
    let rig = &mut *rig;
    let mut landed = false;
    if let Some(flight) = &mut rig.flight {
        flight.time += dt;
        let t = (flight.time / flight.seconds).min(1.0);
        rig.view = View::between(&flight.from, &flight.to, 0.5 - 0.5 * (t * PI).cos());
        landed = t >= 1.0;
    } else if touches.iter().next().is_none() && rig.glide.length() > rig.view.distance * 0.01 {
        let by = rig.glide.reject_from_normalized(rig.view.focus) * dt;
        rig.view.slide(by);
        rig.glide *= (-4.0 * dt).exp();
    }
    if landed {
        rig.flight = None;
    }
    // Follow the ground gently, so that hills do not shake the view.
    let ground = map.0.terrain.height(rig.view.focus).max(0.0);
    let follow = if rig.flight.is_some() || dt == 0.0 { 1.0 } else { 1.0 - (-6.0 * dt).exp() };
    rig.ground += (ground - rig.ground) * follow;
    rig.update_level();
    rig.update_eye(&map.0);
    for (mut transform, mut projection) in &mut cameras {
        *transform = rig.eye;
        if let Projection::Perspective(lens) = &mut *projection {
            lens.near = (rig.view.distance * 0.02).clamp(0.1, 20.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site() -> Site {
        Site::new(Vec3::new(0.2, 0.4, 0.9).normalize())
    }

    #[test]
    fn flights_end_where_they_should() {
        let (from, to) = (View::space(&site()), View::village(&site()));
        for (t, goal) in [(0.0, from), (1.0, to)] {
            let view = View::between(&from, &to, t);
            assert!(view.focus.distance(goal.focus) < 1e-3);
            assert!(view.forward.distance(goal.forward) < 1e-2, "{t}: {} {}", view.forward, goal.forward);
            assert!((view.distance / goal.distance - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn screen_and_ground_agree() {
        let map = crate::WorldMap::new(0).0;
        let mut rig = Rig::new(View::region(&map.terrain.site));
        rig.update_eye(&map);
        let screen = Vec2::new(960.0, 432.0);
        for place in [Vec2::new(480.0, 216.0), Vec2::new(200.0, 300.0), Vec2::new(800.0, 150.0)] {
            let ground = rig.ground_at(place, screen).unwrap();
            assert!(rig.project(ground * RADIUS, screen).unwrap().distance(place) < 0.5);
        }
        assert!(rig.project(-rig.view.focus * RADIUS, screen).is_none());
        rig.view.distance = 2650.0;
        rig.update_eye(&map);
        assert!(rig.ground_at(Vec2::ZERO, screen).is_none(), "the corner shows only space");
    }

    #[test]
    fn sliding_across_a_pole_keeps_a_good_view() {
        let mut view = View { focus: Vec3::new(0.02, 1.0, 0.0).normalize(), forward: Vec3::X, distance: 100.0 };
        view.turn(Quat::IDENTITY);
        for _ in 0..400 {
            view.slide(-view.forward * 5.0);
            assert!(view.focus.is_normalized() && view.forward.is_normalized());
            assert!(view.focus.dot(view.forward).abs() < 1e-4);
        }
    }

    #[test]
    fn levels_do_not_flicker_at_a_border() {
        let mut rig = Rig::new(View::space(&site()));
        let mut changes = 0;
        for k in 0..100 {
            rig.view.distance = if k % 2 == 0 { 495.0 } else { 505.0 };
            let before = rig.level;
            rig.update_level();
            changes += usize::from(before != rig.level);
        }
        assert_eq!(changes, 0);
        rig.view.distance = 30.0;
        rig.update_level();
        rig.update_level();
        assert_eq!(rig.level, Level::Village);
    }
}
