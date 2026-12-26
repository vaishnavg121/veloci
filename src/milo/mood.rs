//! What Milo does about what happens in the terminal. The acts and their rules
//! come from Milo's own `reactions.ts`; what sets them off is new.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::time::{Duration, Instant};

use super::sprite::{Look, Move};

pub type Act = (Move, Option<Look>);

const fn act(m: Move) -> Act {
    (m, None)
}
const fn worn(m: Move, look: Look) -> Act {
    (m, Some(look))
}

/// What goes on for a while. He changes what he does about it now and then.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Lasting {
    Idle,
    Running,
    Building,
    Testing,
    Fetching,
    Reading,
    Agent,
    Remote,
    Asking,
    Sleeping,
}

/// What happens in one moment.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Short {
    Typing,
    /// You stopped in the middle of a line.
    Pausing,
    Erase,
    Wondering,
    Paste,
    Send,
    Done,
    Failed,
    Stopped,
    Hello,
    Goodbye,
    Awake,
    Alone,
    Petted,
    Dizzy,
    Bell,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Cue {
    Lasting(Lasting),
    Short(Short),
}

fn acts(cue: Cue) -> &'static [Act] {
    use Look::*;
    use Move::*;
    match cue {
        Cue::Lasting(lasting) => match lasting {
            Lasting::Idle => const { &[act(Idle)] },
            Lasting::Running => {
                const { &[act(Run), worn(Run, Cap), worn(Sing, Headphones), worn(Run, Scarf), act(Juggle), act(Coffee)] }
            }
            Lasting::Building => {
                const {
                    &[
                        act(Build),
                        act(Laptop),
                        worn(Laptop, Headphones),
                        worn(Build, Cap),
                        worn(Laptop, Glasses),
                        worn(Write, Helmet),
                    ]
                }
            }
            Lasting::Testing => const { &[act(Test), worn(Test, Detective), worn(Test, Glasses), worn(Write, Detective)] },
            Lasting::Fetching => const { &[act(Deliver), worn(Deliver, Cap), worn(Run, Helmet), worn(Deliver, Chef)] },
            Lasting::Reading => {
                const { &[act(Read), worn(Plan, Glasses), worn(Read, Glasses), worn(Read, Detective), act(Coffee)] }
            }
            Lasting::Agent => {
                const {
                    &[
                        act(Think),
                        worn(Think, Graduate),
                        worn(Read, Glasses),
                        act(Coffee),
                        worn(Think, Beret),
                        act(Puzzled),
                        worn(Laptop, Headphones),
                    ]
                }
            }
            Lasting::Remote => const { &[act(Talk), worn(Talk, Bow), act(Wave), worn(Talk, Glasses)] },
            Lasting::Asking => const { &[act(Ask), act(Wave), worn(Ask, Bow), act(Puzzled), worn(Wave, Cap)] },
            Lasting::Sleeping => const { &[act(Sleep), worn(Sleep, Nightcap), worn(Sleep, Nightcap), worn(Sleep, Scarf)] },
        },
        Cue::Short(short) => match short {
            Short::Typing => {
                const {
                    &[
                        act(Laptop),
                        act(Typing),
                        act(Write),
                        worn(Laptop, Cap),
                        worn(Laptop, Headphones),
                        worn(Write, Beret),
                        worn(Laptop, Glasses),
                        worn(Typing, Shades),
                        worn(Laptop, Chef),
                    ]
                }
            }
            Short::Pausing => {
                const {
                    &[
                        act(Think),
                        act(Puzzled),
                        act(Coffee),
                        act(Stretch),
                        worn(Think, Graduate),
                        worn(Idle, Shades),
                        act(Wave),
                        worn(Read, Glasses),
                    ]
                }
            }
            Short::Erase => const { &[act(Sweep), act(Shock), worn(Sweep, Cap), act(Puzzled)] },
            Short::Wondering => const { &[act(Puzzled), worn(Puzzled, Detective), worn(Think, Graduate)] },
            Short::Paste => const { &[act(Read), worn(Read, Glasses), worn(Test, Detective), act(Shock)] },
            Short::Send => {
                const {
                    &[
                        act(Plane),
                        worn(Salute, Helmet),
                        worn(Run, Cap),
                        worn(Plane, Shades),
                        act(Deliver),
                        act(Wave),
                        worn(Salute, Cap),
                        worn(Run, Scarf),
                    ]
                }
            }
            Short::Done => {
                const {
                    &[
                        act(Yay),
                        act(Dance),
                        act(Love),
                        worn(Yay, Party),
                        worn(Dance, Headphones),
                        worn(Sing, Bow),
                        worn(Juggle, Party),
                        worn(Yay, Crown),
                        worn(Dance, Shades),
                        worn(Love, Flower),
                    ]
                }
            }
            Short::Failed => const { &[act(Cry), worn(Cry, Scarf), act(Dizzy), act(Shock), worn(Cry, Cap)] },
            Short::Stopped => const { &[act(Salute), act(Coffee), act(Puzzled), act(Sweep)] },
            Short::Hello => const { &[act(Wave), worn(Wave, Cap), worn(Wave, Bow), worn(Talk, Flower), worn(Salute, Crown)] },
            Short::Goodbye => const { &[act(Wave), act(Salute), worn(Salute, Cap)] },
            Short::Awake => const { &[act(Stretch), worn(Stretch, Nightcap), act(Coffee)] },
            Short::Alone => {
                const {
                    &[
                        act(Stretch),
                        act(Coffee),
                        act(Read),
                        act(Juggle),
                        worn(Dance, Headphones),
                        act(Sing),
                        act(Sweep),
                        worn(Wave, Flower),
                        worn(Write, Beret),
                        worn(Read, Glasses),
                        worn(Idle, Shades),
                    ]
                }
            }
            Short::Petted => const { &[act(Love), worn(Love, Flower), act(Yay), worn(Wave, Party), act(Dance)] },
            Short::Dizzy => const { &[act(Dizzy)] },
            Short::Bell => const { &[act(Shock), act(Ask)] },
        },
    }
}

