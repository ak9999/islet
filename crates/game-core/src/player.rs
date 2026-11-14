//! The player: 8-direction movement, 4-direction facing, wall sliding and
//! corner nudging.
//!
//! Tuning knobs are the `pub const`s at the top of this file.

use crate::fx::Fx;
use crate::input::{Buttons, Input};
use crate::items::Item;
use crate::world::Collide;
use game_data::sprites::{ANIMS, anim};

/// Walking speed in pixels per tick (1/60 s). 1.25 px/tick = 75 px/s,
/// about 4.7 tiles per second.
pub const WALK_SPEED: Fx = Fx::from_raw(320);
/// Per-axis speed when walking diagonally: WALK_SPEED × ~0.707 (181/256),
/// so diagonal movement isn't faster than straight movement.
pub const DIAGONAL_SPEED: Fx = Fx::from_raw((320 * 181) >> 8);
/// How far (px) the player may overlap a corner and still be nudged around
/// it when pushing straight into it. Half the hitbox width feels forgiving
/// without letting you clip through walls.
pub const NUDGE_MAX: i32 = 6;
/// Idle animation per facing (indexed by `Dir as usize`).
const IDLE_ANIMS: [u16; 4] =
    [anim::PLAYER_IDLE_DOWN, anim::PLAYER_IDLE_UP, anim::PLAYER_IDLE_LEFT, anim::PLAYER_IDLE_RIGHT];
/// Attack/guard pose per facing (indexed by `Dir as usize`).
const ATTACK_ANIMS: [u16; 4] = [
    anim::PLAYER_ATTACK_DOWN,
    anim::PLAYER_ATTACK_UP,
    anim::PLAYER_ATTACK_LEFT,
    anim::PLAYER_ATTACK_RIGHT,
];
/// Length of a sword swing in ticks.
pub const SWING_TICKS: u8 = 14;
/// The first ticks of a swing show the sword at the side, then in front.
pub const SWING_SIDE_TICKS: u8 = 5;
/// Invincibility after being hurt.
pub const HURT_TICKS: u8 = 48;
/// Knockback after being hurt.
pub const KNOCKBACK_TICKS: u8 = 10;
const KNOCKBACK_SPEED: Fx = Fx::from_raw(512); // 2 px/tick

/// Where the sword is drawn and what it hits during one phase of a swing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SwordPose {
    /// Sprite position relative to the player's sprite.
    pub dx: i32,
    /// Sprite position relative to the player's sprite.
    pub dy: i32,
    /// Sword sheet frame: 0 up, 1 right, 2 down, 3 left.
    pub frame: u8,
    /// Hitbox relative to the player's sprite: (x, y, w, h). Generous, as
    /// in Link's Awakening.
    pub hitbox: (i32, i32, i32, i32),
}

/// `[side phase, front phase]` per facing (indexed by `Dir as usize`). The
/// sword sweeps 90° from the player's side to the front.
const SWORD_POSES: [[SwordPose; 2]; 4] = [
    // down: from the left side to pointing down
    [
        SwordPose { dx: -12, dy: 4, frame: 3, hitbox: (-10, 4, 16, 12) },
        SwordPose { dx: 1, dy: 12, frame: 2, hitbox: (1, 12, 14, 18) },
    ],
    // up: from the right side to pointing up
    [
        SwordPose { dx: 12, dy: -2, frame: 1, hitbox: (10, -4, 16, 12) },
        SwordPose { dx: -1, dy: -13, frame: 0, hitbox: (1, -16, 14, 18) },
    ],
    // left: from above to pointing left
    [
        SwordPose { dx: -4, dy: -12, frame: 0, hitbox: (0, -12, 14, 16) },
        SwordPose { dx: -12, dy: 3, frame: 3, hitbox: (-14, 2, 18, 12) },
    ],
    // right: from above to pointing right
    [
        SwordPose { dx: 4, dy: -12, frame: 0, hitbox: (2, -12, 14, 16) },
        SwordPose { dx: 12, dy: 3, frame: 1, hitbox: (12, 2, 18, 12) },
    ],
];

