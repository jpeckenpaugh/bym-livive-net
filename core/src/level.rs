//! Built-in demo level for Byte-Y-Mice.
//!
//! Legend:
//! `#` wall, `.` crumb, `o` bite-back cheese, `S` shield, `V` speed boost,
//! `J` jumpy boots, `M` mouse spawn, `C` cat, `D` dog, `Q` squirrel,
//! `N` snake, `H` hawk, `O` owl, space = empty floor.

use crate::{COLS, ROWS};

#[derive(Clone, Copy, Debug)]
pub struct LevelDef {
    pub rows: usize,
    pub cols: usize,
    pub map: [&'static str; ROWS],
}

/// Demo level (15x19) exercising all mechanics.
///
/// Contains: mouse, 1 cat, 1 dog, 1 squirrel, 1 snake, 1 hawk, 1 owl,
/// crumbs, 4 bite-back cheeses, 1 shield, 1 speed boost, 1 jumpy boots.
pub static DEMO_LEVEL: LevelDef = LevelDef {
    rows: ROWS,
    cols: COLS,
    map: [
        "###################", // 0
        "#M..#....o....#..C#", // 1
        "#.##.#.#####.#.##.#", // 2
        "#.#..#...#...#..#.#", // 3
        "#.o..#.S.#.V.#..o.#", // 4
        "#....#...D...#....#", // 5
        "#.####.#####.####.#", // 6
        "#......#Q#......H.#", // 7
        "#.####.#####.####.#", // 8
        "#....#...N...#....#", // 9
        "#.o..#.#.#.#.#..o.#", // 10
        "#.#..#...#...#..#J#", // 11
        "#.##.#.#####.#.##.#", // 12
        "#O..#....o....#...#", // 13
        "###################", // 14
    ],
};