impl Short {
    fn lasts(self) -> Duration {
        Duration::from_millis(match self {
            Short::Typing => 1100,
            Short::Erase | Short::Wondering => 1500,
            Short::Awake => 1700,
            Short::Paste | Short::Send | Short::Stopped | Short::Petted | Short::Bell | Short::Goodbye => 1900,
            Short::Hello | Short::Dizzy => 2200,
            Short::Done => 2600,
            Short::Alone => 3400,
            Short::Pausing => 3200,
            Short::Failed => 3600,
        })
    }
}

/// Whether a command is a job that will be done at some point. Other shells,
/// calculators and the like wait for you instead.
pub fn is_job(command: &str) -> bool {
    if matches!(part_for(command), Lasting::Agent | Lasting::Remote | Lasting::Reading) {
        return false;
    }
    const TALKERS: [&str; 16] = [
        "bash",
        "zsh",
        "fish",
        "sh",
        "nu",
        "cmd",
        "powershell",
        "pwsh",
        "python",
        "python3",
        "py",
        "ipython",
        "node",
        "irb",
        "ghci",
        "sqlite3",
    ];
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or("").to_lowercase();
    let program = program.rsplit(['/', '\\']).next().unwrap_or("").trim_end_matches(".exe");
    // With a file or a command to run, they do have a job.
    !(TALKERS.contains(&program) && words.all(|word| word.starts_with('-')))
}