/// The part of the player that enemies can hit (relative to the sprite).
pub const HURTBOX: HitBox = HitBox { x: 3, y: 3, w: 10, h: 12 };

/// Walk animation per facing (indexed by `Dir as usize`).
const WALK_ANIMS: [u16; 4] =
    [anim::PLAYER_WALK_DOWN, anim::PLAYER_WALK_UP, anim::PLAYER_WALK_LEFT, anim::PLAYER_WALK_RIGHT];

/// The collision box relative to the 16×16 sprite's top-left corner. It
/// covers the lower part of the body (the "feet"), so the head can overlap
/// walls above it, giving the classic top-down depth look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HitBox {
    /// Left offset.
    pub x: i32,
    /// Top offset.
    pub y: i32,
    /// Width.
    pub w: i32,
    /// Height.
    pub h: i32,
}

/// The player's hitbox.
pub const HITBOX: HitBox = HitBox { x: 2, y: 6, w: 12, h: 10 };

/// Facing direction. The discriminants index `IDLE_ANIMS`/`WALK_ANIMS`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[repr(u8)]
pub enum Dir {
    /// Towards the bottom of the screen.
    #[default]
    Down = 0,
    /// Towards the top.
    Up = 1,
    /// Left.
    Left = 2,
    /// Right.
    Right = 3,
}

impl Dir {
    /// From the map format's number (0 down, 1 up, 2 left, 3 right).
    pub const fn from_u8(v: u8) -> Dir {
        match v {
            1 => Dir::Up,
            2 => Dir::Left,
            3 => Dir::Right,
            _ => Dir::Down,
        }
    }

