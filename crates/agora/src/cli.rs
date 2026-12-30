//! The command line: its flags, the words after a command, and the checks a
//! command table drives. The table lives in `main.rs`, beside the functions it
//! names; this module only reads it.

use crate::Failure;
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

/// A flag, written `--name` on the command line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Flag {
    Plain,
    Ascii,
    Width,
    Version,
    Help,
    Json,
    Verify,
    AdoptLegacy,
    Public,
    Local,
    Matrix,
    Slides,
    Cube,
    Overview,
    Stills,
    Tabs,
    View,
    Spend,
    Output,
    Min,
    Tokens,
    Full,
    Advance,
    Since,
    Through,
    Policy,
    Waits,
    Allow,
    Base,
}

impl Flag {
    pub(crate) const ALL: [Flag; 29] = [
        Flag::Plain,
        Flag::Ascii,
        Flag::Width,
        Flag::Version,
        Flag::Help,
        Flag::Json,
        Flag::Verify,
        Flag::AdoptLegacy,
        Flag::Public,
        Flag::Local,
        Flag::Matrix,
        Flag::Slides,
        Flag::Cube,
        Flag::Overview,
        Flag::Stills,
        Flag::Tabs,
        Flag::View,
        Flag::Spend,
        Flag::Output,
        Flag::Min,
        Flag::Tokens,
        Flag::Full,
        Flag::Advance,
        Flag::Since,
        Flag::Through,
        Flag::Policy,
        Flag::Waits,
        Flag::Allow,
        Flag::Base,
    ];

    fn name(self) -> &'static str {
        match self {
            Flag::Plain => "plain",
            Flag::Ascii => "ascii",
            Flag::Width => "width",
            Flag::Version => "version",
            Flag::Help => "help",
            Flag::Json => "json",
            Flag::Verify => "verify",
            Flag::AdoptLegacy => "adopt-legacy",
            Flag::Public => "public",
            Flag::Local => "local",
            Flag::Matrix => "matrix",
            Flag::Slides => "slides",
            Flag::Tabs => "tabs",
            Flag::Cube => "cube",
            Flag::Overview => "overview",
            Flag::Stills => "stills",
            Flag::View => "view",
            Flag::Spend => "spend",
            Flag::Output => "output",
            Flag::Min => "min",
            Flag::Tokens => "tokens",
            Flag::Full => "full",
            Flag::Advance => "advance",
            Flag::Since => "since",
            Flag::Through => "through",
            Flag::Policy => "policy",
            Flag::Waits => "waits",
            Flag::Allow => "allow",
            Flag::Base => "base",
        }
    }

    fn short(c: char) -> Option<Flag> {
        match c {
            'o' => Some(Flag::Output),
            'V' => Some(Flag::Version),
            'h' => Some(Flag::Help),
            _ => None,
        }
    }

    /// Flags every command takes: the look of the output, help and version.
    pub(crate) fn global(self) -> bool {
        matches!(
            self,
            Flag::Plain | Flag::Ascii | Flag::Width | Flag::Version | Flag::Help
        )
    }
}

impl fmt::Display for Flag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "--{}", self.name())
    }
}

/// What a command takes after its name.
#[derive(Clone, Copy)]
pub(crate) enum Words {
    No,
    Any,
    /// At least one; the text says what is missing.
    Need(&'static str),
    /// Repository names from the configuration; none means all.
    Repos,
}

/// A check on the command line that runs before anything is read.
pub(crate) type Check = fn(&Args) -> Result<(), Failure>;

/// One row of the command table. `run` is whatever the caller runs it with.
pub(crate) struct Command<R> {
    pub(crate) name: &'static str,
    /// The flags it takes beyond the global ones.
    pub(crate) flags: &'static [Flag],
    pub(crate) words: Words,
    pub(crate) check: Option<Check>,
    pub(crate) run: R,
}

impl<R> Command<R> {
    pub(crate) const fn new(
        name: &'static str,
        flags: &'static [Flag],
        words: Words,
        run: R,
    ) -> Self {
        Self {
            name,
            flags,
            words,
            check: None,
            run,
        }
    }