/// What a command is about, going by its words.
pub fn part_for(command: &str) -> Lasting {
    // `sudo`, `time` and settings like `A=1` come before the command itself.
    let mut words = command
        .split(|c: char| c.is_whitespace() || c == ';' || c == '|' || c == '&')
        .filter(|word| !word.is_empty())
        .skip_while(|word| matches!(*word, "sudo" | "time" | "npx" | "pnpx" | "bunx") || word.contains('='));
    let program = words.next().unwrap_or("").to_lowercase();
    let program = program.rsplit(['/', '\\']).next().unwrap_or("").trim_end_matches(".exe");
    let rest: Vec<String> = words.map(str::to_lowercase).collect();
    let says = |options: &[&str]| rest.iter().any(|word| word.split([':', '-', '_', '.']).any(|piece| options.contains(&piece)));

    match program {
        "claude" | "codex" | "opencode" | "gemini" | "aider" | "ollama" | "copilot" | "cursor" | "agy" => Lasting::Agent,
        "ssh" | "mosh" | "telnet" | "wsl" => Lasting::Remote,
        "cat" | "bat" | "less" | "more" | "man" | "type" | "get-content" | "gc" | "head" | "tail" | "grep" | "rg" | "help"
        | "get-help" | "vim" | "nvim" | "nano" | "vi" | "hx" | "fzf" | "find" | "tree" => Lasting::Reading,
        "curl" | "wget" | "winget" | "choco" | "scoop" | "apt" | "apt-get" | "brew" | "pip" | "pip3" | "uv" | "iwr"
        | "invoke-webrequest" => Lasting::Fetching,
        "pytest" | "jest" | "vitest" | "mypy" | "ruff" | "eslint" | "clippy" | "ctest" | "playwright" | "pester" | "tox" => {
            Lasting::Testing
        }
        "make" | "cmake" | "ninja" | "gcc" | "g++" | "clang" | "clang++" | "cl" | "rustc" | "tsc" | "vite" | "webpack"
        | "msbuild" | "gradle" | "mvn" | "javac" | "docker" | "docker-compose" => Lasting::Building,
        "git" if says(&["push", "pull", "clone", "fetch"]) => Lasting::Fetching,
        "git" => Lasting::Reading,
        _ if says(&["test", "tests", "check", "lint", "verify", "clippy", "typecheck"]) => Lasting::Testing,
        _ if says(&["build", "compile", "dist", "make", "bundle"]) => Lasting::Building,
        "npm" | "pnpm" | "yarn" | "bun" | "cargo" if says(&["install", "i", "add", "ci", "update", "fetch"]) => Lasting::Fetching,
        _ => Lasting::Running,
    }
}

/// Every variant comes up before one comes again, in a new order each time,
/// and never twice in a row.
#[derive(Default)]
struct Bags {
    left: HashMap<Cue, Vec<Act>>,
    last: HashMap<Cue, Act>,
}

impl Bags {
    fn pick(&mut self, cue: Cue) -> Act {
        let bag = self.left.entry(cue).or_default();
        if bag.is_empty() {
            *bag = acts(cue).to_vec();
            for i in (1..bag.len()).rev() {
                bag.swap(i, random() as usize % (i + 1));
            }
            if bag.len() > 1 && bag.last() == self.last.get(&cue) {
                bag.rotate_right(1);
            }
        }
        let next = bag.pop().unwrap_or(act(Move::Idle));
        self.last.insert(cue, next);
        next
    }
}

/// A random number. The standard library seeds its hash maps at random, which
/// is random enough to choose a hat.
pub fn random() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// How often he changes what he does while nothing changes around him.
const CHANGE: Duration = Duration::from_secs(11);
/// He falls asleep after this long.
const REST: Duration = Duration::from_secs(3 * 60);
/// A pause in typing after which he starts on something new.
const PAUSE: Duration = Duration::from_secs(6);
/// Someone who types for this long sees him change, too.
const LONG: Duration = Duration::from_secs(25);

pub struct Actor {
    bags: Bags,
    lasting: Lasting,
    part: Act,
    change_at: Instant,
    moment: Option<(Act, Short, Instant)>,
    /// A big moment isn't cut short by the next letter before this.
    hold_until: Instant,
    typing: Option<(Act, Instant, Instant)>,
    awake_since: Instant,
    pets: (u32, Instant),
}

impl Actor {
    pub fn new(now: Instant) -> Self {
        Self {
            bags: Bags::default(),
            lasting: Lasting::Idle,
            part: act(Move::Idle),
            change_at: now + CHANGE,
            moment: None,
            hold_until: now,
            typing: None,
            awake_since: now,
            pets: (0, now),
        }
    }

    pub fn react(&mut self, what: Short, now: Instant) {
        if !matches!(what, Short::Alone | Short::Awake) {
            self.wake(now);
        }
        let next = if what == Short::Typing {
            if now < self.hold_until {
                return;
            }
            let (next, since) = match self.typing {
                Some((next, since, last)) if now - last < PAUSE && now - since < LONG => (next, since),
                _ => (self.bags.pick(Cue::Short(what)), now),
            };
            self.typing = Some((next, since, now));
            next
        } else {
            self.hold_until = now + what.lasts().min(Duration::from_millis(1200));
            self.bags.pick(Cue::Short(what))
        };
        self.moment = Some((next, what, now + what.lasts()));
    }

