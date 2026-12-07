#![no_std]
#![forbid(unsafe_code)]

//! Byte-Y-Mice (`bym-core`): a deterministic, `no_std`, tick-driven maze-chase engine.
//!
//! The player is a mouse eating crumbs in a maze while cats and other creatures roam.
//! Power-ups grant temporary abilities. Some creatures turn friendly under explicit,
//! deterministic conditions (see [`CreatureKind`] and [`Game::is_friendly`]).
//!
//! # Determinism
//! Same level + same sequence of [`Action`]s => identical state and events. There is no
//! wall clock, no ambient randomness, and no I/O. A tiny seeded LCG exists for optional
//! schedule use but the built-in level and creature logic are fully deterministic without
//! relying on random draws.
//!
//! # Friendly rules (explicit)
//! - **Dog**: hostile chaser. **Friendly when the mouse has an active Shield**
//!   (`shield_ticks > 0`). While friendly a dog does not harm the mouse and does not
//!   chase (it holds position).
//! - **Owl**: hostile on contact. **Friendly when the mouse is "quiet"** — i.e. the
//!   mouse's last action was [`Action::Wait`]. While friendly an owl does not harm the
//!   mouse. (Moving/startling the owl makes it hostile again.)

extern crate alloc;

pub mod level;

use level::{LevelDef, DEMO_LEVEL};

pub const ROWS: usize = 15;
pub const COLS: usize = 19;
pub const MAX_CREATURES: usize = 12;
pub const MAX_EVENTS: usize = 16;
pub const MAX_FLOATING: usize = 8;

/// Tick duration unit is abstract; all timings are in ticks.
pub const BITE_BACK_TICKS: u16 = 40;
pub const SHIELD_TICKS: u16 = 50;
pub const SPEED_TICKS: u16 = 35;
pub const BOOTS_COOLDOWN: u8 = 10;
pub const BOOTS_CHARGES_ON_PICKUP: u8 = 2;
pub const CAT_SCARED_TICKS: u8 = 40;
pub const CAT_RESPAWN_TICKS: u8 = 20;
pub const START_LIVES: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub r: u8,
    pub c: u8,
}