    pub(crate) const fn with_check(mut self, check: Check) -> Self {
        self.check = Some(check);
        self
    }
}

/// Two flags that cannot go together, and why.
pub(crate) type Conflict = (Flag, Flag, &'static str);

/// What `brief` was asked for.
#[derive(Default)]
pub(crate) struct BriefOptions {
    pub(crate) since: Option<usize>,
    pub(crate) through: Option<usize>,
    pub(crate) full: bool,
    pub(crate) advance: bool,
}

/// The command line, read.
#[derive(Default)]
pub(crate) struct Args {
    pub(crate) command: Option<String>,
    /// What follows an outside command, passed on unread.
    pub(crate) rest: Vec<OsString>,
    pub(crate) names: Vec<String>,
    /// The flags given, in order.
    pub(crate) flags: Vec<Flag>,
    pub(crate) json: bool,
    pub(crate) verify: bool,
    pub(crate) adopt_legacy: bool,
    pub(crate) public: bool,
    pub(crate) plain: bool,
    pub(crate) ascii: bool,
    pub(crate) width: Option<usize>,
    pub(crate) output: Option<PathBuf>,
    pub(crate) min: Option<usize>,
    pub(crate) allow: Vec<PathBuf>,
    pub(crate) spend: bool,
    pub(crate) waits: bool,
    pub(crate) brief: BriefOptions,
    pub(crate) policy: agora_check::Policy,
    pub(crate) matrix: bool,
    pub(crate) slides: bool,
    pub(crate) tabs: bool,
    pub(crate) cube: bool,
    pub(crate) overview: bool,
    /// `draw --slides --stills DIR`: the folder with the pictures for the end of the deck.
    pub(crate) stills: Option<PathBuf>,
    /// `draw --cube --view SPEC`: the view's words, as given.
    pub(crate) view: Option<String>,
    pub(crate) tokens: Option<usize>,
    /// `touched --base REV`: the commit a change is read against.
    pub(crate) base: Option<String>,
    pub(crate) version: bool,
}

/// The row a command name points at. No name is the home view, the nameless
/// row; an empty name is no command.
pub(crate) fn lookup<'t, R>(table: &'t [Command<R>], name: Option<&str>) -> Option<&'t Command<R>> {
    match name {
        Some("") => None,
        name => table.iter().find(|c| c.name == name.unwrap_or("")),
    }
}

/// Reads the command line against the table: a flag the command does not take,
/// two flags in conflict or missing words are usage errors.
pub(crate) fn parse<R>(
    args: Vec<OsString>,
    table: &[Command<R>],
    conflicts: &[Conflict],
) -> Result<Args, Failure> {
    use lexopt::prelude::*;
    let usage = |e: lexopt::Error| Failure::Usage(e.to_string());
    let mut a = Args::default();
    let mut p = lexopt::Parser::from_args(args);
    while let Some(arg) = p.next().map_err(usage)? {
        let flag = match arg {
            Long(name) => Flag::ALL.into_iter().find(|f| f.name() == name),
            Short(c) => Flag::short(c),
            Value(v) if a.command.is_none() => {
                let v = v.string().map_err(usage)?;
                if lookup(table, Some(&v)).is_none() {
                    a.rest = p.raw_args().map_err(usage)?.collect();
                }
                a.command = Some(v);
                continue;
            }
            Value(v)
                if lookup(table, a.command.as_deref())
                    .is_some_and(|c| !matches!(c.words, Words::No)) =>
            {
                a.names.push(v.string().map_err(usage)?);
                continue;
            }
            Value(_) => None,
        };
        let Some(flag) = flag else {
            return Err(usage(arg.unexpected()));
        };
        a.flags.push(flag);
        set(&mut a, flag, &mut p)?;
    }
    check(&a, table, conflicts)?;
    Ok(a)
}

fn set(a: &mut Args, flag: Flag, p: &mut lexopt::Parser) -> Result<(), Failure> {
    use lexopt::ValueExt;
    let usage = |e: lexopt::Error| Failure::Usage(e.to_string());
    let number = |p: &mut lexopt::Parser| -> Result<usize, Failure> {
        p.value()
            .map_err(usage)?
            .parse()
            .map_err(|_| Failure::Usage(format!("{flag} needs a number")))
    };
    match flag {
        Flag::Plain => a.plain = true,
        Flag::Ascii => a.ascii = true,
        Flag::Version => a.version = true,
        Flag::Help => a.command = Some("help".into()),
        Flag::Json => a.json = true,
        Flag::Verify => a.verify = true,
        Flag::AdoptLegacy => a.adopt_legacy = true,
        Flag::Public => a.public = true,
        Flag::Local => {}
        Flag::Matrix => a.matrix = true,
        Flag::Slides => a.slides = true,
        Flag::Tabs => a.tabs = true,
        Flag::Cube => a.cube = true,
        Flag::Overview => a.overview = true,
        Flag::Stills => a.stills = Some(PathBuf::from(p.value().map_err(usage)?)),
        Flag::View => {
            a.view = Some(p.value().map_err(usage)?.string().map_err(usage)?);
        }
        Flag::Spend => a.spend = true,
        Flag::Full => a.brief.full = true,
        Flag::Advance => a.brief.advance = true,
        Flag::Waits => a.waits = true,
        Flag::Width => a.width = Some(number(p)?),
        Flag::Min => a.min = Some(number(p)?),
        Flag::Tokens => a.tokens = Some(number(p)?),
        Flag::Since => a.brief.since = Some(number(p)?),
        Flag::Through => a.brief.through = Some(number(p)?),
        Flag::Policy => {
            let text = p.value().map_err(usage)?.string().map_err(usage)?;
            a.policy = text
                .parse()
                .map_err(|message: &str| Failure::Usage(message.into()))?;
        }
        Flag::Base => {
            a.base = Some(p.value().map_err(usage)?.string().map_err(usage)?);
        }
        Flag::Allow => a.allow.push(PathBuf::from(p.value().map_err(usage)?)),
        Flag::Output => a.output = Some(PathBuf::from(p.value().map_err(usage)?)),
    }
    Ok(())
}

