//! Milo as pixel art, put together from parts. Ported from Milo's own `sprite.ts`.
//!
//! Letters are colours: g body, d shade, l belly, s spikes, e eye, w glint,
//! c cheek, m mouth, y yellow, b glass, B water, p paper, k ink, t and T metal,
//! r and R red, n wood, q violet.

/// Size of a drawing in art pixels, and frames in one loop.
pub const WIDTH: usize = 32;
pub const HEIGHT: usize = 30;
pub const FRAMES: usize = 8;
/// The frame that says most about a move when nothing may be animated.
pub const STILL: usize = 1;
/// Room above his head for hats and jumps.
const SKY: i32 = 4;

pub type Part = &'static [&'static str];

const HEAD: Part = &[
    "....gggggggg..",
    "..ggggggggggg.",
    ".gggggggggggg.",
    ".ggggggggggggg",
    ".ggggggggggggg",
    ".ggggggggggdgg",
    ".ggggggggggggg",
    ".gggggggllllll",
    "..ggggglllll..",
];
const HEAD_OPEN: Part = &[
    "....gggggggg..",
    "..ggggggggggg.",
    ".gggggggggggg.",
    ".ggggggggggggg",
    ".ggggggggggggg",
    ".ggggggggggdgg",
    ".ggggggggggggg",
    ".ggggggmmmmmm.",
    ".gggggmmmmmm..",
    "..gggglllllll.",
];
const BODY: Part =
    &["..gggggggl.", ".ggggggglll", ".gggggggllll", "gggggggglll.", "gggggggglll.", "gggggggglll.", ".dggggggll.."];
const TAIL: Part = &["g......", "gg.....", "ggg....", ".ggggg.", "..gggggg", "...ddggg", "....dddd"];
const TAIL_UP: Part = &["gg.....", "ggg....", ".ggg...", ".gggg..", "..gggggg", "...ddggg", "....dddd"];
const LEG: Part = &["dggg", "dggg", "dgggg"];
const LEG_B: Part = &["dddd", "dddd", "ddddd"];
const ARM: Part = &["ggg", "ddgg"];
const ARM_UP: Part = &["..gg", "gggd", "dd.."];
const SPIKES: Part = &["....ss", "...s..", "......", ".ss...", "..s...", "......", ".ss...", "..s..."];
const GLASS: Part = &[".ttt..", "tbbbt.", "tbwbt.", "tbbbt.", ".tttt.", "....TT", ".....T"];
const PAPER: Part = &["pppppp", "pkkkkp", "pppppp", "pkkkpp", "pppppp"];
const CLIP: Part = &["..kk..", "pppppp", "pkkkkp", "pppppp", "pkkkpp", "pppppp"];
const WRENCH: Part = &["t.t.", "ttt.", ".t..", ".t..", ".t.."];
const BANG: Part = &["yy", "yy", "yy", "..", "yy"];
const Z: Part = &["wwww", "..w.", ".w..", "wwww"];
const ZS: Part = &["www", ".w.", "www"];
const SPARK: Part = &[".y.", "yyy", ".y."];
const SPARK_S: Part = &["y"];
const LAPTOP: Part = &["......tt", ".....tb.", ".....tb.", "....tb..", "....tb..", "ttttt..."];
const PAD: Part = &["pppppp", "pkkkkp", "pppppp", "pkkkpp", "pppppp", "pkkppp", "pppppp"];
const PENCIL: Part = &["...R", "..y.", ".y..", "k..."];
const PLANE: Part = &["p.....", "ppp...", ".ppppp", "..ptt.", "..p..."];
const MUG: Part = &["pppp.", "prrpp", "pppp.", "pppp."];
const BOOK: Part = &[".rrrr.rrrr.", "rpppprppppr", "rpkkprpkkpr", "rpppprppppr", "rrrrrrrrrrr"];
const BROOM: Part = &["...n", "...n", "...n", "..n.", "..n.", ".yyy", "yyyy", "y.yy"];
const HEART: Part = &["r.r", "rrr", ".r."];
const NOTE: Part = &[".yy", ".y.", ".y.", "yy."];
const WHAT: Part = &["yyy.", "...y", ".yy.", "....", ".y.."];
const PUDDLE: Part = &[".BBBBB.", "BBwBBBB"];