impl Pos {
    pub const fn new(r: u8, c: u8) -> Self {
        Self { r, c }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Dir {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    None = 4,
}

impl Dir {
    pub const fn delta(self) -> (i8, i8) {
        match self {
            Dir::Up => (-1, 0),
            Dir::Down => (1, 0),
            Dir::Left => (0, -1),
            Dir::Right => (0, 1),
            Dir::None => (0, 0),
        }
    }

    pub const fn opposite(self) -> Self {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
            Dir::None => Dir::None,
        }
    }

    pub const fn is_some(self) -> bool {
        !matches!(self, Dir::None)
    }
}

pub const DIRS: [Dir; 4] = [Dir::Up, Dir::Left, Dir::Down, Dir::Right];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Cell {
    Wall = 0,
    Empty = 1,
    Crumb = 2,
    Cheese = 3, // bite-back power pellet
    Shield = 4, // shield pickup
    Speed = 5,  // speed boost pickup
    Boots = 6,  // jumpy boots pickup
}

impl Cell {
    pub fn is_walkable(self) -> bool {
        !matches!(self, Cell::Wall)
    }
    pub fn is_pickup(self) -> bool {
        matches!(
            self,
            Cell::Crumb | Cell::Cheese | Cell::Shield | Cell::Speed | Cell::Boots
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CreatureKind {
    Cat,
    Dog,
    Squirrel,
    Snake,
    Hawk,
    Owl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Creature {
    pub kind: CreatureKind,
    pub pos: Pos,
    pub home: Pos,
    pub dir: Dir,
    /// Scared ticks remaining (cats only; while >0 cat can be bitten).
    pub scared: u8,
    /// Respawn countdown (cats only; while >0 cat is in home, inactive).
    pub respawn: u8,
    /// General cooldown / mode timer (hawk swoop cooldown, snake slow step, squirrel hold).
    pub timer: u8,
    /// Whether the creature is currently alive/active on the board.
    pub alive: bool,
}

impl Creature {
    pub const fn new(kind: CreatureKind, pos: Pos, dir: Dir) -> Self {
        Self {
            kind,
            pos,
            home: pos,
            dir,
            scared: 0,
            respawn: 0,
            timer: 0,
            alive: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Move(Dir),
    /// Jump one cell over a creature or obstacle in the given direction.
    /// Lands 2 cells away if the landing cell is walkable. Consumes a boots charge
    /// and triggers cooldown. If not possible, the action is treated as a blocked move.
    Jump(Dir),
    Wait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Playing,
    Won,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Moved { to: Pos },
    Jumped { to: Pos },
    Blocked,
    AteCrumb { pos: Pos, score: u16 },
    AteCheese { pos: Pos },
    GotShield { pos: Pos },
    GotSpeed { pos: Pos },
    GotBoots { pos: Pos },
    BitCat { kind: CreatureKind, pos: Pos },
    HitBy { kind: CreatureKind, pos: Pos },
    ShieldAbsorbed { kind: CreatureKind, pos: Pos },
    FriendNudge { kind: CreatureKind, pos: Pos },
    LifeLost { lives: u8 },
    LevelCleared,
    GameOver,
    Nothing,
}

#[derive(Clone, Copy, Debug)]
pub struct EventLog {
    buf: [Event; MAX_EVENTS],
    len: u8,
}

impl EventLog {
    pub const fn new() -> Self {
        Self {
            buf: [Event::Nothing; MAX_EVENTS],
            len: 0,
        }
    }
    pub fn clear(&mut self) {
        self.len = 0;
    }
    pub fn push(&mut self, e: Event) {
        if (self.len as usize) < MAX_EVENTS {
            self.buf[self.len as usize] = e;
            self.len += 1;
        }
    }
    pub fn as_slice(&self) -> &[Event] {
        &self.buf[..self.len as usize]
    }
    pub fn len(&self) -> usize {
        self.len as usize
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for EventLog {
    fn default() -> Self {
        Self::new()
    }
}

/// Tiny deterministic LCG (xorshift-ish via LCG) for optional seeded schedules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub const fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x1BAD_5EED } else { seed },
        }
    }
    pub fn next_u32(&mut self) -> u32 {
        // LCG constants from Numerical Recipes
        self.state = self.state.wrapping_mul(1664525).wrapping_add(1013904223);
        self.state
    }
    pub fn next_range(&mut self, bound: u32) -> u32 {
        if bound == 0 {
            return 0;
        }
        self.next_u32() % bound
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    cells: [Cell; ROWS * COLS],
    mouse: Pos,
    mouse_home: Pos,
    mouse_dir: Dir,
    last_action: Action,
    creatures: [Option<Creature>; MAX_CREATURES],
    creature_count: u8,
    score: u16,
    lives: u8,
    crumbs_remaining: u16,
    tick: u32,
    status: Status,
    bite_back_ticks: u16,
    shield_ticks: u16,
    speed_ticks: u16,
    boots_charges: u8,
    boots_cooldown: u8,
    #[allow(dead_code)]
    rng: Rng,
    events: EventLog,
}
impl Game {
    pub fn new() -> Self {
        Self::from_level(&DEMO_LEVEL, 0xC0FFEE)
    }

    pub fn from_level(level: &LevelDef, seed: u32) -> Self {
        Self::from_ascii(level.rows, level.cols, &level.map, seed)
    }

    /// Build a game from ASCII map rows. Useful for tests and custom levels.
    ///
    /// Panics if dimensions do not match `ROWS x COLS`.
    pub fn from_ascii(rows: usize, cols: usize, map: &[&str], seed: u32) -> Self {
        assert!(rows == ROWS && cols == COLS);
        let mut g = Self {
            cells: [Cell::Wall; ROWS * COLS],
            mouse: Pos::new(1, 1),
            mouse_home: Pos::new(1, 1),
            mouse_dir: Dir::None,
            last_action: Action::Wait,
            creatures: [None; MAX_CREATURES],
            creature_count: 0,
            score: 0,
            lives: START_LIVES,
            crumbs_remaining: 0,
            tick: 0,
            status: Status::Playing,
            bite_back_ticks: 0,
            shield_ticks: 0,
            speed_ticks: 0,
            boots_charges: 0,
            boots_cooldown: 0,
            rng: Rng::new(seed),
            events: EventLog::new(),
        };
        g.load_ascii(map);
        g
    }

    pub fn reset(&mut self) {
        *self = Self::from_level(&DEMO_LEVEL, 0xC0FFEE);
    }

    pub fn reset_with_seed(&mut self, level: &LevelDef, seed: u32) {
        *self = Self::from_level(level, seed);
    }

    fn load_ascii(&mut self, map: &[&str]) {
        assert!(map.len() == ROWS);
        self.crumbs_remaining = 0;
        for r in 0..ROWS {
            let row = map[r].as_bytes();
            assert!(row.len() == COLS);
            for c in 0..COLS {
                let ch = row[c];
                let cell = match ch {
                    b'#' => Cell::Wall,
                    b'.' => Cell::Crumb,
                    b'o' => Cell::Cheese,
                    b'S' => Cell::Shield,
                    b'V' => Cell::Speed,
                    b'J' => Cell::Boots,
                    b' ' | b'M' | b'C' | b'D' | b'Q' | b'N' | b'H' | b'O' => Cell::Empty,
                    _ => Cell::Empty,
                };
                self.set_cell(Pos::new(r as u8, c as u8), cell);
                if cell == Cell::Crumb || cell == Cell::Cheese {
                    self.crumbs_remaining += 1;
                }
                let pos = Pos::new(r as u8, c as u8);
                match ch {
                    b'M' => {
                        self.mouse = pos;
                        self.mouse_home = pos;
                    }
                    b'C' => self.add_creature(Creature::new(CreatureKind::Cat, pos, Dir::Left)),
                    b'D' => self.add_creature(Creature::new(CreatureKind::Dog, pos, Dir::Right)),
                    b'Q' => self.add_creature(Creature::new(CreatureKind::Squirrel, pos, Dir::Up)),
                    b'N' => self.add_creature(Creature::new(CreatureKind::Snake, pos, Dir::Right)),
                    b'H' => self.add_creature(Creature::new(CreatureKind::Hawk, pos, Dir::Left)),
                    b'O' => self.add_creature(Creature::new(CreatureKind::Owl, pos, Dir::Down)),
                    _ => {}
                }
            }
        }
    }

    fn add_creature(&mut self, c: Creature) {
        let idx = self.creature_count as usize;
        if idx < MAX_CREATURES {
            self.creatures[idx] = Some(c);
            self.creature_count += 1;
        }
    }

    #[inline]
    pub fn rows(&self) -> usize {
        ROWS
    }
    #[inline]
    pub fn cols(&self) -> usize {
        COLS
    }

    #[inline]
    pub fn cell(&self, pos: Pos) -> Cell {
        let idx = pos.r as usize * COLS + pos.c as usize;
        self.cells[idx]
    }

    #[inline]
    fn set_cell(&mut self, pos: Pos, cell: Cell) {
        let idx = pos.r as usize * COLS + pos.c as usize;
        self.cells[idx] = cell;
    }

    pub fn mouse(&self) -> Pos {
        self.mouse
    }
    pub fn mouse_dir(&self) -> Dir {
        self.mouse_dir
    }
    pub fn score(&self) -> u16 {
        self.score
    }
    pub fn lives(&self) -> u8 {
        self.lives
    }
    pub fn crumbs_remaining(&self) -> u16 {
        self.crumbs_remaining
    }
    pub fn tick_count(&self) -> u32 {
        self.tick
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn bite_back_ticks(&self) -> u16 {
        self.bite_back_ticks
    }
    pub fn shield_ticks(&self) -> u16 {
        self.shield_ticks
    }
    pub fn speed_ticks(&self) -> u16 {
        self.speed_ticks
    }
    pub fn boots_charges(&self) -> u8 {
        self.boots_charges
    }
    pub fn boots_cooldown(&self) -> u8 {
        self.boots_cooldown
    }
    pub fn last_action(&self) -> Action {
        self.last_action
    }
    pub fn events(&self) -> &[Event] {
        self.events.as_slice()
    }
    pub fn creatures(&self) -> impl Iterator<Item = &Creature> {
        self.creatures.iter().filter_map(|c| c.as_ref())
    }
    pub fn creature_at(&self, idx: usize) -> Option<&Creature> {
        self.creatures.get(idx).and_then(|c| c.as_ref())
    }
    pub fn creature_count(&self) -> u8 {
        self.creature_count
    }

    pub fn mouse_home(&self) -> Pos {
        self.mouse_home
    }

    /// Find first creature of the given kind.
    pub fn find_creature(&self, kind: CreatureKind) -> Option<&Creature> {
        self.creatures().find(|c| c.kind == kind)
    }

    /// Is this creature currently friendly (non-harming) given current mouse state?
    ///
    /// - Dog: friendly when `shield_ticks > 0`.
    /// - Owl: friendly when the mouse's last action was `Wait` ("quiet mode").
    /// - Others: never friendly by this rule (cats are handled via scared/bite-back).
    pub fn is_friendly(&self, c: &Creature) -> bool {
        match c.kind {
            CreatureKind::Dog => self.shield_ticks > 0,
            CreatureKind::Owl => matches!(self.last_action, Action::Wait),
            _ => false,
        }
    }

    fn in_bounds(&self, r: i16, c: i16) -> bool {
        r >= 0 && r < ROWS as i16 && c >= 0 && c < COLS as i16
    }

    fn pos_in_dir(&self, pos: Pos, dir: Dir) -> Option<Pos> {
        let (dr, dc) = dir.delta();
        let nr = pos.r as i16 + dr as i16;
        let nc = pos.c as i16 + dc as i16;
        if self.in_bounds(nr, nc) {
            Some(Pos::new(nr as u8, nc as u8))
        } else {
            None
        }
    }

    fn can_walk(&self, pos: Pos) -> bool {
        self.in_bounds(pos.r as i16, pos.c as i16) && self.cell(pos).is_walkable()
    }
    /// Advance the game by one tick with the given player action.
    /// Returns the events produced this tick.
    pub fn step(&mut self, action: Action) -> &[Event] {
        self.events.clear();
        if self.status != Status::Playing {
            return self.events.as_slice();
        }

        self.tick = self.tick.wrapping_add(1);

        // Apply mouse action.
        let prev_action = self.last_action;
        self.last_action = action;
        match action {
            Action::Move(dir) => self.do_move(dir),
            Action::Jump(dir) => self.do_jump(dir),
            Action::Wait => { /* no movement */ }
        }

        // If move resulted in death/game over, stop.
        if self.status != Status::Playing {
            return self.events.as_slice();
        }

        // Creature movement.
        self.move_creatures();

        if self.status != Status::Playing {
            return self.events.as_slice();
        }

        // Tick down effects.
        if self.bite_back_ticks > 0 {
            self.bite_back_ticks -= 1;
            if self.bite_back_ticks == 0 {
                // un-scare cats
                for i in 0..self.creature_count as usize {
                    if let Some(c) = self.creatures[i].as_mut() {
                        if c.kind == CreatureKind::Cat {
                            c.scared = 0;
                        }
                    }
                }
            }
        }
        if self.shield_ticks > 0 {
            self.shield_ticks -= 1;
        }
        if self.speed_ticks > 0 {
            self.speed_ticks -= 1;
        }
        if self.boots_cooldown > 0 {
            self.boots_cooldown -= 1;
        }

        // Win check (all crumbs/cheese collected).
        if self.crumbs_remaining == 0 {
            self.status = Status::Won;
            self.events.push(Event::LevelCleared);
        }

        let _ = prev_action; // used above for last_action semantics
        self.events.as_slice()
    }

    fn do_move(&mut self, dir: Dir) {
        if !dir.is_some() {
            return;
        }
        self.mouse_dir = dir;
        let moved = self.try_step_mouse(dir);
        if self.status != Status::Playing {
            return;
        }
        // Speed boost: one extra step in same direction (only if first step moved).
        if moved && self.speed_ticks > 0 {
            self.try_step_mouse(dir);
        }
    }

    fn try_step_mouse(&mut self, dir: Dir) -> bool {
        if self.status != Status::Playing {
            return false;
        }
        let Some(next) = self.pos_in_dir(self.mouse, dir) else {
            self.events.push(Event::Blocked);
            return false;
        };
        if !self.can_walk(next) {
            self.events.push(Event::Blocked);
            return false;
        }
        self.mouse = next;
        self.events.push(Event::Moved { to: next });
        self.collect_pickup(next);
        if self.status != Status::Playing {
            return true;
        }
        self.resolve_mouse_creature_contact();
        true
    }

    fn do_jump(&mut self, dir: Dir) {
        if !dir.is_some() {
            self.events.push(Event::Blocked);
            return;
        }
        self.mouse_dir = dir;
        if self.boots_charges == 0 || self.boots_cooldown > 0 {
            // cannot jump; treat as a normal blocked attempt
            self.events.push(Event::Blocked);
            return;
        }
        // Jump lands 2 cells away in dir (skipping 1 cell, which may be wall/creature).
        let Some(mid) = self.pos_in_dir(self.mouse, dir) else {
            self.events.push(Event::Blocked);
            return;
        };
        let Some(landing) = self.pos_in_dir(mid, dir) else {
            self.events.push(Event::Blocked);
            return;
        };
        if !self.can_walk(landing) {
            self.events.push(Event::Blocked);
            return;
        }
        self.boots_charges -= 1;
        self.boots_cooldown = BOOTS_COOLDOWN;
        self.mouse = landing;
        self.events.push(Event::Jumped { to: landing });
        self.collect_pickup(landing);
        if self.status != Status::Playing {
            return;
        }
        self.resolve_mouse_creature_contact();
    }

    fn collect_pickup(&mut self, pos: Pos) {
        let cell = self.cell(pos);
        match cell {
            Cell::Crumb => {
                self.set_cell(pos, Cell::Empty);
                self.score = self.score.saturating_add(10);
                self.crumbs_remaining = self.crumbs_remaining.saturating_sub(1);
                self.events.push(Event::AteCrumb { pos, score: 10 });
            }
            Cell::Cheese => {
                self.set_cell(pos, Cell::Empty);
                self.score = self.score.saturating_add(50);
                self.crumbs_remaining = self.crumbs_remaining.saturating_sub(1);
                self.bite_back_ticks = BITE_BACK_TICKS;
                // scare all cats
                for i in 0..self.creature_count as usize {
                    if let Some(c) = self.creatures[i].as_mut() {
                        if c.kind == CreatureKind::Cat && c.alive && c.respawn == 0 {
                            c.scared = CAT_SCARED_TICKS;
                            c.dir = c.dir.opposite();
                        }
                    }
                }
                self.events.push(Event::AteCheese { pos });
            }
            Cell::Shield => {
                self.set_cell(pos, Cell::Empty);
                self.shield_ticks = SHIELD_TICKS;
                self.events.push(Event::GotShield { pos });
            }
            Cell::Speed => {
                self.set_cell(pos, Cell::Empty);
                self.speed_ticks = SPEED_TICKS;
                self.events.push(Event::GotSpeed { pos });
            }
            Cell::Boots => {
                self.set_cell(pos, Cell::Empty);
                self.boots_charges = self.boots_charges.saturating_add(BOOTS_CHARGES_ON_PICKUP);
                self.boots_cooldown = 0;
                self.events.push(Event::GotBoots { pos });
            }
            _ => {}
        }
    }
    fn resolve_mouse_creature_contact(&mut self) {
        // Collect indices of creatures at mouse position to avoid borrow issues.
        let mut i = 0usize;
        while i < self.creature_count as usize {
            if self.status != Status::Playing {
                break;
            }
            let (kind, pos, scared, respawn, alive) = match self.creatures[i] {
                Some(c) => (c.kind, c.pos, c.scared, c.respawn, c.alive),
                None => {
                    i += 1;
                    continue;
                }
            };
            if !alive || respawn > 0 || pos != self.mouse {
                i += 1;
                continue;
            }
            self.apply_contact(i, kind, pos, scared);
            i += 1;
        }
    }

    fn apply_contact(&mut self, idx: usize, kind: CreatureKind, pos: Pos, scared: u8) {
        match kind {
            CreatureKind::Cat => {
                if scared > 0 {
                    // Bite the cat.
                    self.score = self.score.saturating_add(200);
                    if let Some(c) = self.creatures[idx].as_mut() {
                        c.respawn = CAT_RESPAWN_TICKS;
                        c.scared = 0;
                        c.pos = c.home;
                        c.dir = Dir::Up;
                    }
                    self.events.push(Event::BitCat { kind, pos });
                } else {
                    self.harm_by(kind, pos);
                }
            }
            CreatureKind::Dog => {
                if self.is_friendly_kind(kind) {
                    self.events.push(Event::FriendNudge { kind, pos });
                } else {
                    self.harm_by(kind, pos);
                }
            }
            CreatureKind::Squirrel => {
                // Neutral: no harm, no effect.
            }
            CreatureKind::Snake => {
                self.harm_by(kind, pos);
            }
            CreatureKind::Hawk => {
                self.harm_by(kind, pos);
            }
            CreatureKind::Owl => {
                if self.is_friendly_kind(kind) {
                    self.events.push(Event::FriendNudge { kind, pos });
                } else {
                    self.harm_by(kind, pos);
                }
            }
        }
    }

    fn is_friendly_kind(&self, kind: CreatureKind) -> bool {
        match kind {
            CreatureKind::Dog => self.shield_ticks > 0,
            CreatureKind::Owl => matches!(self.last_action, Action::Wait),
            _ => false,
        }
    }

    fn harm_by(&mut self, kind: CreatureKind, pos: Pos) {
        if self.shield_ticks > 0 {
            // Shield absorbs one hit.
            self.shield_ticks = 0;
            self.events.push(Event::ShieldAbsorbed { kind, pos });
            return;
        }
        self.events.push(Event::HitBy { kind, pos });
        self.lose_life();
    }

    fn lose_life(&mut self) {
        if self.lives > 0 {
            self.lives -= 1;
        }
        self.events.push(Event::LifeLost { lives: self.lives });
        if self.lives == 0 {
            self.status = Status::GameOver;
            self.events.push(Event::GameOver);
        } else {
            self.reset_positions();
        }
    }

    fn reset_positions(&mut self) {
        // Reset mouse and creatures to their starting positions. Keeps map/score/crumbs.
        self.mouse = self.mouse_home;
        self.mouse_dir = Dir::None;
        self.last_action = Action::Wait;
        self.bite_back_ticks = 0;
        self.shield_ticks = 0;
        self.speed_ticks = 0;
        self.boots_cooldown = 0;
        for i in 0..self.creature_count as usize {
            if let Some(c) = self.creatures[i].as_mut() {
                c.pos = c.home;
                c.scared = 0;
                c.respawn = 0;
                c.timer = 0;
                c.alive = true;
                c.dir = match c.kind {
                    CreatureKind::Cat => Dir::Left,
                    CreatureKind::Dog => Dir::Right,
                    CreatureKind::Squirrel => Dir::Up,
                    CreatureKind::Snake => Dir::Right,
                    CreatureKind::Hawk => Dir::Left,
                    CreatureKind::Owl => Dir::Down,
                };
            }
        }
    }
    fn move_creatures(&mut self) {
        let mut i = 0usize;
        while i < self.creature_count as usize {
            if self.status != Status::Playing {
                break;
            }
            let Some(mut c) = self.creatures[i] else {
                i += 1;
                continue;
            };
            if !c.alive {
                self.creatures[i] = Some(c);
                i += 1;
                continue;
            }
            if c.respawn > 0 {
                c.respawn -= 1;
                if c.respawn == 0 {
                    c.pos = c.home;
                    c.scared = 0;
                }
                self.creatures[i] = Some(c);
                i += 1;
                continue;
            }

            let moved = match c.kind {
                CreatureKind::Cat => self.move_cat(&mut c),
                CreatureKind::Dog => self.move_dog(&mut c),
                CreatureKind::Squirrel => self.move_squirrel(&mut c),
                CreatureKind::Snake => self.move_snake(&mut c),
                CreatureKind::Hawk => self.move_hawk(&mut c),
                CreatureKind::Owl => self.move_owl(&mut c),
            };
            self.creatures[i] = Some(c);

            if moved {
                // contact check after creature moves
                let (kind, pos, scared, respawn, alive) = match self.creatures[i] {
                    Some(cc) => (cc.kind, cc.pos, cc.scared, cc.respawn, cc.alive),
                    None => {
                        i += 1;
                        continue;
                    }
                };
                if alive && respawn == 0 && pos == self.mouse {
                    self.apply_contact(i, kind, pos, scared);
                }
            }
            i += 1;
        }
    }

    fn move_cat(&mut self, c: &mut Creature) -> bool {
        // Cats move every tick.
        let target = self.mouse;
        let dir = if c.scared > 0 {
            self.pick_dir_away(c.pos, c.dir, target)
        } else {
            self.pick_dir_toward(c.pos, c.dir, target)
        };
        self.step_creature(c, dir)
    }

    fn move_dog(&mut self, c: &mut Creature) -> bool {
        // Friendly when shield active: holds position.
        if self.shield_ticks > 0 {
            return false;
        }
        let target = self.mouse;
        let dir = self.pick_dir_toward(c.pos, c.dir, target);
        self.step_creature(c, dir)
    }

    fn move_squirrel(&mut self, c: &mut Creature) -> bool {
        // Moves every 2 ticks.
        if c.timer == 0 {
            c.timer = 1;
            return false;
        }
        c.timer = 0;
        // Prefer a crumb cell; else patrol.
        let dir = self.pick_dir_toward_crumb(c.pos, c.dir);
        let prev = c.pos;
        let moved = self.step_creature(c, dir);
        if moved {
            // Relocate crumb: if squirrel landed on a crumb, move that crumb to previous cell
            // (if previous is empty and not mouse). Deterministic "scavenge/relocate".
            let here = c.pos;
            if self.cell(here) == Cell::Crumb
                && prev != self.mouse
                && self.cell(prev) == Cell::Empty
            {
                self.set_cell(here, Cell::Empty);
                self.set_cell(prev, Cell::Crumb);
                // crumb count unchanged
            }
        }
        moved
    }

    fn move_snake(&mut self, c: &mut Creature) -> bool {
        // Slow corridor patrol: moves every 2 ticks.
        if c.timer == 0 {
            c.timer = 1;
            return false;
        }
        c.timer = 0;
        let forward = c.dir;
        if self.can_step_creature(c.pos, forward) {
            return self.step_creature(c, forward);
        }
        // reverse
        let rev = forward.opposite();
        if self.can_step_creature(c.pos, rev) {
            c.dir = rev;
            return self.step_creature(c, rev);
        }
        false
    }

    fn move_hawk(&mut self, c: &mut Creature) -> bool {
        // Swoop: if aligned with mouse on row/col with clear line, move 2 steps toward mouse.
        if let Some(swoop_dir) = self.aligned_dir(c.pos, self.mouse) {
            // fast swoop: up to 2 steps
            let mut moved = false;
            for _ in 0..2 {
                if c.pos == self.mouse {
                    break;
                }
                let Some(next) = self.pos_in_dir(c.pos, swoop_dir) else {
                    break;
                };
                if !self.can_walk(next) {
                    break;
                }
                c.pos = next;
                c.dir = swoop_dir;
                moved = true;
                if c.pos == self.mouse {
                    break;
                }
            }
            return moved;
        }
        // Patrol: move forward, reverse at wall.
        if c.timer > 0 {
            c.timer -= 1;
        }
        let forward = c.dir;
        if self.can_step_creature(c.pos, forward) {
            return self.step_creature(c, forward);
        }
        let rev = forward.opposite();
        if self.can_step_creature(c.pos, rev) {
            c.dir = rev;
            return self.step_creature(c, rev);
        }
        // try other dirs
        let dir = self.pick_dir_patrol(c.pos, c.dir);
        self.step_creature(c, dir)
    }

    fn move_owl(&mut self, c: &mut Creature) -> bool {
        // Patrols every 2 ticks. (Friendliness is checked on contact, not movement.)
        if c.timer == 0 {
            c.timer = 1;
            return false;
        }
        c.timer = 0;
        let forward = c.dir;
        if self.can_step_creature(c.pos, forward) {
            return self.step_creature(c, forward);
        }
        // turn: try left, right, reverse (deterministic)
        let turns = [turn_left(forward), turn_right(forward), forward.opposite()];
        for d in turns {
            if self.can_step_creature(c.pos, d) {
                c.dir = d;
                return self.step_creature(c, d);
            }
        }
        false
    }

    fn can_step_creature(&self, pos: Pos, dir: Dir) -> bool {
        match self.pos_in_dir(pos, dir) {
            Some(n) => self.can_walk(n),
            None => false,
        }
    }

    fn step_creature(&self, c: &mut Creature, dir: Dir) -> bool {
        if !dir.is_some() {
            return false;
        }
        let Some(next) = self.pos_in_dir(c.pos, dir) else {
            return false;
        };
        if !self.can_walk(next) {
            return false;
        }
        c.pos = next;
        c.dir = dir;
        true
    }
    fn manhattan(a: Pos, b: Pos) -> i16 {
        (a.r as i16 - b.r as i16).abs() + (a.c as i16 - b.c as i16).abs()
    }

    fn pick_dir_toward(&self, pos: Pos, current: Dir, target: Pos) -> Dir {
        let mut best_dir = Dir::None;
        let mut best_dist: i16 = i16::MAX;
        // Prefer current direction on ties by evaluating it first (with a small bias).
        let order: [Dir; 5] = if current.is_some() {
            [current, Dir::Up, Dir::Left, Dir::Down, Dir::Right]
        } else {
            [Dir::Up, Dir::Left, Dir::Down, Dir::Right, Dir::None]
        };
        for &dir in &order {
            if !dir.is_some() {
                continue;
            }
            let Some(next) = self.pos_in_dir(pos, dir) else {
                continue;
            };
            if !self.can_walk(next) {
                continue;
            }
            let d = Self::manhattan(next, target);
            let bias = if dir == current { -1 } else { 0 };
            let score = d + bias;
            if best_dir == Dir::None || score < best_dist {
                best_dist = score;
                best_dir = dir;
            }
        }
        // fallback: any walkable
        if best_dir == Dir::None {
            for &dir in &DIRS {
                if let Some(next) = self.pos_in_dir(pos, dir) {
                    if self.can_walk(next) {
                        return dir;
                    }
                }
            }
        }
        best_dir
    }

    fn pick_dir_away(&self, pos: Pos, current: Dir, target: Pos) -> Dir {
        let mut best_dir = Dir::None;
        let mut best_dist: i16 = i16::MIN;
        let order: [Dir; 5] = if current.is_some() {
            [current, Dir::Up, Dir::Left, Dir::Down, Dir::Right]
        } else {
            [Dir::Up, Dir::Left, Dir::Down, Dir::Right, Dir::None]
        };
        for &dir in &order {
            if !dir.is_some() {
                continue;
            }
            let Some(next) = self.pos_in_dir(pos, dir) else {
                continue;
            };
            if !self.can_walk(next) {
                continue;
            }
            let d = Self::manhattan(next, target);
            let bias = if dir == current { 1 } else { 0 };
            let score = d + bias;
            if best_dir == Dir::None || score > best_dist {
                best_dist = score;
                best_dir = dir;
            }
        }
        if best_dir == Dir::None {
            for &dir in &DIRS {
                if let Some(next) = self.pos_in_dir(pos, dir) {
                    if self.can_walk(next) {
                        return dir;
                    }
                }
            }
        }
        best_dir
    }

    fn pick_dir_toward_crumb(&self, pos: Pos, current: Dir) -> Dir {
        // 1) adjacent crumb cell?
        let mut order = [current, Dir::Up, Dir::Left, Dir::Down, Dir::Right];
        if !current.is_some() {
            order = [Dir::Up, Dir::Left, Dir::Down, Dir::Right, Dir::None];
        }
        for &dir in &order {
            if !dir.is_some() {
                continue;
            }
            let Some(next) = self.pos_in_dir(pos, dir) else {
                continue;
            };
            if !self.can_walk(next) {
                continue;
            }
            if self.cell(next) == Cell::Crumb {
                return dir;
            }
        }
        // 2) nearest crumb by manhattan (scan grid - small fixed size).
        let mut target: Option<Pos> = None;
        let mut best: i16 = i16::MAX;
        for r in 0..ROWS {
            for cidx in 0..COLS {
                let p = Pos::new(r as u8, cidx as u8);
                if self.cell(p) == Cell::Crumb {
                    let d = Self::manhattan(pos, p);
                    if d < best {
                        best = d;
                        target = Some(p);
                    }
                }
            }
        }
        if let Some(t) = target {
            return self.pick_dir_toward(pos, current, t);
        }
        // 3) patrol
        self.pick_dir_patrol(pos, current)
    }

    fn pick_dir_patrol(&self, pos: Pos, current: Dir) -> Dir {
        if current.is_some() && self.can_step_creature(pos, current) {
            return current;
        }
        for &dir in &DIRS {
            if self.can_step_creature(pos, dir) {
                return dir;
            }
        }
        Dir::None
    }

    fn aligned_dir(&self, from: Pos, to: Pos) -> Option<Dir> {
        if from == to {
            return None;
        }
        if from.r == to.r {
            let dir = if to.c > from.c { Dir::Right } else { Dir::Left };
            // check clear line
            let mut p = from;
            while let Some(n) = self.pos_in_dir(p, dir) {
                if !self.can_walk(n) {
                    return None;
                }
                if n == to {
                    return Some(dir);
                }
                p = n;
            }
            return None;
        }
        if from.c == to.c {
            let dir = if to.r > from.r { Dir::Down } else { Dir::Up };
            let mut p = from;
            while let Some(n) = self.pos_in_dir(p, dir) {
                if !self.can_walk(n) {
                    return None;
                }
                if n == to {
                    return Some(dir);
                }
                p = n;
            }
            return None;
        }
        None
    }
}

fn turn_left(dir: Dir) -> Dir {
    match dir {
        Dir::Up => Dir::Left,
        Dir::Left => Dir::Down,
        Dir::Down => Dir::Right,
        Dir::Right => Dir::Up,
        Dir::None => Dir::None,
    }
}

fn turn_right(dir: Dir) -> Dir {
    match dir {
        Dir::Up => Dir::Right,
        Dir::Right => Dir::Down,
        Dir::Down => Dir::Left,
        Dir::Left => Dir::Up,
        Dir::None => Dir::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A mostly open 15x19 arena for tests.
    const OPEN: [&str; ROWS] = [
        "###################",
        "#M................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "#.................#",
        "###################",
    ];

    fn open_game() -> Game {
        Game::from_ascii(ROWS, COLS, &OPEN, 42)
    }

    fn game_with(map: [&str; ROWS]) -> Game {
        Game::from_ascii(ROWS, COLS, &map, 42)
    }

    fn has_event(g: &Game, needle: fn(&Event) -> bool) -> bool {
        g.events().iter().any(needle)
    }

    #[test]
    fn demo_level_loads_and_has_all_creatures() {
        let g = Game::new();
        assert_eq!(g.status(), Status::Playing);
        assert_eq!(g.lives(), START_LIVES);
        assert!(g.crumbs_remaining() > 0);
        assert!(g.find_creature(CreatureKind::Cat).is_some());
        assert!(g.find_creature(CreatureKind::Dog).is_some());
        assert!(g.find_creature(CreatureKind::Squirrel).is_some());
        assert!(g.find_creature(CreatureKind::Snake).is_some());
        assert!(g.find_creature(CreatureKind::Hawk).is_some());
        assert!(g.find_creature(CreatureKind::Owl).is_some());
    }

    #[test]
    fn movement_and_blocking() {
        let mut g = open_game();
        let start = g.mouse();
        g.step(Action::Move(Dir::Right));
        assert_eq!(g.mouse(), Pos::new(start.r, start.c + 1));
        assert!(has_event(&g, |e| matches!(e, Event::Moved { .. })));

        // move into wall
        let mut g2 = game_with([
            "###################",
            "#M#...............#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "#.................#",
            "###################",
        ]);
        let before = g2.mouse();
        g2.step(Action::Move(Dir::Right));
        assert_eq!(g2.mouse(), before);
        assert!(has_event(&g2, |e| matches!(e, Event::Blocked)));
    }

    #[test]
    fn eat_crumb_scores_and_clears() {
        let mut g = game_with([
            "###################",
            "#M.################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        assert_eq!(g.crumbs_remaining(), 1);
        let score0 = g.score();
        g.step(Action::Move(Dir::Right));
        assert_eq!(g.score(), score0 + 10);
        assert_eq!(g.crumbs_remaining(), 0);
        assert_eq!(g.cell(Pos::new(1, 2)), Cell::Empty);
        assert!(has_event(&g, |e| matches!(e, Event::AteCrumb { .. })));
    }

    #[test]
    fn clear_all_crumbs_wins() {
        let mut g = game_with([
            "###################",
            "#M.################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        g.step(Action::Move(Dir::Right));
        assert_eq!(g.status(), Status::Won);
        assert!(has_event(&g, |e| matches!(e, Event::LevelCleared)));
    }

    #[test]
    fn cat_contact_loses_life_and_resets_positions() {
        let mut g = game_with([
            "###################",
            "#M.C###############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let home = g.mouse();
        let lives0 = g.lives();
        // Move right into the cat.
        g.step(Action::Move(Dir::Right));
        assert_eq!(g.lives(), lives0 - 1);
        assert!(has_event(&g, |e| matches!(
            e,
            Event::HitBy {
                kind: CreatureKind::Cat,
                ..
            }
        )));
        assert!(has_event(&g, |e| matches!(e, Event::LifeLost { .. })));
        // positions reset
        assert_eq!(g.mouse(), home);
        let cat = g.find_creature(CreatureKind::Cat).unwrap();
        assert_eq!(cat.pos, cat.home);
    }

    #[test]
    fn cat_kills_game_over_at_zero_lives() {
        let mut g = game_with([
            "###################",
            "#M.C..............#",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        // burn lives (extra crumbs prevent accidental win)
        for _ in 0..START_LIVES {
            if g.status() != Status::Playing {
                break;
            }
            // after reset, mouse is at home; cat is at home. Step into cat by moving right.
            g.step(Action::Move(Dir::Right));
        }
        assert_eq!(g.status(), Status::GameOver);
        assert!(has_event(&g, |e| matches!(e, Event::GameOver)));
    }

    #[test]
    fn bite_back_cheese_scares_cat_and_allows_bite() {
        // Corridor: mouse, empty, cheese, cat, wall. Cat is trapped so when scared it
        // has no escape except into the mouse.
        let mut g = game_with([
            "###################",
            "#M.oC##############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        // Step 1: move right to (1,2).
        g.step(Action::Move(Dir::Right));
        // Step 2: move right to (1,3), eat cheese, scare cat at (1,4).
        let score_before = g.score();
        g.step(Action::Move(Dir::Right));
        assert!(g.bite_back_ticks() > 0);
        assert!(has_event(&g, |e| matches!(e, Event::AteCheese { .. })));
        // Cat was scared and trapped: its only legal move was into the mouse, so it
        // got bitten on the same tick.
        assert!(has_event(&g, |e| matches!(
            e,
            Event::BitCat {
                kind: CreatureKind::Cat,
                ..
            }
        )));
        assert!(g.score() >= score_before + 50 + 200); // cheese + bite
        let cat = g.find_creature(CreatureKind::Cat).unwrap();
        assert!(cat.respawn > 0);
        assert_eq!(cat.pos, cat.home);
    }

    #[test]
    fn shield_absorbs_one_hit() {
        let mut g = game_with([
            "###################",
            "#MS.C##############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let lives0 = g.lives();
        // move right to pick up shield at (1,2)
        g.step(Action::Move(Dir::Right));
        assert!(g.shield_ticks() > 0);
        assert!(has_event(&g, |e| matches!(e, Event::GotShield { .. })));

        // move right toward cat; cat also moves toward us => contact, shield absorbs
        g.step(Action::Move(Dir::Right));
        // Either absorbed or we took a hit then reset; but shield should have absorbed.
        let absorbed = has_event(&g, |e| {
            matches!(
                e,
                Event::ShieldAbsorbed {
                    kind: CreatureKind::Cat,
                    ..
                }
            )
        });
        assert!(absorbed, "shield should absorb the cat hit");
        assert_eq!(
            g.lives(),
            lives0,
            "life should not be lost when shield absorbs"
        );
        assert_eq!(g.shield_ticks(), 0, "shield is consumed");
    }

    #[test]
    fn speed_boost_gives_extra_step() {
        let mut g = game_with([
            "###################",
            "#MV...#############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        // pick up speed at (1,2)
        g.step(Action::Move(Dir::Right));
        assert!(g.speed_ticks() > 0);
        let pos_after_pickup = g.mouse();
        // now move right with speed active: should move 2 cells
        g.step(Action::Move(Dir::Right));
        assert_eq!(g.mouse().c, pos_after_pickup.c + 2);
    }

    #[test]
    fn jumpy_boots_jump_over_wall() {
        let mut g = game_with([
            "###################",
            "#MJ#..#############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        // pick up boots at (1,2)
        g.step(Action::Move(Dir::Right));
        assert!(g.boots_charges() > 0);
        // now at (1,2), wall at (1,3), floor at (1,4). Jump right should land on (1,4).
        g.step(Action::Jump(Dir::Right));
        assert_eq!(g.mouse(), Pos::new(1, 4));
        assert!(has_event(&g, |e| matches!(e, Event::Jumped { .. })));
    }

    #[test]
    fn jumpy_boots_respects_cooldown_and_charges() {
        let mut g = game_with([
            "###################",
            "#MJ....############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        g.step(Action::Move(Dir::Right)); // pick up boots
        let charges = g.boots_charges();
        assert!(charges > 0);
        g.step(Action::Jump(Dir::Right)); // jump uses 1 charge, sets cooldown
        assert_eq!(g.boots_charges(), charges - 1);
        assert!(g.boots_cooldown() > 0);
        let pos = g.mouse();
        // immediate second jump should fail due to cooldown
        g.step(Action::Jump(Dir::Right));
        assert_eq!(g.mouse(), pos);
        assert!(has_event(&g, |e| matches!(e, Event::Blocked)));
    }

    #[test]
    fn dog_chases_when_hostile() {
        let mut g = game_with([
            "###################",
            "#M...D#############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let dog0 = g.find_creature(CreatureKind::Dog).unwrap().pos;
        g.step(Action::Wait);
        let dog1 = g.find_creature(CreatureKind::Dog).unwrap().pos;
        // Dog should have moved toward mouse (leftward, decreasing column)
        assert!(dog1.c < dog0.c, "hostile dog should chase toward mouse");
    }

    #[test]
    fn dog_is_friendly_when_shield_active() {
        let mut g = game_with([
            "###################",
            "#M.S.D#############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        // pick up shield at (1,3)
        g.step(Action::Move(Dir::Right)); // to (1,2)
        g.step(Action::Move(Dir::Right)); // to (1,3), picks S
        assert!(g.shield_ticks() > 0);
        let dog_before = g.find_creature(CreatureKind::Dog).unwrap().pos;
        // Wait (mouse stays, shield active) - dog should NOT chase (friendly holds position)
        g.step(Action::Wait);
        let dog_after = g.find_creature(CreatureKind::Dog).unwrap().pos;
        assert_eq!(
            dog_before, dog_after,
            "friendly dog should hold position when shield active"
        );

        // Verify contact is non-harming when friendly (shield active).
        let lives0 = g.lives();
        let mut got_nudge = false;
        let mut got_hit = false;
        for _ in 0..10 {
            if g.status() != Status::Playing {
                break;
            }
            g.step(Action::Move(Dir::Right));
            got_nudge |= has_event(&g, |e| {
                matches!(
                    e,
                    Event::FriendNudge {
                        kind: CreatureKind::Dog,
                        ..
                    }
                )
            });
            got_hit |= has_event(&g, |e| {
                matches!(
                    e,
                    Event::HitBy {
                        kind: CreatureKind::Dog,
                        ..
                    }
                )
            });
            if got_nudge || got_hit {
                break;
            }
        }
        assert!(
            !got_hit,
            "dog should not harm mouse when friendly (shield active)"
        );
        assert!(got_nudge, "should have encountered the friendly dog");
        assert_eq!(g.lives(), lives0);
    }

    #[test]
    fn owl_is_hostile_when_mouse_moves_and_friendly_when_quiet() {
        // Owl next to mouse: if mouse moves (not quiet), owl is hostile on contact.
        let mut g = game_with([
            "###################",
            "#M.O###############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        // Move right (not quiet) into space near owl; owl may also move.
        let lives0 = g.lives();
        g.step(Action::Move(Dir::Right));
        // Depending on positions, owl contact may happen. The key property: if contact happened,
        // and last action was Move, it should NOT be a friendly nudge.
        let nudge = has_event(&g, |e| {
            matches!(
                e,
                Event::FriendNudge {
                    kind: CreatureKind::Owl,
                    ..
                }
            )
        });
        assert!(
            !nudge,
            "owl should not be friendly when mouse moved (not quiet)"
        );
        // Could be hit or absorbed depending on timing - but not friendly.
        let _ = lives0;
    }

    #[test]
    fn owl_friendly_when_mouse_waits() {
        // Place owl adjacent; mouse waits => last action Wait => owl friendly on contact.
        let mut g = game_with([
            "###################",
            "#MO################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let lives0 = g.lives();
        // Wait: last_action becomes Wait. Owl moves every 2 ticks; first tick it won't move (timer gate).
        g.step(Action::Wait);
        // second wait tick: owl may move into mouse or mouse stays; owl's move happens and contact checked.
        g.step(Action::Wait);
        let hit = g.events().iter().any(|e| {
            matches!(
                e,
                Event::HitBy {
                    kind: CreatureKind::Owl,
                    ..
                }
            )
        });
        assert!(
            !hit,
            "owl should not harm mouse when mouse is quiet (last action Wait)"
        );
        // If contact occurred, it should be friendly nudge
        // (owl might not have reached mouse yet depending on timing; that's ok - no harm is the key assertion)
        assert_eq!(g.lives(), lives0);
    }

    #[test]
    fn owl_friend_rule_is_explicit() {
        let mut g = game_with([
            "###################",
            "#M....O############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        // After a Wait, owl is friendly.
        g.step(Action::Wait);
        let owl = g.find_creature(CreatureKind::Owl).unwrap();
        assert!(
            g.is_friendly(owl),
            "owl should be friendly when last action was Wait"
        );

        // After a Move, owl is NOT friendly.
        g.step(Action::Move(Dir::Right));
        let owl = g.find_creature(CreatureKind::Owl).unwrap();
        assert!(
            !g.is_friendly(owl),
            "owl should be hostile when mouse is moving"
        );
    }

    #[test]
    fn dog_friend_rule_is_explicit() {
        let g = game_with([
            "###################",
            "#M....D############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let dog = g.find_creature(CreatureKind::Dog).unwrap();
        assert!(!g.is_friendly(dog), "dog should be hostile without shield");

        // Give shield via map pickup
        let mut g2 = game_with([
            "###################",
            "#MS...D############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        g2.step(Action::Move(Dir::Right)); // pick up shield
        let dog = g2.find_creature(CreatureKind::Dog).unwrap();
        assert!(
            g2.is_friendly(dog),
            "dog should be friendly when shield is active"
        );
    }

    #[test]
    fn snake_patrols_and_is_dangerous() {
        // Snake in a horizontal corridor, patrols back and forth.
        let mut g = game_with([
            "###################",
            "#M..N......########",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let s0 = g.find_creature(CreatureKind::Snake).unwrap().pos;
        // Snake moves every 2 ticks. Tick 1: timer 0->1 no move. Tick 2: moves.
        g.step(Action::Wait);
        let s1 = g.find_creature(CreatureKind::Snake).unwrap().pos;
        assert_eq!(s1, s0, "snake should not move on first tick (slow)");
        g.step(Action::Wait);
        let s2 = g.find_creature(CreatureKind::Snake).unwrap().pos;
        assert_ne!(s2, s0, "snake should move on second tick");

        // Dangerous on contact: snake facing right moves into mouse on its move tick.
        // (A crumb is included so the level is not already-won.)
        let mut g2 = game_with([
            "###################",
            "#NM.###############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let lives0 = g2.lives();
        // Tick 1: snake timer 0->1, no move. Tick 2: snake moves right into mouse.
        g2.step(Action::Wait);
        g2.step(Action::Wait);
        assert!(
            g2.lives() < lives0
                || has_event(&g2, |e| {
                    matches!(
                        e,
                        Event::HitBy {
                            kind: CreatureKind::Snake,
                            ..
                        }
                    )
                }),
            "snake should harm mouse on contact"
        );
    }

    #[test]
    fn hawk_swoops_when_aligned() {
        // Hawk on same row as mouse with clear line - should swoop toward mouse.
        let mut g = game_with([
            "###################",
            "#M......H##########",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let h0 = g.find_creature(CreatureKind::Hawk).unwrap().pos;
        g.step(Action::Wait);
        let h1 = g.find_creature(CreatureKind::Hawk).unwrap().pos;
        // Hawk should have swooped left toward mouse (moved 2 steps)
        assert!(h1.c < h0.c, "hawk should swoop toward aligned mouse");
        let dist_moved = h0.c - h1.c;
        assert!(dist_moved >= 1, "hawk should move when swooping");
    }

    #[test]
    fn squirrel_relocates_crumb() {
        // Squirrel next to a crumb; it should move to crumb and relocate it.
        let mut g = game_with([
            "###################",
            "#M...Q.############",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
            "###################",
        ]);
        let crumbs_before = g.crumbs_remaining();
        // Squirrel moves every 2 ticks.
        g.step(Action::Wait); // timer tick
        g.step(Action::Wait); // actual move
        let crumbs_after = g.crumbs_remaining();
        // Squirrel relocates (moves crumb) but does not consume it: count stays same.
        assert_eq!(
            crumbs_before, crumbs_after,
            "squirrel should not consume crumbs"
        );
        // Squirrel should have moved.
        let sq = g.find_creature(CreatureKind::Squirrel).unwrap();
        assert_ne!(sq.pos, Pos::new(1, 5), "squirrel should have moved");
    }

    #[test]
    fn deterministic_replay() {
        extern crate alloc;
        use alloc::vec::Vec;

        let script = [
            Action::Move(Dir::Right),
            Action::Move(Dir::Right),
            Action::Move(Dir::Down),
            Action::Move(Dir::Left),
            Action::Wait,
            Action::Move(Dir::Up),
        ];
        let mut g1 = Game::new();
        let mut g2 = Game::new();
        for &a in &script {
            g1.step(a);
            g2.step(a);
        }
        assert_eq!(g1.score(), g2.score());
        assert_eq!(g1.lives(), g2.lives());
        assert_eq!(g1.mouse(), g2.mouse());
        assert_eq!(g1.tick_count(), g2.tick_count());
        assert_eq!(g1.crumbs_remaining(), g2.crumbs_remaining());
        assert_eq!(g1.status(), g2.status());
        let c1: Vec<(CreatureKind, Pos, u8, u8)> = g1
            .creatures()
            .map(|c| (c.kind, c.pos, c.scared, c.respawn))
            .collect();
        let c2: Vec<(CreatureKind, Pos, u8, u8)> = g2
            .creatures()
            .map(|c| (c.kind, c.pos, c.scared, c.respawn))
            .collect();
        assert_eq!(c1, c2, "creature state must be deterministic");
    }
}