fn check<R>(a: &Args, table: &[Command<R>], conflicts: &[Conflict]) -> Result<(), Failure> {
    // Help and the version ignore the rest; an outside command reads its own.
    if a.version || a.command.as_deref() == Some("help") {
        return Ok(());
    }
    let Some(command) = lookup(table, a.command.as_deref()) else {
        return Ok(());
    };
    if let Some(&flag) = a
        .flags
        .iter()
        .find(|f| !f.global() && !command.flags.contains(f))
    {
        let owners: Vec<&str> = table
            .iter()
            .filter(|c| !c.name.is_empty() && c.flags.contains(&flag))
            .map(|c| c.name)
            .collect();
        let s = if owners.len() == 1 { "" } else { "s" };
        return Err(Failure::Usage(format!(
            "{flag} belongs to the {} command{s}",
            and(&owners)
        )));
    }
    if let Some((_, _, why)) = conflicts
        .iter()
        .find(|(x, y, _)| a.flags.contains(x) && a.flags.contains(y))
    {
        return Err(Failure::Usage((*why).into()));
    }
    if let Words::Need(why) = command.words
        && a.names.is_empty()
    {
        return Err(Failure::Usage(why.into()));
    }
    command.check.map_or(Ok(()), |check| check(a))
}

/// "a", "a and b", "a, b and c".
fn and(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).into(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: [Command<()>; 4] = [
        Command::new("map", &[Flag::Json, Flag::Matrix], Words::No, ()),
        Command::new("show", &[Flag::Json], Words::Need("show needs a name"), ()),
        Command::new("draw", &[Flag::Public], Words::No, ()),
        Command::new("", &[], Words::No, ()),
    ];
    const CONFLICTS: [Conflict; 1] = [(Flag::Matrix, Flag::Json, "pick one")];

    fn read(words: &[&str]) -> Result<Args, String> {
        let args = words.iter().map(OsString::from).collect();
        parse(args, &TABLE, &CONFLICTS).map_err(|f| match f {
            Failure::Usage(m) | Failure::Error(m) => m,
        })
    }

    #[test]
    fn a_flag_out_of_place_names_the_commands_that_take_it() {
        assert_eq!(
            read(&["draw", "--json"]).err().as_deref(),
            Some("--json belongs to the map and show commands")
        );
        assert_eq!(
            read(&["--public"]).err().as_deref(),
            Some("--public belongs to the draw command")
        );
        assert!(read(&["--json", "map", "--width", "80"]).is_ok());
        assert!(read(&["draw", "--json", "--help"]).is_ok());
    }

    #[test]
    fn conflicts_words_and_outside_commands_follow_the_table() {
        assert_eq!(
            read(&["map", "--matrix", "--json"]).err().as_deref(),
            Some("pick one")
        );
        assert_eq!(read(&["show"]).err().as_deref(), Some("show needs a name"));
        assert!(read(&["map", "x"]).is_err());
        let outside = read(&["deploy", "--json", "now"]).expect("outside command");
        assert_eq!(outside.command.as_deref(), Some("deploy"));
        assert_eq!(outside.rest, ["--json", "now"]);
        assert_eq!(
            read(&["map", "--nope"]).err().as_deref(),
            Some("invalid option '--nope'")
        );
    }

    #[test]
    fn every_flag_has_one_name_and_joins_read_plainly() {
        for flag in Flag::ALL {
            let same: Vec<_> = Flag::ALL
                .iter()
                .filter(|f| f.name() == flag.name())
                .collect();
            assert_eq!(same, [&flag]);
        }
        assert_eq!(and(&["a", "b", "c"]), "a, b and c");
    }
}