    /// A click on him. Too many in a row make him dizzy.
    pub fn pet(&mut self, now: Instant) {
        let quick = now - self.pets.1 < Duration::from_millis(700);
        self.pets = (if quick { self.pets.0 + 1 } else { 1 }, now);
        self.react(if self.pets.0 >= 5 { Short::Dizzy } else { Short::Petted }, now);
    }

    /// Someone is there.
    pub fn wake(&mut self, now: Instant) {
        let slept = self.asleep(now);
        self.awake_since = now;
        if slept {
            self.react(Short::Awake, now);
        }
    }

    pub fn asleep(&self, now: Instant) -> bool {
        now - self.awake_since > REST
    }

    /// What he does right now. `lasting` is what goes on around him.
    pub fn act(&mut self, lasting: Lasting, now: Instant) -> Act {
        let lasting = if lasting == Lasting::Idle && self.asleep(now) { Lasting::Sleeping } else { lasting };
        if lasting != self.lasting {
            self.lasting = lasting;
            self.part = self.bags.pick(Cue::Lasting(lasting));
            self.change_at = now + CHANGE;
        } else if now >= self.change_at {
            self.change_at = now + CHANGE.mul_f32(0.8 + (random() % 100) as f32 / 100.0);
            if lasting == Lasting::Idle {
                self.react(Short::Alone, now);
            } else {
                self.part = self.bags.pick(Cue::Lasting(lasting));
            }
        }
        if let Some((_, what, until)) = self.moment
            && now >= until
        {
            self.moment = None;
            if what == Short::Typing && lasting == Lasting::Idle {
                self.moment = Some((self.bags.pick(Cue::Short(Short::Pausing)), Short::Pausing, now + Short::Pausing.lasts()));
            }
        }
        self.moment.map_or(self.part, |(act, ..)| act)
    }

    pub fn moment(&self) -> Option<Short> {
        self.moment.map(|(_, what, _)| what)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_understood() {
        for (command, part) in [
            ("cargo build --release", Lasting::Building),
            ("cargo test", Lasting::Testing),
            ("npm run build", Lasting::Building),
            ("npm install", Lasting::Fetching),
            ("pnpm test:unit", Lasting::Testing),
            ("git push origin main", Lasting::Fetching),
            ("git log", Lasting::Reading),
            ("sudo apt install gcc", Lasting::Fetching),
            ("CI=1 pytest -q", Lasting::Testing),
            (r"C:\tools\claude.exe", Lasting::Agent),
            ("claude", Lasting::Agent),
            ("ssh pi@home", Lasting::Remote),
            ("python main.py", Lasting::Running),
            ("", Lasting::Running),
        ] {
            assert_eq!(part_for(command), part, "{command}");
        }
    }

    #[test]
    fn acts_never_repeat_in_a_row() {
        let mut bags = Bags::default();
        let mut last = None;
        for _ in 0..200 {
            let next = bags.pick(Cue::Short(Short::Done));
            assert_ne!(Some(next), last);
            last = Some(next);
        }
    }

    #[test]
    fn he_sleeps_and_wakes() {
        let start = Instant::now();
        let mut milo = Actor::new(start);
        let late = start + REST + Duration::from_secs(1);
        assert_eq!(milo.act(Lasting::Idle, late).0, Move::Sleep);
        milo.react(Short::Send, late);
        assert_eq!(milo.moment(), Some(Short::Send));
        assert!(!milo.asleep(late));
    }

    #[test]
    fn typing_does_not_cut_a_big_moment_short() {
        let now = Instant::now();
        let mut milo = Actor::new(now);
        milo.react(Short::Failed, now);
        milo.react(Short::Typing, now + Duration::from_millis(300));
        assert_eq!(milo.moment(), Some(Short::Failed));
        milo.react(Short::Typing, now + Duration::from_millis(1300));
        assert_eq!(milo.moment(), Some(Short::Typing));
    }

    #[test]
    fn some_programs_wait_for_you() {
        assert!(is_job("cargo build") && is_job("python train.py") && is_job("bash setup.sh"));
        assert!(!is_job("python") && !is_job("pwsh.exe -NoLogo") && !is_job("ssh pi") && !is_job("vim a.txt"));
    }
}
