//! Icons, one letter for each art pixel. Made by `assets/tools/icons.py`.
//!
//! x main, o soft, a accent. On shell tiles: b tile, h its lit edge, d its
//! shaded edge, w the drawing.

pub type Art = &'static [&'static str];

#[rustfmt::skip]
pub const PLUS: Art = &[
    "...............",
    "...............",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    "..xxxxxxxxxxx..",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const DOWN: Art = &[
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
    "...x.......x...",
    "....x.....x....",
    ".....x...x.....",
    "......x.x......",
    ".......x.......",
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const UP: Art = &[
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
    ".......x.......",
    "......x.x......",
    ".....x...x.....",
    "....x.....x....",
    "...x.......x...",
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const LEFT: Art = &[
    "...............",
    "...............",
    "...............",
    ".........x.....",
    "........x......",
    ".......x.......",
    "......x........",
    ".....x.........",
    "......x........",
    ".......x.......",
    "........x......",
    ".........x.....",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const RIGHT: Art = &[
    "...............",
    "...............",
    "...............",
    ".....x.........",
    "......x........",
    ".......x.......",
    "........x......",
    ".........x.....",
    "........x......",
    ".......x.......",
    "......x........",
    ".....x.........",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const CLOSE: Art = &[
    "...............",
    "...............",
    "...............",
    "...x.......x...",
    "....x.....x....",
    ".....x...x.....",
    "......x.x......",
    ".......x.......",
    "......x.x......",
    ".....x...x.....",
    "....x.....x....",
    "...x.......x...",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const MINIMIZE: Art = &[
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
    "...xxxxxxxxx...",
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const MAXIMIZE: Art = &[
    "...............",
    "...............",
    "...............",
    "...xxxxxxxxx...",
    "...xooooooox...",
    "...x.......x...",
    "...x.......x...",
    "...x.......x...",
    "...x.......x...",
    "...x.......x...",
    "...x.......x...",
    "...xxxxxxxxx...",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const RESTORE: Art = &[
    "...............",
    "...............",
    ".....oooooooo..",
    ".....o......o..",
    ".....o......o..",
    "..xxxxxxxx..o..",
    "..x......x..o..",
    "..x......x..o..",
    "..x......x..o..",
    "..x......xooo..",
    "..x......x.....",
    "..x......x.....",
    "..xxxxxxxx.....",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const SEARCH: Art = &[
    "...............",
    "....xxx........",
    "..xx...xx......",
    "..x.aa..x......",
    ".x.a.....x.....",
    ".x.a.....x.....",
    ".x.......x.....",
    "..x.....x......",
    "..xx...xx......",
    "....xxx..xx....",
    "..........xx...",
    "...........xx..",
    "............xx.",
    ".............x.",
    "...............",
];

#[rustfmt::skip]
pub const SETTINGS: Art = &[
    "...............",
    "...............",
    ".........xxx...",
    ".ooooooooxxxoo.",
    ".........xxx...",
    "...............",
    "....aaa........",
    ".oooaaaooooooo.",
    "....aaa........",
    "...............",
    "........xxx....",
    ".oooooooxxxooo.",
    "........xxx....",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const LAUNCHER: Art = &[
    "...............",
    "...............",
    "..xxxxxxxxxxx..",
    ".x...........x.",
    ".x...........x.",
    ".x..a........x.",
    ".x...a.......x.",
    ".x....a......x.",
    ".x...a.......x.",
    ".x..a...aaa..x.",
    ".x...........x.",
    ".x...........x.",
    "..xxxxxxxxxxx..",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const SPLIT_RIGHT: Art = &[
    "...............",
    "...............",
    ".xxxxxxxxxxxxx.",
    ".x...........x.",
    ".x.oooo.aaaa.x.",
    ".x.oooo.aaaa.x.",
    ".x.oooo.aaaa.x.",
    ".x.oooo.aaaa.x.",
    ".x.oooo.aaaa.x.",
    ".x.oooo.aaaa.x.",
    ".x.oooo.aaaa.x.",
    ".x...........x.",
    ".xxxxxxxxxxxxx.",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const SPLIT_DOWN: Art = &[
    "...............",
    "...............",
    ".xxxxxxxxxxxxx.",
    ".x...........x.",
    ".x.ooooooooo.x.",
    ".x.ooooooooo.x.",
    ".x.ooooooooo.x.",
    ".x...........x.",
    ".x.aaaaaaaaa.x.",
    ".x.aaaaaaaaa.x.",
    ".x.aaaaaaaaa.x.",
    ".x...........x.",
    ".xxxxxxxxxxxxx.",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const SCENERY: Art = &[
    "...............",
    "...............",
    ".xxxxxxxxxxxxx.",
    ".x...........x.",
    ".x.......aa..x.",
    ".x.......aa..x.",
    ".x....x......x.",
    ".x...xox.....x.",
    ".x..xooox.x..x.",
    ".x.xooooox.x.x.",
    ".xxooooooox.xx.",
    ".xooooooooo..x.",
    ".xxxxxxxxxxxxx.",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const SCENERY_OFF: Art = &[
    "...............",
    ".............x.",
    ".oooooooooooxo.",
    ".o.........x.o.",
    ".o........x..o.",
    ".o.......x...o.",
    ".o....o.x....o.",
    ".o...o.x.....o.",
    ".o..o.x.o....o.",
    ".o.o.x...o...o.",
    ".oo.x.....o..o.",
    ".o.x.........o.",
    ".oxooooooooooo.",
    ".x.............",
    "...............",
];

#[rustfmt::skip]
pub const SHIELD: Art = &[
    "...............",
    "......xxx......",
    "....xx...xx....",
    "..xx...a...xx..",
    "..x.aaaa....x..",
    "..x.aaaa....x..",
    "..x.aaaa....x..",
    "..x.aaaa....x..",
    "..x..aaa....x..",
    "...x..aa...x...",
    "....x.aa..x....",
    ".....x.a.x.....",
    "......x.x......",
    ".......x.......",
    "...............",
];

#[rustfmt::skip]
pub const FOLDER: Art = &[
    "...............",
    "...............",
    "...............",
    ".xxxxx.........",
    ".x....x........",
    ".xxxxxxxxxxxxx.",
    ".x...........x.",
    ".x.ooooooooo.x.",
    ".x.ooooooooo.x.",
    ".x.ooooooooo.x.",
    ".x.ooooooooo.x.",
    ".x...........x.",
    ".xxxxxxxxxxxxx.",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const PIN: Art = &[
    "...............",
    "....xxxxxxx....",
    "....xxxxxxx....",
    ".....aaaaa.....",
    ".....aaaaa.....",
    ".....aaaaa.....",
    ".....aaaaa.....",
    "...xxxxxxxxx...",
    "...xxxxxxxxx...",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    "...............",
];

#[rustfmt::skip]
pub const COPY: Art = &[
    "...............",
    ".ooooooooo.....",
    ".o.......o.....",
    ".o.......o.....",
    ".o.......o.....",
    ".o...xxxxxxxxx.",
    ".o...x.......x.",
    ".o...x.......x.",
    ".o...x..aaa..x.",
    ".oooox.......x.",
    ".....x..aaa..x.",
    ".....x.......x.",
    ".....x.......x.",
    ".....xxxxxxxxx.",
    "...............",
];

#[rustfmt::skip]
pub const PENCIL: Art = &[
    "...............",
    "...............",
    "..........a....",
    ".........a.a...",
    "........x.a.a..",
    ".......x.o.a...",
    "......x.o.x....",
    ".....x.o.x.....",
    "....x.o.x......",
    "...x.o.x.......",
    "...xo.x........",
    "..x.xx.........",
    "..xx...........",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const TRASH: Art = &[
    "...............",
    ".....xxxxx.....",
    ".....x...x.....",
    "..xxxxxxxxxxx..",
    "...x.......x...",
    "...x.......x...",
    "...x.o.o.o.x...",
    "...x.o.o.o.x...",
    "...x.o.o.o.x...",
    "...x.o.o.o.x...",
    "...x.o.o.o.x...",
    "...x.......x...",
    "...x.......x...",
    "...xxxxxxxxx...",
    "...............",
];

#[rustfmt::skip]
pub const EYE: Art = &[
    "...............",
    "...............",
    ".....xxxxx.....",
    "...xx.....xx...",
    "..x.........x..",
    "..x.........x..",
    "......aaa......",
    ".x....aaa....x.",
    "......aaa......",
    "..x.........x..",
    "..x.........x..",
    "...xx.....xx...",
    ".....xxxxx.....",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const EYE_OFF: Art = &[
    "...............",
    "...............",
    ".....ooooo..x..",
    "...oo.....ox...",
    "..o.......x.o..",
    "..o......x..o..",
    "........x......",
    ".......x.......",
    "......x........",
    "..o..x......o..",
    "..o.x.......o..",
    "...xo.....oo...",
    "..x..ooooo.....",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const CAST: Art = &[
    ".....ooooo.....",
    "...oo.....oo...",
    "..o.........o..",
    ".o....xxx....o.",
    "....xx...xx....",
    "....x.....x....",
    "......aaa......",
    "......aaa......",
    "......aaa......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    ".......x.......",
    "...............",
];

#[rustfmt::skip]
pub const HEART: Art = &[
    "...............",
    "...............",
    "...............",
    "..xxxxx.xxxxx..",
    ".xxxxxxxxxxxxx.",
    ".xxaaxxxxxxxxx.",
    ".xxaaxxxxxxxxx.",
    "..xxxxxxxxxxx..",
    "...xxxxxxxxx...",
    "....xxxxxxx....",
    ".....xxxxx.....",
    "......xxx......",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const REFRESH: Art = &[
    "...............",
    ".........aaaaa.",
    ".....x....aaaa.",
    "....x......aaa.",
    "...x........aa.",
    "..x.........xa.",
    "..x.........x..",
    "..x.........x..",
    "..x.........x..",
    "..x.........x..",
    "...x.......x...",
    "....x.....x....",
    ".....xxxxx.....",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const WINDOW: Art = &[
    "...............",
    "...............",
    ".xxxxxxxxxxxxx.",
    ".xoaoaooooooox.",
    ".xooooooooooox.",
    ".x...........x.",
    ".x...........x.",
    ".x...........x.",
    ".x...........x.",
    ".x...........x.",
    ".x...........x.",
    ".x...........x.",
    ".xxxxxxxxxxxxx.",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const BRANCH: Art = &[
    "...............",
    "...xxx.........",
    "...x.x...aaa...",
    "...xxx...a.a...",
    "....x....aaa...",
    "....x.....x....",
    "....x.....x....",
    "....x....xx....",
    "....x.xxx......",
    "....xx.........",
    "....x..........",
    "...xxx.........",
    "...x.x.........",
    "...xxx.........",
    "...............",
];

#[rustfmt::skip]
pub const CHECK: Art = &[
    "...............",
    "...............",
    "...............",
    "...............",
    "............x..",
    "...........xx..",
    "..........xx...",
    "..x......xx....",
    "..xx.....x.....",
    "...xx...xx.....",
    "....xx.xx......",
    ".....xxx.......",
    "......x........",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const CROSS: Art = &[
    "...............",
    "...............",
    "...............",
    "...xx......xx..",
    "....xx....xx...",
    ".....xx..xx....",
    "......xxxx.....",
    ".......xx......",
    "......xxxx.....",
    ".....xx..xx....",
    "....xx....xx...",
    "...xx......xx..",
    "...............",
    "...............",
    "...............",
];

#[rustfmt::skip]
pub const SPARK: Art = &[
    "...............",
    "......a........",
    "......a........",
    "......a........",
    "......a........",
    ".....xxx.......",
    ".aaaaxxxaaaa...",
    ".....xxx.......",
    "......a........",
    "......a........",
    "......a.....o..",
    "......a.....o..",
    "..........ooooo",
    "............o..",
    "............o..",
];

#[rustfmt::skip]
pub const POWERSHELL: Art = &[
    "..bhhhhhhhhhhhhhb..",
    ".hhbbbbbbbbbbbbbhh.",
    "bhbbbbbbbbbbbbbbbhb",
    "bbbbbbbbbbbbbbbbbbb",
    "bbbbwwbbbbbbbbbbbbb",
    "bbbbbwwbbbbbbbbbbbb",
    "bbbbbbwwbbbbbbbbbbb",
    "bbbbbbbwwbbbbbbbbbb",
    "bbbbbbbbwwbbbbbbbbb",
    "bbbbbbbwwbbbbbbbbbb",
    "bbbbbbwwbbbbbbbbbbb",
    "bbbbbwwbbbwwwwwbbbb",
    "bbbbwwbbbbwwwwwbbbb",
    "bbbbbbbbbbbbbbbbbbb",
    "ddddddddddddddddddd",
    ".ddddddddddddddddd.",
    "..bdddddddddddddb..",
];

#[rustfmt::skip]
pub const POWERSHELL_7: Art = &[
    "..bhhhhhhhhhhhhhb..",
    ".hhbbbbbbbbbbbbbhh.",
    "bhbbbbbbbbbbbbbbbhb",
    "bbbbbbbbbbbbbbbbbbb",
    "bbbwwbbbbbwwwwwwbbb",
    "bbbbwwbbbbwwwwwwbbb",
    "bbbbbwwbbbbbbbwwbbb",
    "bbbbbbwwbbbbbwwbbbb",
    "bbbbbbbwwbbbbwwbbbb",
    "bbbbbbwwbbbbwwbbbbb",
    "bbbbbwwbbbbbwwbbbbb",
    "bbbbwwbbbbbwwbbbbbb",
    "bbbwwbbbbbbwwbbbbbb",
    "bbbbbbbbbbbbbbbbbbb",
    "ddddddddddddddddddd",
    ".ddddddddddddddddd.",
    "..bdddddddddddddb..",
];

#[rustfmt::skip]
pub const PROMPT: Art = &[
    "..bhhhhhhhhhhhhhb..",
    ".hhbbbbbbbbbbbbbhh.",
    "bhbbbbbbbbbbbbbbbhb",
    "bbbbbbbbbbbbbbbbbbb",
    "bbbbbbbbbbbwwbbbbbb",
    "bbbbwwwbbbbbwwbbbbb",
    "bbbwbbbbbbbbwwbbbbb",
    "bbbwbbbbwwbbbwwbbbb",
    "bbbwbbbbwwbbbwwbbbb",
    "bbbwbbbbbbbbbbwwbbb",
    "bbbwbbbbwwbbbbwwbbb",
    "bbbbwwwbwwbbbbbwwbb",
    "bbbbbbbbbbbbbbbwwbb",
    "bbbbbbbbbbbbbbbbbbb",
    "ddddddddddddddddddd",
    ".ddddddddddddddddd.",
    "..bdddddddddddddb..",
];

#[rustfmt::skip]
pub const LINUX: Art = &[
    "..bhhhhhhhhhhhhhb..",
    ".hhbbbbbbbbbbbbbhh.",
    "bhbbbbbbbbbbbbbbbhb",
    "bbbbbbbbbbbbbbbbbbb",
    "bbbbbbbbbbbbbbbbbbb",
    "bbbbbbbbbbbbbbbbbbb",
    "bbbbbwbbbbbbbbbbbbb",
    "bbbbwwwbbbwbbbbbbbb",
    "bbbwwbwwbwwbbbbbbbb",
    "bbbwbbbwwwbbbbbbbbb",
    "bbbbbbbbwbbbbbbbbbb",
    "bbbbbbbbbbbwwwwwbbb",
    "bbbbbbbbbbbwwwwwbbb",
    "bbbbbbbbbbbbbbbbbbb",
    "ddddddddddddddddddd",
    ".ddddddddddddddddd.",
    "..bdddddddddddddb..",
];

#[rustfmt::skip]
pub const GIT: Art = &[
    "..bhhhhhhhhhhhhhb..",
    ".hhbbbbbbbbbbbbbhh.",
    "bhbbbbbbbbbbbbbbbhb",
    "bbbbbwwwbbbbbbbbbbb",
    "bbbbbwwwbbbbbbbbbbb",
    "bbbbbwwwbbbwwwbbbbb",
    "bbbbbbwbbbbwwwbbbbb",
    "bbbbbbwbbbbwwwbbbbb",
    "bbbbbbwbbbwwbbbbbbb",
    "bbbbbbwbwwbbbbbbbbb",
    "bbbbbbwwbbbbbbbbbbb",
    "bbbbbwwwbbbbbbbbbbb",
    "bbbbbwwwbbbbbbbbbbb",
    "bbbbbwwwbbbbbbbbbbb",
    "ddddddddddddddddddd",
    ".ddddddddddddddddd.",
    "..bdddddddddddddb..",
];

#[rustfmt::skip]
pub const TOOLS: Art = &[
    "..bhhhhhhhhhhhhhb..",
    ".hhbbbbbbbbbbbbbhh.",
    "bhbbbbbbbbbbbbbbbhb",
    "bbbbbbbbbbbbbbbbbbb",
    "bbbbbbwbbbwbwbbbbbb",
    "bbbbbwbbbbwbbwbbbbb",
    "bbbbwbbbbwbbbbwbbbb",
    "bbbwbbbbbwbbbbbwbbb",
    "bbwbbbbbbwbbbbbbwbb",
    "bbbwbbbbbwbbbbbwbbb",
    "bbbbwbbbwbbbbbwbbbb",
    "bbbbbwbbwbbbbwbbbbb",
    "bbbbbbwbwbbbwbbbbbb",
    "bbbbbbbbbbbbbbbbbbb",
    "ddddddddddddddddddd",
    ".ddddddddddddddddd.",
    "..bdddddddddddddb..",
];

#[rustfmt::skip]
pub const REMOTE: Art = &[
    "..bhhhhhhhhhhhhhb..",
    ".hhbbbbbbbbbbbbbhh.",
    "bhbbbbbwwwwwbbbbbhb",
    "bbbbbbwbwbwbwbbbbbb",
    "bbbbbwbbwbwbbwbbbbb",
    "bbbbwbbwbbbwbbwbbbb",
    "bbbwbbbwbbbwbbbwbbb",
    "bbbwbbbwbbbwbbbwbbb",
    "bbbwwwwwwwwwwwwwbbb",
    "bbbwbbbwbbbwbbbwbbb",
    "bbbwbbbwbbbwbbbwbbb",
    "bbbbwbbwbbbwbbwbbbb",
    "bbbbbwbbwbwbbwbbbbb",
    "bbbbbbwbwbwbwbbbbbb",
    "dddddddwwwwwddddddd",
    ".ddddddddddddddddd.",
    "..bdddddddddddddb..",
];

#[rustfmt::skip]
pub const OTHER: Art = &[
    "..bhhhhhhhhhhhhhb..",
    ".hhbbbbbbbbbbbbbhh.",
    "bhbbbbbbbbbbbbbbbhb",
    "bbbbbbbbbbbbbbbbbbb",
    "bbbbwwwwwwwwwwwbbbb",
    "bbbbwbbbbbbbbbwbbbb",
    "bbbbwbbbbbbbbbwbbbb",
    "bbbbwbwbbbbbbbwbbbb",
    "bbbbwbbwbbbbbbwbbbb",
    "bbbbwbbbwbbbbbwbbbb",
    "bbbbwbbbbwwwwbwbbbb",
    "bbbbwbbbbbbbbbwbbbb",
    "bbbbwwwwwwwwwwwbbbb",
    "bbbbbbbbbbbbbbbbbbb",
    "ddddddddddddddddddd",
    ".ddddddddddddddddd.",
    "..bdddddddddddddb..",
];