/// What he may wear.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Cap,
    Party,
    Headphones,
    Nightcap,
    Shades,
    Glasses,
    Beret,
    Detective,
    Chef,
    Crown,
    Graduate,
    Scarf,
    Bow,
    Flower,
    Helmet,
}

impl Look {
    /// Where it sits, from the left end and the top of his head, and its picture.
    fn worn(self) -> (i32, i32, Part) {
        match self {
            Look::Cap => (2, -2, &["..rrrrrr....", ".rrrrrrrr...", ".rrrrrrrrr..", ".RRRRRRRRRRR"]),
            Look::Party => (4, -5, &["...y...", "...q...", "..qyq..", "..qqq..", ".yqqqy.", ".qqyqq."]),
            Look::Headphones => (
                1,
                -1,
                &[
                    "....kkkkkk...",
                    "..kk......kk.",
                    "..k..........",
                    ".rr..........",
                    ".rrr.........",
                    ".rrr.........",
                    ".rr..........",
                ],
            ),
            Look::Nightcap => (
                -2,
                -2,
                &[
                    "....bbbbbbb...",
                    "..bbbbbbbbbbb.",
                    ".bbbbbbbbbbbbb",
                    "bbb.pppppppppp",
                    "bb............",
                    "ww............",
                    "ww............",
                ],
            ),
            Look::Shades => (5, 3, &["kkkkkkkkk", "..kwkkkw.", "..kkk.kk."]),
            Look::Glasses => (5, 2, &["...TTTT", "TTTT..T", "..T...T", "..T...T", "...TTT."]),
            Look::Beret => (1, -2, &[".....q......", ".qqqqqqqqq..", "qqqqqqqqqqq.", "..qqqqqqqq.."]),
            Look::Detective => (1, -3, &[".....RR.....", "...nnnnnn...", "..nnRnnRnnn.", ".nnnnnnnnnn.", "nnn.nnnn.nnn"]),
            Look::Chef => (3, -5, &[".ppp.ppp.", "ppppppppp", "ppppppppp", ".ppppppp.", ".tpptppt.", ".ppppppp."]),
            Look::Crown => (4, -3, &["y..y..y", "yy.y.yy", "yyryryy", "yyyyyyy"]),
            Look::Graduate => (1, -3, &[".....kkk.....", "..kkkkkkkkk..", "kkkkkkkkkkkkk", "...kkkkkk..y.", "...........y."]),
            Look::Scarf => (1, 8, &[".rrrrrrr", "rrRrrRrr", ".rr.....", ".rR.....", ".rr....."]),
            Look::Bow => (7, 9, &["r..r", "rrrr", "r..r"]),
            Look::Flower => (3, -1, &[".r.r", "rryr", ".r.r"]),
            Look::Helmet => (1, -2, &["....yyyy....", "..yyyyyyyy..", ".yyyyyyyyyy.", "yyyyyyyyyyyy"]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Idle,
    Typing,
    Walk,
    Jump,
    Think,
    Run,
    Deliver,
    Talk,
    Plan,
    Build,
    Test,
    Ask,
    Yay,
    Sleep,
    Laptop,
    Write,
    Cry,
    Dance,
    Wave,
    Salute,
    Plane,
    Coffee,
    Read,
    Sweep,
    Love,
    Sing,
    Juggle,
    Dizzy,
    Shock,
    Puzzled,
    Stretch,
}

#[cfg(test)]
pub const MOVES: [Move; 29] = [
    Move::Idle,
    Move::Typing,
    Move::Think,
    Move::Run,
    Move::Deliver,
    Move::Talk,
    Move::Plan,
    Move::Build,
    Move::Test,
    Move::Ask,
    Move::Yay,
    Move::Sleep,
    Move::Laptop,
    Move::Write,
    Move::Cry,
    Move::Dance,
    Move::Wave,
    Move::Salute,
    Move::Plane,
    Move::Coffee,
    Move::Read,
    Move::Sweep,
    Move::Love,
    Move::Sing,
    Move::Juggle,
    Move::Dizzy,
    Move::Shock,
    Move::Puzzled,
    Move::Stretch,
];
#[derive(Clone, Copy, PartialEq)]
enum Eye {
    Open,
    Up,
    Down,
    Closed,
    Happy,
    Sad,
    Wide,
}

pub struct Grid(pub [[u8; WIDTH]; HEIGHT]);

impl Grid {
    fn put(&mut self, part: &[&str], x: i32, y: i32) {
        for (j, row) in part.iter().enumerate() {
            for (i, c) in row.bytes().enumerate() {
                let (px, py) = (x + i as i32, y + SKY + j as i32);
                if c != b'.' && (0..WIDTH as i32).contains(&px) && (0..HEIGHT as i32).contains(&py) {
                    self.0[py as usize][px as usize] = c;
                }
            }
        }
    }
}

/// One frame of a move, in whatever he wears.
pub fn pose(action: Move, frame: usize, look: Option<Look>) -> Grid {
    use Move::*;
    let f = frame % FRAMES;
    let n = f as i32;
    let early = f % 4 < 2;
    let first = f < 4;
    let mut g = Grid([[b'.'; WIDTH]; HEIGHT]);

    let mut bob = if first { 0 } else { 1 };
    let mut lift = 0;
    let mut side = 0;
    let mut mouth = false;
    let mut eye = Eye::Open;
    let mut tail_up = false;
    let mut arm_up = false;
    let mut legs = [(0, 0), (0, 0)];
    let half = if early { 0 } else { 1 };

    match action {
        Idle if f == 6 => eye = Eye::Closed,
        Idle | Salute | Plan | Build | Test => {}
        Typing => bob = half,
        Walk => {
            bob = (f % 4 == 1) as i32;
            tail_up = first;
            legs = [
                [(1, 0), (1, 0), (0, 0), (-1, 0), (-1, 0), (-1, -1), (0, -1), (1, -1)][f],
                [(-1, 0), (-1, -1), (0, -1), (1, -1), (1, 0), (1, 0), (0, 0), (-1, 0)][f],
            ];
        }
        Jump => {
            (bob, tail_up, arm_up, mouth, eye) = (0, true, true, true, Eye::Happy);
            legs = [(1, -1), (-1, -1)];
        }
        Think => eye = Eye::Up,
        Run | Deliver => {
            bob = 0;
            lift = [0, 1, 2, 1, 0, 1, 2, 1][f];
            tail_up = !early;
            legs = [
                [(2, 0), (1, 0), (-1, 0), (-2, -1), (-2, -1), (-1, 0), (1, 0), (2, 0)][f],
                [(-2, -1), (-1, 0), (1, 0), (2, 0), (2, 0), (1, 0), (-1, 0), (-2, -1)][f],
            ];
            arm_up = action == Deliver;
        }
        Talk => (mouth, arm_up) = (early, true),
        Yay => {
            lift = [0, 2, 4, 5, 4, 2, 0, 0][f];
            bob = (f == 7) as i32;
            (eye, mouth, arm_up, tail_up) = (Eye::Happy, true, true, lift > 0);
        }
        Sleep => (eye, bob) = (Eye::Closed, if first { 1 } else { 2 }),
        Ask => (arm_up, tail_up) = (true, !first),
        Laptop => (bob, eye) = (half, Eye::Down),
        Write => eye = Eye::Down,
        Read => eye = if f == 6 { Eye::Closed } else { Eye::Down },
        Cry => (eye, bob, mouth) = (Eye::Sad, 1 + half, f % 4 == 1),
        Dance => {
            (side, bob, eye) = (if first { -1 } else { 1 }, half, Eye::Happy);
            (arm_up, tail_up) = (first, !first);
            legs = if first { [(0, 0), (1, -1)] } else { [(-1, -1), (0, 0)] };
        }
        Wave => (arm_up, mouth, eye) = (true, f > 3, if f > 5 { Eye::Happy } else { Eye::Open }),
        Plane => (arm_up, eye) = (f < 3, if f < 3 { Eye::Open } else { Eye::Up }),
        Coffee => eye = if f > 4 { Eye::Closed } else { Eye::Open },
        Sweep => side = half,
        Love => eye = Eye::Happy,
        Sing => (eye, mouth, arm_up) = (Eye::Happy, early, true),
        Juggle => (eye, arm_up) = (Eye::Up, early),
        Dizzy => (side, eye) = ([0, 1, 1, 0, 0, -1, -1, 0][f], Eye::Closed),
        Shock => {
            (lift, bob) = ([3, 4, 2, 0, 0, 0, 0, 0][f], 0);
            (eye, mouth, arm_up, tail_up) = (Eye::Wide, true, true, true);
        }
        Puzzled => eye = if f < 5 { Eye::Up } else { Eye::Open },
        Stretch => {
            bob = [0, 0, -1, -1, -1, -1, 0, 1][f];
            (eye, mouth, tail_up) = (Eye::Closed, f > 1 && f < 6, true);
            arm_up = f > 0 && f < 7;
        }
    }

    let x = 9 + side;
    let y = 6 - lift;
    let head = y + bob;
    let chest = bob.clamp(0, 1);
    g.put(if tail_up { TAIL_UP } else { TAIL }, x - 6, y + 9);
    g.put(LEG_B, x + 6 + legs[1].0, y + 16 + legs[1].1);
    g.put(LEG, x + 1 + legs[0].0, y + 16 + legs[0].1);
    g.put(BODY, x, y + 9 + chest);
    g.put(SPIKES, x - 1, head);
    g.put(&["ss", ".s"], x - 1, y + 10 + chest);
    g.put(if mouth { HEAD_OPEN } else { HEAD }, x + 1, head);
    g.put(&["cc"], x + 6, head + 6);
    match eye {
        Eye::Open => g.put(&["we", "ee", "ee"], x + 8, head + 3),
        Eye::Up => g.put(&["we", "ee"], x + 9, head + 2),
        Eye::Closed => g.put(&["ee"], x + 8, head + 5),
        Eye::Happy => g.put(&[".e.", "e.e"], x + 7, head + 4),
        Eye::Down => g.put(&[".ee", ".ew"], x + 7, head + 4),
        Eye::Sad => g.put(&[".eee", "ew.."], x + 7, head + 3),
        Eye::Wide => g.put(&["www", "wew", "www"], x + 8, head + 2),
    }
    if let Some(look) = look {
        let (dx, dy, part) = look.worn();
        g.put(part, x + 1 + dx, head + dy);
    }

    let arm = if arm_up { ARM_UP } else { ARM };
    match action {
        Salute => g.put(&["ddd..", "..dd.", "...dd", "...dd", "..dd."], x + 10, head + 2),
        Laptop | Coffee | Read => g.put(arm, x + 9, y + 11 + (action == Laptop && !early) as i32),
        Wave if early => g.put(&["....gg", "...ggd", "..ggd.", "gggd.."], x + 12, y + 6),
        Wave => g.put(&["...gg.", "...gg.", "..ggd.", "gggd.."], x + 12, y + 6),
        Sleep => {}
        _ => g.put(arm, x + 9, y + 11 + chest - arm_up as i32),
    }

    match action {
        Deliver => g.put(PAPER, x + 12, y + 8 - half),
        Build => {
            if look.is_none() {
                g.put(Look::Helmet.worn().2, x + 2, head - 2);
            }
            g.put(WRENCH, x + 12, y + if early { 7 } else { 9 });
        }
        Plan => g.put(CLIP, x + 12, y + 9),
        Test => g.put(GLASS, x + 13, y + if first { 8 } else { 7 }),
        Think => {
            for i in 0..[1, 1, 2, 2, 3, 3, 3, 3][f] {
                g.put(&["ww", "ww"], x + 13 + i * 3, 2);
            }
        }
        Ask => g.put(BANG, x + 17, if first { 1 } else { 2 }),
        Sleep => {
            if f > 1 {
                g.put(ZS, x + 15, 4);
            }
            if f > 4 {
                g.put(Z, x + 18, 0);
            }
        }
        Yay => {
            g.put(SPARK, 2, 3 + n % 3);
            g.put(SPARK, 27, 2 + (n + 1) % 3);
            g.put(SPARK_S, 6, 1);
            g.put(SPARK_S, 28, 8);
        }
        Laptop => {
            g.put(LAPTOP, 21, 11);
            let table = ["nnnnnnnn", "nnnnnnnn", ".n....n.", ".n....n.", ".n....n.", ".n....n.", ".n....n."];
            g.put(&table, 21, 17);
        }
        Write => {
            g.put(PAD, x + 13, 10);
            g.put(PENCIL, x + 14 + n % 4, if first { 9 } else { 11 });
        }
        Cry => {
            g.put(&["B", "B"], x + 7, head + 5 + n % 4);
            g.put(&["B", "B"], x + 11, head + 5 + (n + 2) % 4);
            g.put(&["B"], x + 14 + n % 3, head + 3 + n % 5);
            g.put(PUDDLE, x + 14, 22);
        }
        Dance | Sing => {
            g.put(NOTE, 26, 4 - n % 4);
            if f > 2 {
                g.put(NOTE, 3, 5 - n % 3);
            }
        }
        Plane if f < 3 => g.put(PLANE, x + 13, 7 - n % 2),
        Plane if f < 7 => g.put(PLANE, x + 12 + (n - 2) * 2, 6 - (n - 2) * 2),
        Coffee => {
            g.put(MUG, x + 12, if f > 4 { 9 } else { 11 });
            if f < 5 {
                let steam = [["w.", ".w", "w."], [".w", "w.", ".w"]][f % 2];
                g.put(&steam, x + 13, 7);
            }
        }
        Read => g.put(BOOK, x + 11, 11),
        Sweep => {
            g.put(BROOM, x + 11, 16);
            g.put(&["t.t", ".t."], 27 - n % 3, 22 - n % 2);
        }
        Love => {
            g.put(HEART, 24, 6 - n % 6);
            if f > 1 {
                g.put(HEART, 28, 9 - n);
            }
            if f > 3 {
                g.put(HEART, 3, 8 - n);
            }
        }
        Juggle => {
            let arc = [(0, 6), (1, 3), (2, 1), (4, 0), (6, 1), (7, 3), (8, 6), (4, 8)];
            for (i, ball) in [["rr", "rr"], ["yy", "yy"], ["qq", "qq"]].iter().enumerate() {
                let (dx, dy) = arc[(f + i * 3) % 8];
                g.put(ball, 21 + dx, 2 + dy);
            }
        }
        Dizzy => {
            let ring = [(0, 0), (4, -1), (8, -1), (12, 0), (12, 1), (8, 2), (4, 2), (0, 1)];
            for i in [0, 3, 5] {
                let (dx, dy) = ring[(f + i) % 8];
                g.put(SPARK, x + 1 + dx, head - 4 + dy);
            }
        }
        Shock => g.put(BANG, x + 17, 2),
        Puzzled => g.put(WHAT, x + 16, if first { 2 } else { 3 }),
        _ => {}
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_draws_a_dinosaur() {
        for action in MOVES {
            for frame in 0..FRAMES {
                let grid = pose(action, frame, Some(Look::Cap));
                let body = grid.0.iter().flatten().filter(|c| **c == b'g').count();
                assert!(body > 100, "{action:?} {frame} has {body}");
                // Only letters that have a colour.
                assert!(grid.0.iter().flatten().all(|c| b".gdlsewcmybBpktTrRnq".contains(c)));
            }
        }
    }
}