    /// The opposite direction.
    pub const fn opposite(self) -> Dir {
        match self {
            Dir::Down => Dir::Up,
            Dir::Up => Dir::Down,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }

    /// Direction from point `a` towards point `b`, along the larger axis.
    pub fn towards(a: (i32, i32), b: (i32, i32)) -> Dir {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        if dx.abs() > dy.abs() {
            if dx > 0 { Dir::Right } else { Dir::Left }
        } else if dy > 0 {
            Dir::Down
        } else {
            Dir::Up
        }
    }

    /// Unit vector (x, y), y grows downwards.
    pub const fn vector(self) -> (i32, i32) {
        match self {
            Dir::Down => (0, 1),
            Dir::Up => (0, -1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
}

/// Player state.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Player {
    /// Sprite top-left x, in playfield pixels.
    pub x: Fx,
    /// Sprite top-left y, in playfield pixels.
    pub y: Fx,
    /// Which way the player looks.
    pub facing: Dir,
    anim: AnimState,
    /// Ticks into the current sword swing (0 = not swinging).
    pub swing: u8,
    /// Holding the shield up (B).
    pub shield: bool,
    /// Invincibility ticks left after being hurt.
    pub iframes: u8,
    /// Knockback ticks left.
    pub kb: u8,
    /// Knockback direction.
    pub kb_dir: Dir,
}

/// Which animation is playing and how far along it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct AnimState {
    /// Animation id (`game_data::sprites::anim::*`).
    pub id: u16,
    /// Index into the animation's frame list.
    pub step: u8,
    /// Ticks spent on the current step.
    pub ticks: u8,
}

impl AnimState {
    /// Start animation `id` from its first frame.
    pub const fn new(id: u16) -> AnimState {
        AnimState { id, step: 0, ticks: 0 }
    }

    /// Advance one tick, looping at the end. Counting instead of dividing
    /// (no hardware divide on the GBA).
    pub(crate) fn advance(&mut self) {
        let Some(a) = ANIMS.get(usize::from(self.id)) else { return };
        self.ticks = self.ticks.saturating_add(1);
        if self.ticks >= a.ticks {
            self.ticks = 0;
            self.step = self.step.saturating_add(1);
            if usize::from(self.step) >= a.frames.len() {
                self.step = 0;
            }
        }
    }

    /// The sheet frame to show now.
    pub fn frame(&self) -> u8 {
        ANIMS
            .get(usize::from(self.id))
            .and_then(|a| a.frames.get(usize::from(self.step)))
            .copied()
            .unwrap_or(0)
    }
}

impl Player {
    /// A player standing at whole-pixel position (x, y).
    pub const fn new(x: i32, y: i32) -> Player {
        Player {
            x: Fx::from_int(x),
            y: Fx::from_int(y),
            facing: Dir::Down,
            anim: AnimState::new(IDLE_ANIMS[0]),
            swing: 0,
            shield: false,
            iframes: 0,
            kb: 0,
            kb_dir: Dir::Down,
        }
    }

    /// A player standing at (x, y) and facing `facing`.
    pub fn new_facing(x: i32, y: i32, facing: Dir) -> Player {
        let mut p = Player::new(x, y);
        p.facing = facing;
        p.anim = AnimState::new(IDLE_ANIMS[facing as usize]);
        p
    }

    /// Teleport (used by room transitions).
    pub fn teleport(&mut self, x: Fx, y: Fx) {
        self.x = x;
        self.y = y;
    }

    /// Move along `dir` at `speed`, stopping at walls (the grapple pull).
    pub fn push<C: Collide>(&mut self, room: &C, dir: Dir, speed: Fx) {
        let (vx, vy) = dir.vector();
        if vx != 0 {
            self.move_axis(room, Axis::X, vx, speed);
        }
        if vy != 0 {
            self.move_axis(room, Axis::Y, vy, speed);
        }
    }

    /// Keep the walk animation running without moving (room transitions).
    pub fn animate_walk(&mut self) {
        self.play_walk();
    }

    /// Current animation state (for drawing and state hashing).
    pub const fn anim(&self) -> AnimState {
        self.anim
    }

    /// Hitbox in playfield pixels: (x, y, w, h).
    pub const fn hitbox(&self) -> (i32, i32, i32, i32) {
        (self.x.floor() + HITBOX.x, self.y.floor() + HITBOX.y, HITBOX.w, HITBOX.h)
    }

    /// The sword's pose this tick, if swinging.
    pub fn sword(&self) -> Option<SwordPose> {
        if self.swing == 0 {
            return None;
        }
        let phase = usize::from(self.swing > SWING_SIDE_TICKS);
        Some(SWORD_POSES[self.facing as usize][phase])
    }

    /// Hurtbox in room pixels: (x, y, w, h).
    pub fn hurtbox(&self) -> (i32, i32, i32, i32) {
        (self.x.floor() + HURTBOX.x, self.y.floor() + HURTBOX.y, HURTBOX.w, HURTBOX.h)
    }

    /// Centre of the hurtbox.
    pub fn centre(&self) -> (i32, i32) {
        let (x, y, w, h) = self.hurtbox();
        (x + (w >> 1), y + (h >> 1))
    }

    /// Would the shield stop something coming from point `from`?
    pub fn blocks(&self, from: (i32, i32)) -> bool {
        self.shield && self.swing == 0 && Dir::towards(self.centre(), from) == self.facing
    }

    /// Get hurt by something at `from`. Returns false while invincible.
    pub fn hurt(&mut self, from: (i32, i32)) -> bool {
        if self.iframes > 0 {
            return false;
        }
        self.iframes = HURT_TICKS;
        self.kb = KNOCKBACK_TICKS;
        self.kb_dir = Dir::towards(from, self.centre());
        self.swing = 0;
        true
    }

    /// Blinking while invincible: draw only on some ticks.
    pub fn visible(&self) -> bool {
        self.iframes & 4 == 0
    }

    /// Advance one tick. `a` and `b` are the items on those buttons.
    pub fn update<C: Collide>(&mut self, input: &Input, room: &C, a: Item, b: Item) {
        self.iframes = self.iframes.saturating_sub(1);
        if self.kb > 0 {
            self.kb -= 1;
            let (vx, vy) = self.kb_dir.vector();
            if vx != 0 {
                self.move_axis(room, Axis::X, vx, KNOCKBACK_SPEED);
            }
            if vy != 0 {
                self.move_axis(room, Axis::Y, vy, KNOCKBACK_SPEED);
            }
            return;
        }
        if self.swing > 0 {
            self.swing += 1;
            if self.swing <= SWING_TICKS {
                return; // can't move mid-swing
            }
            self.swing = 0;
        }
        // Which button (if any) holds an item.
        let button = |item: Item| match () {
            () if a == item => Buttons::A,
            () if b == item => Buttons::B,
            () => Buttons::NONE,
        };
        let sword = button(Item::Sword);
        if !sword.is_empty() && input.pressed.contains(sword) {
            self.swing = 1;
            self.shield = false;
            self.anim = AnimState::new(ATTACK_ANIMS[self.facing as usize]);
            return;
        }
        // Holding the shield keeps the facing fixed (strafing).
        let shield = button(Item::Shield);
        self.shield = !shield.is_empty() && input.held.contains(shield);
        if !self.shield {
            self.update_facing(input);
        }

        let (dx, dy) = input.held.dpad();
        if dx == 0 && dy == 0 {
            let anims = if self.shield { ATTACK_ANIMS } else { IDLE_ANIMS };
            self.anim = AnimState::new(anims[self.facing as usize]);
            return;
        }
        let speed = if dx != 0 && dy != 0 { DIAGONAL_SPEED } else { WALK_SPEED };

        // Move one axis at a time. If the X move is blocked, the Y move still
        // happens: that's what makes the player slide along walls.
        let blocked_x = dx != 0 && self.move_axis(room, Axis::X, dx, speed);
        let blocked_y = dy != 0 && self.move_axis(room, Axis::Y, dy, speed);

        // Pushing straight into a corner: slip around it if close enough.
        if blocked_x && dy == 0 {
            self.nudge(room, Axis::X, dx);
        } else if blocked_y && dx == 0 {
            self.nudge(room, Axis::Y, dy);
        }

        // Animate while trying to walk, even against a wall (like pushing).
        if self.shield {
            self.anim = AnimState::new(ATTACK_ANIMS[self.facing as usize]);
        } else {
            self.play_walk();
        }
    }

    /// Keep the walk cycle going. Turning keeps the step phase so the feet
    /// don't reset; starting from standing begins on step 1 (a foot already
    /// forward), which makes movement start feeling immediate.
    fn play_walk(&mut self) {
        let want = WALK_ANIMS[self.facing as usize];
        if !WALK_ANIMS.contains(&self.anim.id) {
            self.anim = AnimState { id: want, step: 1, ticks: 0 };
            return;
        }
        self.anim.id = want;
        self.anim.advance();
    }

    /// Facing rules: keep the current facing while its direction is still
    /// held (so walking diagonally doesn't flip-flop); otherwise face a newly
    /// pressed direction; otherwise any held one.
    fn update_facing(&mut self, input: &Input) {
        const ORDER: [(Buttons, Dir); 4] = [
            (Buttons::UP, Dir::Up),
            (Buttons::DOWN, Dir::Down),
            (Buttons::LEFT, Dir::Left),
            (Buttons::RIGHT, Dir::Right),
        ];
        let held_now = |d: Dir| ORDER.iter().any(|&(b, od)| od == d && input.held.contains(b));
        if held_now(self.facing) {
            return;
        }
        let pick = |set: Buttons| ORDER.iter().find(|(b, _)| set.contains(*b)).map(|&(_, d)| d);
        if let Some(d) = pick(input.pressed).or_else(|| pick(input.held)) {
            self.facing = d;
        }
    }

    fn hits_at<C: Collide>(&self, room: &C, px: i32, py: i32) -> bool {
        room.rect_hits_solid(px + HITBOX.x, py + HITBOX.y, HITBOX.w, HITBOX.h)
    }

    fn pos(&self, axis: Axis) -> Fx {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
        }
    }

    fn set_pos(&mut self, axis: Axis, v: Fx) {
        match axis {
            Axis::X => self.x = v,
            Axis::Y => self.y = v,
        }
    }

    /// Would the hitbox collide if the `axis` coordinate were pixel `p`?
    fn hits_axis<C: Collide>(&self, room: &C, axis: Axis, p: i32) -> bool {
        match axis {
            Axis::X => self.hits_at(room, p, self.y.floor()),
            Axis::Y => self.hits_at(room, self.x.floor(), p),
        }
    }

    /// Move along one axis by `speed` in direction `sign` (±1), stepping one
    /// whole pixel at a time so we can never tunnel through a wall. Returns
    /// true if a wall stopped the movement.
    fn move_axis<C: Collide>(&mut self, room: &C, axis: Axis, sign: i32, speed: Fx) -> bool {
        let start = self.pos(axis);
        let target = if sign > 0 { start + speed } else { start - speed };
        let mut p = start.floor();
        let end = target.floor();

        if p == end {
            // Only the sub-pixel part changed. Still report "blocked" if a
            // wall is right next to us, and don't creep fractions into it.
            if self.hits_axis(room, axis, p + sign) {
                self.set_pos(axis, Fx::from_int(p));
                return true;
            }
            self.set_pos(axis, target);
            return false;
        }
        while p != end {
            if self.hits_axis(room, axis, p + sign) {
                self.set_pos(axis, Fx::from_int(p));
                return true;
            }
            p += sign;
        }
        self.set_pos(axis, target);
        false
    }

    /// The player pushes along `axis` (direction `sign`) and is blocked. If
    /// shifting sideways by up to `NUDGE_MAX` px would let them through, slide
    /// sideways towards that opening. The closer opening wins; on a tie the
    /// negative side (left/up) wins, so behaviour is deterministic.
    fn nudge<C: Collide>(&mut self, room: &C, axis: Axis, sign: i32) {
        let side = match axis {
            Axis::X => Axis::Y,
            Axis::Y => Axis::X,
        };
        let (px, py) = (self.x.floor(), self.y.floor());
        // Hitbox test with an offset `along` the push axis and `across` it.
        let free = |along: i32, across: i32| match axis {
            Axis::X => !self.hits_at(room, px + along, py + across),
            Axis::Y => !self.hits_at(room, px + across, py + along),
        };
        for off in 1..=NUDGE_MAX {
            for dir in [-1, 1] {
                let across = off * dir;
                // The sideways path must be clear and the way forward open.
                let path_clear = (1..=off).all(|k| free(0, k * dir));
                if path_clear && free(sign, across) {
                    self.move_axis(room, side, dir, WALK_SPEED);
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Buttons;
    use crate::world::test_room;

    fn run(p: &mut Player, b: Buttons, ticks: u32) {
        let mut input = Input::default();
        for _ in 0..ticks {
            input.update(b);
            p.update(&input, &test_room(), Item::Sword, Item::Shield);
        }
    }

    #[test]
    fn walks_at_walk_speed() {
        let mut p = Player::new(112, 64);
        run(&mut p, Buttons::RIGHT, 4);
        assert_eq!(p.x.raw(), 112 * 256 + 4 * WALK_SPEED.raw());
        assert_eq!(p.facing, Dir::Right);
    }

    #[test]
    fn diagonal_is_not_faster() {
        let d = DIAGONAL_SPEED.raw();
        let s = WALK_SPEED.raw();
        // d*sqrt(2) should be within 1% of s.
        let len_sq = 2 * d * d;
        assert!((len_sq - s * s).abs() * 100 < s * s, "d={d} s={s}");
    }

    #[test]
    fn stops_at_wall_exactly() {
        // Walk left into the outer wall (x 0..16). Hitbox left edge = x + 2,
        // so the closest the sprite can get is x = 14.
        let mut p = Player::new(112, 64);
        run(&mut p, Buttons::LEFT, 200);
        assert_eq!(p.x, Fx::from_int(14));
    }

    #[test]
    fn slides_along_wall_when_moving_diagonally() {
        // Against the top wall, holding UP+RIGHT still moves right.
        let mut p = Player::new(80, 20);
        run(&mut p, Buttons::UP, 30);
        let y = p.y;
        let x = p.x;
        run(&mut p, Buttons::UP | Buttons::RIGHT, 30);
        assert_eq!(p.y, y, "pressed into the wall, y must not change");
        assert!(p.x > x + Fx::from_int(20), "should slide right, x={:?}", p.x);
    }

    #[test]
    fn corner_nudge_through_one_tile_gap() {
        // Gap at tile (9,5) = x 144..160. Aligned sprite x range: 142..=146.
        // Start 3 px too far left (overlapping the rock at (8,5)).
        let mut p = Player::new(139, 60);
        run(&mut p, Buttons::DOWN, 60);
        assert!(p.y.floor() > 96, "should pass through the gap, y={:?}", p.y);
        assert!((142..=146).contains(&p.x.floor()), "x={:?}", p.x);
        assert_eq!(p.facing, Dir::Down, "nudging doesn't change facing");
    }

    #[test]
    fn no_nudge_when_too_far_off() {
        // 8 px off: hitbox overlaps the rock by more than NUDGE_MAX. Stuck.
        let mut p = Player::new(134, 60);
        run(&mut p, Buttons::DOWN, 60);
        assert_eq!(p.x.floor(), 134);
        assert!(p.y.floor() < 80);
    }

    #[test]
    fn facing_keeps_held_direction_when_adding_diagonal() {
        let mut p = Player::new(112, 64);
        let mut input = Input::default();
        input.update(Buttons::RIGHT);
        p.update(&input, &test_room(), Item::Sword, Item::Shield);
        input.update(Buttons::RIGHT | Buttons::UP);
        p.update(&input, &test_room(), Item::Sword, Item::Shield);
        assert_eq!(p.facing, Dir::Right);
        input.update(Buttons::UP);
        p.update(&input, &test_room(), Item::Sword, Item::Shield);
        assert_eq!(p.facing, Dir::Up);
    }

    #[test]
    fn walk_animation_cycles_and_idles() {
        let mut p = Player::new(112, 64);
        assert_eq!(p.anim().id, anim::PLAYER_IDLE_DOWN);
        let walk = &ANIMS[usize::from(anim::PLAYER_WALK_RIGHT)];
        let mut seen = [false; 256];
        let mut input = Input::default();
        for _ in 0..(walk.ticks as usize * walk.frames.len() * 2) {
            input.update(Buttons::RIGHT);
            p.update(&input, &test_room(), Item::Sword, Item::Shield);
            assert_eq!(p.anim().id, anim::PLAYER_WALK_RIGHT);
            seen[usize::from(p.anim().frame())] = true;
        }
        assert!(walk.frames.iter().all(|&f| seen[usize::from(f)]), "every walk frame shown");
        input.update(Buttons::NONE);
        p.update(&input, &test_room(), Item::Sword, Item::Shield);
        assert_eq!(p.anim().id, anim::PLAYER_IDLE_RIGHT);
    }

    #[test]
    fn turning_keeps_walk_phase() {
        let mut p = Player::new(112, 64);
        run(&mut p, Buttons::RIGHT, 12);
        let step = p.anim().step;
        let mut input = Input::default();
        input.update(Buttons::RIGHT);
        input.update(Buttons::UP);
        p.update(&input, &test_room(), Item::Sword, Item::Shield);
        assert_eq!(p.anim().id, anim::PLAYER_WALK_UP);
        assert!(p.anim().step == step || p.anim().step == (step + 1) % 4);
    }
}
